uniform int environment;
uniform mat4 vp;
uniform vec3 burst;uniform float pulse,wind,travel,lantern;
uniform float time;
uniform vec2 resolution;
out vec2 xy;
out vec3 glowColor;
float random1(float i){return fract(sin(i*83.181)*19919.331);}
void main(){
 int k=gl_VertexID%6;
 xy=vec2((k==1||k==2||k==4)?1.:-1.,(k==2||k==4||k==5)?1.:-1.);
 float i=float(gl_VertexID/6)+.31;
 float t=i*2.+time;
 vec3 p=vec3(21.*(random1(i)-.5)+sin(.51*t),13.*random1(i+.3)-5.,mod(24.*random1(i+.7)+time*.41,24.));
 p.x+=wind*.49*sin(.83*time+i);
 p.x=mod(p.x+14.+travel,28.)-14.;
 gl_Position=vp*vec4(p,1.);
 float s=(.002+.008*pow(random1(i+.8),3.))*resolution.y;
 gl_Position.xy+=2.*xy*s/resolution*gl_Position.w;
 glowColor=mix(vec3(.18,1.5,.94),vec3(1.9,1.14,.32),step(.68,random1(i+.9)))*(.54+.38*sin(t*1.52));
 glowColor*=smoothstep(1.45,3.4,abs(p.x)+.35*abs(p.z-18.5));
 if(environment==0){glowColor=mix(vec3(.65,.74,1.),vec3(1.15,.94,.71),random1(i))*.53;gl_Position.xy-=1.32*xy*s/resolution*gl_Position.w;}
 glowColor*=1.-smoothstep(11.,13.9,abs(p.x));
 if(environment==1)glowColor*=vec3(1.5,.65,.34);
 if(lantern>.001&&i>172.){
   float r=(i-172.)/68.;
   vec3 d=vec3(.28*cos(t),.24*sin(t),.18*sin(1.21*t));
   gl_Position=vp*vec4(burst+d*r+vec3(-2.8,0.,1.9)*(1.-lantern),1.);
   gl_Position.xy+=xy*resolution.y*mix(.031,.004,r)/resolution*gl_Position.w;
   glowColor=vec3(.33,1.65,1.36)*lantern*(1.-r)*.43;
 }else if(i>172.){
   float r=fract(time*.85+random1(i));
   vec3 dir=normalize(vec3(cos(i*2.4),sin(i*2.4),random1(i+.3)*2.-.42));
   gl_Position=vp*vec4(burst+dir*(.35+3.25*r),1.);
   gl_Position.xy+=xy*resolution.y*.018/resolution*gl_Position.w;
   glowColor=vec3(.24,2.5,1.91)*pulse*4.*r*(1.-r);
 }
}
