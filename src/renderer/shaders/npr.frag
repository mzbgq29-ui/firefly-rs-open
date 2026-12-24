in vec3 P,N,T;
in vec2 uv;
uniform sampler2D baseMap,capMap,toonMap,hairMap;
uniform mat4 view,invHead,hairVP;
uniform vec3 eye;
uniform vec4 tint,ink;
uniform float width,pulse;
uniform int kind,mode,overlay,environment;
out vec4 frag;
float sat(float x){return clamp(x,0.,1.);}
float sq(float x){return x*x;}
float spot(vec2 p){return exp(-dot(p,p));}
vec3 grade(vec3 c){
 if(environment==1)return c*vec3(1.13,.785,.615)+vec3(.018,.004,.006);
 if(environment==2)return c*vec3(.61,.79,1.02)+vec3(.001,.006,.01);
 return c;
}
float hairShade(){
 vec3 q=(hairVP*vec4(P,1.)).xyz*.5+.5;
 float s=0.;
 for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){
   float z=texture(hairMap,q.xy+vec2(i,j)*.003).r;
   s+=step(z+.001,q.z);
 }
 return s/9.;
}
vec3 face(vec3 base,vec3 hp,vec3 L,vec3 V){
 float side=hp.x*sign(L.x);
 float divider=mix(.82,-.72,smoothstep(-.4,.94,-L.y));
 float edge=smoothstep(divider-.064,divider+.064,side+.09*(hp.z-18.45));
 float bangShadow=hairShade()*smoothstep(18.24,18.73,hp.z);
 vec3 c=base*vec3(1.245,1.151,1.072);
 c*=mix(vec3(.862,.737,.717),vec3(1.),edge);
 c*=mix(vec3(1.),vec3(.894,.746,.711),bangShadow*.81);
 // Cheek, lips and a small planar nose accent follow the head in bind space.
 vec2 cheek=vec2(abs(hp.x)-.51,hp.z-18.38);
 c*=1.-vec3(.0,.073,.062)*spot(cheek/vec2(.25,.12));
 vec2 nose=vec2(hp.x-.028*sign(L.x),hp.z-18.355);
 vec2 wedge=vec2(nose.x-.19*nose.y,nose.y)/vec2(.044,.063);
 float shape=.53*length(wedge)+.47*(abs(wedge.x)+abs(wedge.y))+.19*wedge.y;
 float mark=(1.-smoothstep(.89,1.02,shape))*smoothstep(.3,.78,-V.y);
 c=mix(c,vec3(1.02,.70,.588),mark*.78);
 c+=vec3(.123,.096,.072)*spot((nose-vec2(.057,.026))/vec2(.020,.055));
 c*=1.-vec3(.06,.21,.22)*spot((nose-vec2(.074,-.013))/vec2(.006,.042));
 c*=1.-vec3(.0,.082,.061)*spot(vec2(hp.x/.18,(hp.z-18.043)/.037));
 return c;
}
vec3 eyes(vec3 c,vec3 hp){
 float dx=(abs(hp.x)-.456)/.27;
 float lid=smoothstep(18.70,18.72,hp.z+.096*dx*dx);
 float shade=max(.72*lid,.39*hairShade());
 if(kind==8)return c*mix(vec3(1.02,1.01,1.02),vec3(.55,.54,.68),shade);
 if(uv.y<.68)return c*1.5;
 vec2 q=(uv-vec2(.126,.853))/vec2(.098,.107);
 float top=smoothstep(-.77,.28,-q.y);
 c*=mix(vec3(1.06,.96,.95),vec3(.76,.67,.86),top);
 c=mix(c,vec3(.035,.124,.202),.29*spot((q+vec2(0.,.18))/vec2(.24,.5)));
 c*=1.-shade*.29;
 c+=vec3(.114,.038,.023)*spot((q-vec2(.0,.57))/vec2(.54,.26));
 float fleck=1.-smoothstep(.045,.069,length(q-vec2(.43,-.25)));
 fleck+=1.-smoothstep(.029,.047,length(q-vec2(-.33,.55)));
 return c+vec3(.97,1.13,1.25)*fleck;
}
vec3 outline(vec3 a,float x){
 float hi=max(max(a.r,a.g),a.b);
 vec3 hue=a/max(.01,hi);
 vec3 line=(.013+.066*hi)*hue*vec3(1.,.82,.93);
 if(kind==5)line=mix(line,vec3(.061,.043,.041),.85);
 if(kind==1||kind==4)line=vec3(.181,.084,.068);
 if(kind==7)line=vec3(.014,.012,.05);
 return mix(line,ink.rgb,.04)*(.82+.24*sat(x));
}
// Separate the shallow shadow, subsurface fringe and front band from the lit plateau.
vec3 litBands(vec3 a,float d,float vis,bool skin){
 float widthN=clamp(fwidth(d),.013,.057);
 float t=d+.13;
 float deep=smoothstep(-.55,-.23,t);
 float lit=smoothstep(.055-widthN,.055+widthN,t);

 float fringe=smoothstep(-.058-widthN,-.058+widthN,t)*(1.-lit);
 float key=smoothstep(.24,.61,t);
 vec3 shade=skin?vec3(.774,.502,.461):vec3(.374,.404,.544);
 vec3 shallow=skin?vec3(.93,.696,.625):vec3(.51,.542,.688);
 vec3 trans=skin?vec3(1.14,.692,.604):vec3(.789,.666,.723);
 vec3 front=skin?vec3(1.11,1.048,1.012):vec3(.919,.897,.955);
 vec3 plateau=skin?vec3(1.15,1.081,1.026):vec3(1.032,1.051,1.076);
 vec3 I=mix(mix(shade,shallow,deep),mix(front,plateau,key),lit);
 I=mix(I,trans,fringe);
 vec3 occluded=mix(shade,shallow,smoothstep(-.42,.25,t));
 I=mix(min(occluded,I),I,smoothstep(.09,.89,vis));
 float Y=dot(a,vec3(.25,.65,.1));
 vec3 enhanced=mix(vec3(Y),a,1.+.125*(1.-lit));
 return max(enhanced,vec3(.0))*I;
}
vec3 hair(vec3 a,vec3 hp,vec3 n,vec3 v,float x,float vis){
 vec3 h=normalize(light+v);
 float facing=abs(dot(n,v));
 float y=dot(a,vec3(.32,.55,.13));
 float value=mix(.42,.75,smoothstep(-.47,.15,x))*mix(.69,1.,smoothstep(.2,.8,vis));
 float back=smoothstep(-.06,1.2,hp.y);
 float top=smoothstep(17.48,19.68,hp.z);
 vec3 ivory=mix(vec3(.848,.798,.734),vec3(.78,.763,.723),top);
 vec3 shadow=mix(vec3(.169,.125,.144),vec3(.47,.423,.416),top);
 float lightBand=smoothstep(-.055,.018,x+.12)*smoothstep(.05,.65,vis);
 vec3 c=mix(shadow,ivory,lightBand);
 c=mix(c,mix(vec3(.13,.109,.134),vec3(.63,.618,.625),top)*(.69+value*.65),back*.69);
 c*=mix(.61,1.11,sat(y*1.2));
 c=mix(c,a*vec3(.92,.84,.86),.20);
 // Crown line follows the lock's tangent, local curvature and the moving half vector.
 float angle=atan(hp.x,-hp.y);
 float fiber=dot(normalize(T+vec3(1e-6)),h);
 float crown=19.563+.122*dot(h,n)-.072*sq(hp.x)+.075*fiber;
 float wave=.032*sin(angle*23.)+.017*sin(angle*47.)+.026*sin(angle*11.);
 float gap=abs(hp.z-crown-wave);
 float ribbon=(1.-smoothstep(.076,.093,gap+.028*sin(angle*33.)))*smoothstep(.21,.64,facing);
 c=mix(c,vec3(1.15,1.02,.907),ribbon*(.93-back*.55));
 c+=vec3(.061,.054,.039)*exp(-sq((hp.z-crown)/.27));
 float edge=pow(1.-facing,3.)*smoothstep(-.61,.5,n.z+.32);
 c+=edge*mix(vec3(.34,.63,.71),vec3(1.14,.881,.647),sat(.5+x))*.21;
 float peak=max(0.,n.z);
 c-=vec3(.081,.072,.068)*smoothstep(20.,20.56,hp.z);
 c=mix(c,vec3(.94,.92,.882),.38*peak*smoothstep(1.0,1.38,c.r));
 return c;
}
vec3 cloth(vec3 a,vec3 n,vec3 v,float x,float vis){
 float nv=sat(dot(n,v));
 float rim=pow(1.-nv,3.)*smoothstep(.01,.16,nv);
 if(kind==7){
    float h=P.z;
    vec3 c=mix(vec3(.005,.0035,.016),vec3(.04,.047,.144),smoothstep(3.28,7.37,h));
    c+=vec3(.04,.017,.145)*exp(-sq((h-5.46)/.42));
    c=mix(c,a*vec3(.56,.69,.81),smoothstep(7.5,8.5,h));
    c*=.29+.71*smoothstep(.045,.62,nv);
    c+=vec3(.014,.004,.009)*pow(nv,3.)*smoothstep(2.75,6.,h);
    c+=vec3(.205,.097,.614)*rim*exp(-sq((h-5.35)/.76));
    return c;
 }
 bool skin=kind==4;
 if(skin&&P.z>17.1&&P.z<18.14&&length(P.xy)<.92){
    float neck=smoothstep(17.26,17.31,P.z-.11*P.x);
    return a*mix(vec3(1.135,1.038,1.01),vec3(.952,.784,.727),neck);
 }
 float Y=dot(a,vec3(.27,.61,.12));
 float gold=smoothstep(.02,.16,a.r-a.b)*step(a.b,a.g)*step(a.g,a.r);
 float aqua=smoothstep(.07,.29,min(a.g,a.b)-a.r);
 vec3 c=litBands(a,x,vis,skin);
 vec3 toon=texture(toonMap,vec2(.5,clamp(.52-x*.48+.18*(1.-vis),.01,.99))).rgb;
 c*=mix(vec3(1.),toon,.18);
 if(kind==12)c*=vec3(.29,.308,.485);
 if(kind==10||kind==0){
   float coffee=(1.-smoothstep(.085,.26,Y))*(1.-aqua);
   c*=mix(vec3(1.),vec3(.49,.397,.38),coffee);
 }
 if(kind==11)c*=vec3(.69,.586,.47);
 if(kind==13){
    c=mix(c,c*vec3(.65,.78,.77),aqua*.82);
    c=mix(c,c*vec3(1.008,.986,.873),(1.-smoothstep(9.6,11.71,P.z))*(1.-aqua));
 }
 if(mode!=0){
    vec2 coord=(mat3(view)*n).xy*vec2(.495,-.495)+.5;
    vec3 mc=texture(capMap,coord).rgb;
    float metal=(kind==6||kind==14)?1.:gold*.41*(kind==13?0.:1.);
    float nh=max(0.,dot(n,normalize(light+v)));
    if(mode==1)c*=mc;
    else c+=mc*mix(.11,1.64,metal);
    float gleam=smoothstep(.953,.975,nh)*vis;
    c+=metal*vec3(1.,.735,.386)*(gleam*.51+1.42*pow(nh,152.)+.09*rim);
 }
 if(kind==13||kind==14||kind==6||kind==0){
   float emissive=aqua*smoothstep(.39,.845,a.g);
   if(kind==13)emissive*=.24;
   c+=vec3(.065,.62,.56)*emissive;
   if(kind==13){
      float gem=smoothstep(11.1,11.6,P.z)*smoothstep(.74,.889,a.g)*gold;
      c+=vec3(.39,.234,.025)*gem;
   }
   if(kind==14)c+=vec3(.035,.98,.73)*(sq(emissive)+pulse*(aqua*2.35+.21));
 }
 c+=rim*mix(vec3(.112,.23,.38),vec3(.49,.32,.161),sat(.36+x))*(skin?.19:.42);
 return c;
}
void main(){
 vec4 a=texture(baseMap,uv)*tint;
 if(a.a<.015)discard;
 vec3 n=normalize(N+vec3(0.,0.,1e-7));
 vec3 v=normalize(eye-P);
 vec3 hp=(invHead*vec4(P,1.)).xyz;
 vec3 V=mat3(invHead)*v;
 if(kind!=1&&dot(v,n)<0.)n=-n;
 float x=dot(n,light);
 if(width>0.){
    frag=vec4(grade(outline(a.rgb,x)),ink.a*a.a);return;
 }
 if(overlay==1){
    if(hp.z<18.89||uv.x>.71||V.y>-.55)discard;
    frag=vec4(grade(vec3(.18,.086,.069)),.51*smoothstep(.55,.94,-V.y));return;
 }
 vec3 c;
 if(kind==1)c=face(a.rgb,hp,mat3(invHead)*light,V);
 else if(kind==2)c=a.rgb;
 else if(kind==9)c=hp.z>18.89?vec3(.212,.098,.065):a.rgb+vec3(.027,.011,.007);
 else if(kind==3||kind==8)c=eyes(a.rgb,hp);
 else{
    float vis=visibility(P,x);
    if(kind==5)c=hair(a.rgb,hp,n,v,x,vis);
    else c=cloth(a.rgb,n,v,x,vis);
 }
 frag=vec4(grade(c),a.a);
}
