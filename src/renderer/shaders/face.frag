in vec3 P,N,T;
in vec2 uv;
uniform sampler2D baseMap,hairMap,lockMap;
uniform vec4 tint;
uniform int kind;
out vec4 frag;
float hairShade(){
 vec3 q=(hairVP*vec4(P,1.)).xyz*.5+.5;
 float s=0.;
 for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){
   float z=texture(hairMap,q.xy+vec2(i,j)*.003).r;
   s+=step(z+.001,q.z);
 }
 vec2 direction=(mat3(view)*lightEnv.xyz).xy;
 vec2 samplePx=gl_FragCoord.xy+direction*projectedScale()*.097;
 float diff=1./gl_FragCoord.w-depthAt(lockMap,samplePx);
 float local=smoothstep(.005,.061,diff)*(1.-smoothstep(.64,1.28,diff));
 return max(s/9.,.78*local);
}
vec3 faceShade(vec3 base,vec3 hp,vec3 L,vec3 V){
 float profile=smoothstep(.26,.87,abs(V.x));
 vec3 localN=normalize(mat3(invHead)*N);
 float temple=abs(hp.x)+.09*(18.45-hp.z);
 float side=hp.x*clamp(L.x*2.75,-1.,1.);
 float rotate=smoothstep(-.25,.73,-L.y);
 float frontal=1.-smoothstep(.15,.49,abs(V.x));
 float cheekArc=.162-.35*sq(clamp(hp.z-18.46,-.6,.6));
 float plane=mix(side+.66+frontal*cheekArc,.70-temple,profile);
 float threshold=.09+.13*(1.-rotate)+.028*(1.-dot(localN,L));
 float feather=.017+.034*frontal;
 float dark=(1.-.41*frontal)*(1.-smoothstep(threshold-feather,threshold+feather,plane));
 float ear=smoothstep(-.795,-.758,hp.y+.25*(18.26-hp.z));
 float farSide=max(dark*(1.-profile*.66),ear*profile);
 float chin=(1.-smoothstep(17.79,17.836,hp.z-.05*abs(hp.x)))*profile;
 float bangs=hairShade()*smoothstep(18.43,18.73,hp.z);
 vec3 c=base*vec3(1.048,.973,.947);
 c*=mix(vec3(1.),vec3(.91,.666,.641),max(farSide,chin*.78));
 c*=mix(vec3(1.),vec3(.864,.682,.653),bangs*(.77-.19*profile));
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
vec3 eyesShade(vec3 c,vec3 hp){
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
void main(){
 vec4 a=texture(baseMap,uv)*tint;
 if(a.a<.015)discard;
 vec3 v=normalize(eyeTaps.xyz-P);
 vec3 hp=(invHead*vec4(P,1.)).xyz;
 vec3 c;
 if(kind==1){
  vec3 V=mat3(invHead)*v;
  c=faceShade(a.rgb,hp,mat3(invHead)*lightEnv.xyz,V);
 }else if(kind==2){
  c=a.rgb;
 }else if(kind==9){
  c=hp.z>18.89?vec3(.212,.098,.065):a.rgb+vec3(.027,.011,.007);
 }else{
  c=eyesShade(a.rgb,hp);
 }
 frag=vec4(min(grade(c),vec3(1.)),a.a);
}
