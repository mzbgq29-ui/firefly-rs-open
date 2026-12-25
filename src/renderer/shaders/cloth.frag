in vec3 P,N,T;
in vec2 uv;
uniform sampler2D baseMap,capMap,toonMap,surfaceDepth;
uniform vec4 tint;
uniform int kind,mode;
out vec4 frag;
vec3 litBands(vec3 a,float d,float vis,bool skin){
 int environment=int(lightEnv.w+0.5);
 float t=d+.045;
 float lit=band(t)*smoothstep(.32,.665,vis);
 float fringe=(band(t+.046)-band(t))*step(.48,vis);
 float deep=1.-band(d+.49);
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
void main(){
 vec4 a=texture(baseMap,uv)*tint;
 if(a.a<.015)discard;
 vec3 n=normalize(N+vec3(0.,0.,1e-7));
 vec3 v=normalize(eyeTaps.xyz-P);
 if(dot(v,n)<0.)n=-n;
 vec3 light=lightEnv.xyz;
 int environment=int(lightEnv.w+0.5);
 float x=dot(n,light);
 float vis=visibility(P,x);
 vec3 c;
 if(kind==7){
  float nv=sat(dot(n,v));
  float lit=band(x+.11)*smoothstep(.25,.66,vis);
  vec3 stTint=mix(vec3(.58,.568,.741),vec3(.944,.922,1.037),lit);
  float velvet=smoothstep(.41,.93,nv);
  float dark=1.-smoothstep(.07,.25,dot(a.rgb,vec3(.27,.62,.11)));
  vec3 weave=a.rgb*mix(vec3(1.),vec3(.461,.477,.967),dark);
  c=weave*stTint*mix(vec3(.86,.825,.964),vec3(1.076,1.028,1.),velvet);
  float h=(gl_FragCoord.y-screen.w)/screen.y;
  if(environment==0)c+=vec3(.034,.017,.089)*exp(-sq(h/.034))*dark;
 }else{
  bool skin=kind==4;
  if(skin&&P.z>17.1&&P.z<18.14&&length(P.xy)<.92){
   float neck=smoothstep(17.265,17.29,P.z+.12*dot(P.xy,light.xy));
   c=a.rgb*mix(vec3(1.,.979,.952),mix(vec3(.861,.634,.583),vec3(.725,.497,.454),band(-x-.27)),neck);
  }else{
   float Y=dot(a.rgb,vec3(.27,.61,.12));
   float gold=smoothstep(.055,.206,a.r-a.b)*step(a.b,a.g)*step(a.g,a.r);
   float aqua=smoothstep(.07,.29,min(a.g,a.b)-a.r);
   c=litBands(a.rgb,x,vis,skin);
   vec3 toon=texture(toonMap,vec2(.5,mix(.82,.31,band(x+.045)))).rgb;
   c*=mix(vec3(1.),toon,.105);
   if(!skin){
    if(kind==12)c*=vec3(.55,.514,.625);
    if(kind==10||kind==0||kind==15){
     float coffee=(1.-smoothstep(.084,.216,Y))*(1.-aqua);
     vec3 dye=kind==15?vec3(.855,.705,.724):vec3(.42,.288,.285);
     c*=mix(vec3(1.),dye,coffee);
    }
    if(kind==11)c*=vec3(.89,.806,.738);
    if(kind==13)c*=vec3(1.012,1.,.982);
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
   }
  }
 }
 if(kind!=4)c=silhouette(surfaceDepth,n,c,x,kind==7?.073:.094);
 if(environment!=0){
  float bounce=smoothstep(-.32,.77,dot(n,v))*(1.-smoothstep(-.32,.48,x));
  c=max(c,a.rgb*vec3(.41,.44,.58)*bounce);
 }
 bool emitter=kind==6||kind==13||kind==16;
 vec3 result=grade(c);
 frag=vec4(emitter?result:min(result,vec3(1.)),a.a);
}
