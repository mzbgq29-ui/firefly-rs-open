out vec2 xy;
out vec3 glowColor;
float random1(float i){return fract(sin(i*83.181)*19919.331);}
void main(){
 int environment=int(lightEnv.w+0.5);
 vec2 resolution=screen.xy;
 float time=extra.y;
 float wind=extra.z;
 int k=gl_VertexID%6;
 xy=vec2((k==1||k==2||k==4)?1.:-1.,(k==2||k==4||k==5)?1.:-1.);
 float i=float(gl_VertexID/6)+.31;
 float t=i*2.+time;
 vec3 p=vec3(21.*(random1(i)-.5)+sin(.51*t),13.*random1(i+.3)-5.,mod(24.*random1(i+.7)+time*.41,24.));
 p.x+=wind*.49*sin(.83*time+i);

 gl_Position=vp*vec4(p,1.);
 float s=(.002+.008*pow(random1(i+.8),3.))*resolution.y;
 gl_Position.xy+=2.*xy*s/resolution*gl_Position.w;
 glowColor=mix(vec3(.18,1.5,.94),vec3(1.9,1.14,.32),step(.68,random1(i+.9)))*(.54+.38*sin(t*1.52));
 glowColor*=smoothstep(1.45,3.4,abs(p.x)+.35*abs(p.z-18.5));
 if(environment==0){glowColor=mix(vec3(.65,.74,1.),vec3(1.15,.94,.71),random1(i))*.53;gl_Position.xy-=1.32*xy*s/resolution*gl_Position.w;}
 glowColor*=1.-smoothstep(11.,13.9,abs(p.x));
 if(environment==1)glowColor*=vec3(1.5,.65,.34);
}
