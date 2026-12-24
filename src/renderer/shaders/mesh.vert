layout(location=0) in vec3 pos;
layout(location=1) in vec3 normal;
layout(location=2) in vec2 texcoord;
layout(location=3) in vec3 shell;
layout(location=4) in vec3 strand;
layout(location=5) in float scale;
uniform mat4 vp,view;
uniform vec2 resolution;
uniform float width,focal;
out vec3 P,N,T;
out vec2 uv;
void main(){
 P=pos; N=normal; T=strand; uv=texcoord;
 gl_Position=vp*vec4(pos,1.);
 if(width>0.){
    vec3 d=mat3(view)*shell;
    vec2 outward=d.xy*inversesqrt(dot(d.xy,d.xy)+0.045);
    float coverage=(resolution.y*focal)/max(1.,gl_Position.w);
    float pixels=width*clamp(resolution.y/955.,.63,2.45)*mix(.91,1.38,smoothstep(32.,278.,coverage));
    gl_Position.xy+=outward*2.*pixels*scale/resolution*gl_Position.w;
    gl_Position.z+=.000012*gl_Position.w;
 }
}
