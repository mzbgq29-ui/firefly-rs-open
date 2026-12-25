in vec3 P,N,T;
in vec2 uv;
uniform sampler2D baseMap,capMap,toonMap,hairMap,lockMap,surfaceDepth;
uniform float focal,horizonY;
uniform mat4 view,invHead,hairVP;
uniform vec3 eye;
uniform vec4 tint,ink;
uniform float width;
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
// Perspective depth is reciprocal in camera distance. Derive the local
// sampling radius from the projection and raster height, never a fixed UV offset.
float depthAt(sampler2D depthTex,vec2 px){
    ivec2 size=textureSize(depthTex,0);
    float z=texelFetch(depthTex,clamp(ivec2(px),ivec2(0),size-1),0).r;
    return 1./mix(1./1.5,1./650.,z);
}
float projectedScale(){
    return float(textureSize(surfaceDepth,0).y)*focal*gl_FragCoord.w;
}
vec3 silhouette(vec3 n,vec3 c,float direct){
    vec2 axis=(mat3(view)*n).xy;
    vec2 outward=axis*inversesqrt(.024+dot(axis,axis));
    float scale=projectedScale();
    float w=clamp(.038*scale,.9,3.2);
    float z=1./gl_FragCoord.w;
    float stepDepth=depthAt(surfaceDepth,gl_FragCoord.xy+outward*w)-z;
    float visible=smoothstep(.18,.44,stepDepth);
    float lobe=smoothstep(.04,.58,direct+.18*axis.y);
    float strength=kind==5?.112:kind==7?.073:.094;
    vec3 rim=environment==1?vec3(1.,.655,.392):vec3(.724,.795,1.);
    return c+visible*lobe*strength*rim;
}
float hairShade(){
 vec3 q=(hairVP*vec4(P,1.)).xyz*.5+.5;
 float s=0.;
 for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){
   float z=texture(hairMap,q.xy+vec2(i,j)*.003).r;
   s+=step(z+.001,q.z);
 }
 vec2 direction=(mat3(view)*light).xy;
 vec2 samplePx=gl_FragCoord.xy+direction*projectedScale()*.097;
 float diff=1./gl_FragCoord.w-depthAt(lockMap,samplePx);
 // Exclude the back of the head and shells far from the cheek.
 float local=smoothstep(.005,.061,diff)*(1.-smoothstep(.64,1.28,diff));
 return max(s/9.,.78*local);
}
vec3 face(vec3 base,vec3 hp,vec3 L,vec3 V){
 // The painted face already contains lid, lip and jaw shading. Only modulate its pigment.
 float profile=smoothstep(.26,.87,abs(V.x));
 vec3 localN=normalize(mat3(invHead)*N);
 float temple=abs(hp.x)+.09*(18.45-hp.z);
 float side=hp.x*clamp(L.x*2.75,-1.,1.);
 float rotate=smoothstep(-.25,.73,-L.y);
 // Let the light wrap the cheekbone frontally. The three-quarter terminator
 // remains independent of this view-dependent adjustment.
 float frontal=1.-smoothstep(.15,.49,abs(V.x));
 float cheekArc=.162-.35*sq(clamp(hp.z-18.46,-.6,.6));
 float plane=mix(side+.66+frontal*cheekArc,.70-temple,profile);
 float threshold=.09+.13*(1.-rotate)+.028*(1.-dot(localN,L));
 float feather=.017+.034*frontal;
 float dark=(1.-.41*frontal)*(1.-smoothstep(threshold-feather,threshold+feather,plane));
 // In profile the cheek facing the viewer stays lit up to the jaw and ear.
 float ear=smoothstep(-.795,-.758,hp.y+.25*(18.26-hp.z));
 float farSide=max(dark*(1.-profile*.66),ear*profile);
 float chin=(1.-smoothstep(17.79,17.836,hp.z-.05*abs(hp.x)))*profile;
 float bangs=hairShade()*smoothstep(18.43,18.73,hp.z);
 vec3 c=base*vec3(1.048,.973,.947);
 c*=mix(vec3(1.),vec3(.91,.666,.641),max(farSide,chin*.78));
 c*=mix(vec3(1.),vec3(.864,.682,.653),bangs*(.77-.19*profile));
 // Cheek, lips and a small planar nose accent follow the head in bind space.
 vec2 cheek=vec2(abs(hp.x)-.51,hp.z-18.38);
 c*=1.-vec3(.0,.073,.062)*spot(cheek/vec2(.25,.12));
 vec2 nose=vec2(hp.x-.026*clamp(L.x*3.,-1.,1.),hp.z-18.355);
 vec2 wedge=vec2(nose.x-.19*nose.y,nose.y)/vec2(.044,.063);
 float shape=.53*length(wedge)+.47*(abs(wedge.x)+abs(wedge.y))+.19*wedge.y;
 float mark=(1.-smoothstep(.89,1.02,shape))*smoothstep(.27,.81,-V.y);
 c*=mix(vec3(1.),vec3(.906,.728,.671),mark*.83);
 c*=1.-vec3(.06,.17,.18)*spot((nose-vec2(.070,-.008))/vec2(.007,.034))*smoothstep(.2,.54,-V.y);
 c*=1.-vec3(.0,.082,.061)*spot(vec2(hp.x/.18,(hp.z-18.043)/.037));
 return c;
}
vec3 eyes(vec3 c,vec3 hp){
 float dx=(abs(hp.x)-.456)/.27;
 float lid=smoothstep(18.70,18.72,hp.z+.096*dx*dx);
 float shade=max(.77*lid,.48*hairShade());
 if(kind==8)return c*mix(vec3(1.02,1.01,1.02),vec3(.55,.54,.68),shade);
 if(uv.y<.68)return c*1.5;
 vec2 q=(uv-vec2(.126,.853))/vec2(.098,.107);
 float top=smoothstep(-.77,.28,-q.y);
 c*=mix(vec3(1.06,.96,.95),vec3(.64,.58,.73),top);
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
 vec3 line=(.009+.047*hi)*hue*vec3(1.,.78,.91);
 if(kind==5)line=mix(line,vec3(.044,.025,.036),.90);
 if(kind==1||kind==4)line=vec3(.117,.046,.042);
 if(kind==7)line=vec3(.014,.012,.05);
 return mix(line,ink.rgb,.04)*(.82+.24*sat(x));
}
// Two light tones and a narrow warm band. Saturate only the shadowed pigment.
vec3 pigment(vec3 a,float shadow){
   float y=dot(a,vec3(.27,.61,.12));
   return max(vec3(0.),a+(a-y)*shadow*.106);
}
float band(float d){
   float w=clamp(.62*fwidth(d),.006,.021);
   return smoothstep(-w,w,d);
}
vec3 litBands(vec3 a,float d,float vis,bool skin){
   float t=d+.045;
   float lit=band(t)*smoothstep(.32,.665,vis);
   float fringe=(band(t+.046)-band(t))*step(.48,vis);
   float deep=1.-band(d+.49);
   // Anchor each ramp at the same diffuse white and vary the chroma in shade.
   float warm=environment==1?.95:environment==2?.12:.58;
   vec3 cool=vec3(.425,.467,.619),sunset=vec3(.634,.479,.503);
   vec3 shade=skin?mix(vec3(.81,.586,.60),vec3(.94,.644,.56),warm):mix(cool,sunset,warm);
   if(kind==10||kind==15)shade*=vec3(.808,.824,.85);
   if(kind==13)shade*=vec3(1.055,1.094,1.076);
   vec3 lightTint=skin?vec3(1.04,.989,.961):vec3(.994,.986,1.014);
   shade*=1.-.16*deep;
   vec3 ramp=mix(shade,lightTint,lit);
   ramp=mix(ramp,skin?vec3(.974,.69,.635):vec3(.737,.65,.70),.77*fringe);
   return pigment(a,1.-lit)*ramp;
}
float innerLine(){
   ivec2 size=textureSize(lockMap,0);
   ivec2 p=ivec2(gl_FragCoord.xy);
   float z=texelFetch(lockMap,p,0).r;
   float front=z;
   const ivec2 stepUV[4]=ivec2[4](ivec2(-1,0),ivec2(0,1),ivec2(1,0),ivec2(0,-1));
   for(int i=0;i<4;i++){
       front=min(front,texelFetch(lockMap,clamp(p+stepUV[i],ivec2(0),size-1),0).r);
   }
   // Convert the local depth jump to an approximate distance with the projection derivative.
   float distanceToEye=1./gl_FragCoord.w;
   float jump=(z-front)*distanceToEye*distanceToEye/6.;
   return (1.-step(.999999,z))*smoothstep(.015+.00051*distanceToEye,.061+.00067*distanceToEye,jump);
}
vec3 hair(vec3 a,vec3 hp,vec3 v,float x,float vis){
    // Every band multiplies the source texel, including the blue-green painted ends.
    float back=smoothstep(-.19,.92,hp.y);
    float lit=band(x+.068)*smoothstep(.29,.68,vis);
    float recess=1.-band(x+.45);
    vec3 shade=mix(vec3(.705,.663,.707),vec3(.525,.502,.577),recess);
    vec3 lightTint=mix(vec3(1.048,1.006,.959),vec3(1.007,.989,.963),back);
    vec3 c=pigment(a,1.-lit)*mix(shade,lightTint,lit);
    float strand=dot(normalize(T+vec3(1e-6)),normalize(light+v));
    float y=dot(a,vec3(.27,.61,.12));
    float silk=spot(vec2((hp.z-19.645+.06*hp.x*hp.x)/.135,strand*2.4));
    c*=1.+silk*lit*(1.-back)*smoothstep(.51,.78,y)*vec3(.123,.091,.067);
    // Preserve brush marks in the pearl-silver plateau and tint the undulating underlayer.
    float low=(1.-smoothstep(14.56,18.98,hp.z))*back;
    c*=mix(vec3(1.),vec3(.687,.685,.692),low);
    c*=mix(vec3(1.),vec3(.954,.939,.943),back*(1.-lit));
    float overlap=innerLine()*(.42+.43*back);
    c*=mix(vec3(1.),vec3(.11,.081,.105),overlap);
    return c;
}
vec3 cloth(vec3 a,vec3 n,vec3 v,float x,float vis){
    float nv=sat(dot(n,v));
    if(kind==7){
       // The stocking gradient, trim and seams all come from the garment atlas.
       float lit=band(x+.11)*smoothstep(.25,.66,vis);
       vec3 tint=mix(vec3(.58,.568,.741),vec3(.944,.922,1.037),lit);
       float velvet=smoothstep(.41,.93,nv);
       float dark=1.-smoothstep(.07,.25,dot(a,vec3(.27,.62,.11)));
       vec3 weave=a*mix(vec3(1.),vec3(.461,.477,.967),dark);
       vec3 stockings=weave*tint*mix(vec3(.86,.825,.964),vec3(1.076,1.028,1.),velvet);
       // Only the luminous horizon scatters onto the fabric, never an object-space band.
       float h=(gl_FragCoord.y-horizonY)/float(textureSize(surfaceDepth,0).y);
       if(environment==0)stockings+=vec3(.034,.017,.089)*exp(-sq(h/.034))*dark;
       return stockings;
    }
    bool skin=kind==4;
    if(skin&&P.z>17.1&&P.z<18.14&&length(P.xy)<.92){
        float neck=smoothstep(17.265,17.29,P.z+.12*dot(P.xy,light.xy));
        return a*mix(vec3(1.,.979,.952),mix(vec3(.861,.634,.583),vec3(.725,.497,.454),band(-x-.27)),neck);
    }
    float Y=dot(a,vec3(.27,.61,.12));
    float gold=smoothstep(.055,.206,a.r-a.b)*step(a.b,a.g)*step(a.g,a.r);
    float aqua=smoothstep(.07,.29,min(a.g,a.b)-a.r);
    vec3 c=litBands(a,x,vis,skin);
    vec3 toon=texture(toonMap,vec2(.5,mix(.82,.31,band(x+.045)))).rgb;
    c*=mix(vec3(1.),toon,.105);
    if(skin)return c;
    if(kind==12)c*=vec3(.55,.514,.625);
    if(kind==10||kind==0||kind==15){
       float coffee=(1.-smoothstep(.084,.216,Y))*(1.-aqua);
       vec3 dye=kind==15?vec3(.855,.705,.724):vec3(.42,.288,.285);
       c*=mix(vec3(1.),dye,coffee);
    }
    if(kind==11)c*=vec3(.89,.806,.738);
    if(kind==13)c*=vec3(1.012,1.,.982);
    // Additive reflections are restricted to the PMX hardware groups and narrow gold trim.
    bool hardware=kind==6||kind==16;
    float trim=(kind==10||kind==12||kind==15)?gold*smoothstep(.16,.32,Y)*(1.-smoothstep(.56,.74,Y)):0.;
    float metal=hardware?1.:trim;
    if(mode!=0&&metal>.015){
       vec2 coord=(mat3(view)*n).xy*vec2(.495,-.495)+.5;
       vec3 mc=textureLod(capMap,coord,0.).rgb;
       if(mode==1)c*=mix(vec3(1.),mc,metal);
       else c+=mc*metal*.86;
       float nh=max(0.,dot(n,normalize(light+v)));
       c+=metal*vec3(.627,.46,.238)*smoothstep(.966,.98,nh)*vis;
       c=min(c,vec3(1.12));
    }
    // Restrict HDR energy to bright inlays and the rear ornament.
    if(kind==13){
       float gem=gold*smoothstep(.79,.889,a.g)*smoothstep(11.1,11.65,P.z);
       c+=vec3(.69,.418,.065)*gem;
       if(P.y>0.&&P.z>10.8)c+=vec3(.91,.56,.15)*smoothstep(.24,.54,a.r-a.b)*smoothstep(.35,.67,a.g);
    }
    if(kind==16)c+=vec3(.765,.457,.069)*gold*smoothstep(.18,.4,a.g);
    if(kind==6){
       float core=aqua*smoothstep(.3,.69,a.g);
       c+=vec3(.088,.873,.709)*core;
    }
    return c;
}
void main(){
 vec4 a=texture(baseMap,uv)*tint;
 if(a.a<.015)discard;
 vec3 n=normalize(N+vec3(0.,0.,1e-7));
 vec3 v=normalize(eye-P);
 if(kind!=1&&dot(v,n)<0.)n=-n;
 float x=dot(n,light);
 if(width>0.){
    frag=vec4(grade(outline(a.rgb,x)),ink.a*a.a);return;
 }
 if(overlay==1){
    vec3 hp=(invHead*vec4(P,1.)).xyz;
    vec3 V=mat3(invHead)*v;
    if(hp.z<18.89||uv.x>.71||V.y>-.53||hp.x*V.x<-.34)discard;
    frag=vec4(grade(vec3(.18,.086,.069)),.51*smoothstep(.55,.91,-V.y));return;
 }
 vec3 c;
 if(kind==1){
    vec3 hp=(invHead*vec4(P,1.)).xyz;
    vec3 V=mat3(invHead)*v;
    c=face(a.rgb,hp,mat3(invHead)*light,V);
 }
 else if(kind==2)c=a.rgb;
 else if(kind==9){
    vec3 hp=(invHead*vec4(P,1.)).xyz;
    c=hp.z>18.89?vec3(.212,.098,.065):a.rgb+vec3(.027,.011,.007);
 }
 else if(kind==3||kind==8){
    vec3 hp=(invHead*vec4(P,1.)).xyz;
    c=eyes(a.rgb,hp);
 }
 else{
    float vis=visibility(P,x);
    if(kind==5){
       vec3 hp=(invHead*vec4(P,1.)).xyz;
       c=hair(a.rgb,hp,v,x,vis);
    }
    else c=cloth(a.rgb,n,v,x,vis);
    if(kind!=4)c=silhouette(n,c,x);
 }
 if(environment!=0&&kind!=1&&kind!=2&&kind!=3&&kind!=8&&kind!=9){
   float bounce=smoothstep(-.32,.77,dot(n,v))*(1.-smoothstep(-.32,.48,x));
   c=max(c,a.rgb*vec3(.41,.44,.58)*bounce);

 }
 bool emitter=kind==6||kind==13||kind==16;
 vec3 result=grade(c);
 frag=vec4(emitter?result:min(result,vec3(1.)),a.a);
}
