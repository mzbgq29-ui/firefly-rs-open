layout(location=2) in vec2 texcoord;
layout(location=3) in vec3 shell;
layout(location=4) in vec3 strand;
#ifdef OUTLINE
uniform float width;
#endif
out vec3 P,N,T;
out vec2 uv;
void main(){
 vec4 r0,r1,r2;
 skinRows(r0,r1,r2);
 vec3 nWs;
 vec3 pWs=skinPosNormal(r0,r1,r2,nWs);
 P=pWs; N=nWs; uv=texcoord;
 gl_Position=vp*vec4(pWs,1.);
#ifdef OUTLINE
 T=vec3(0.);
 vec3 sdirWs=vec3(dot(r0.xyz,shell),dot(r1.xyz,shell),dot(r2.xyz,shell));
 vec3 d=mat3(view)*sdirWs;
 vec2 outward=d.xy*inversesqrt(dot(d.xy,d.xy)+0.045);
 float coverage=(screen.y*screen.z)/max(1.,gl_Position.w);
 float pixels=width*clamp(screen.y/955.,.63,2.45)*mix(.91,1.38,smoothstep(32.,278.,coverage));
 gl_Position.xy+=outward*2.*pixels*scaleFlags.x/screen.xy*gl_Position.w;
 gl_Position.z+=.00006*gl_Position.w;
#else
 T=vec3(dot(r0.xyz,strand),dot(r1.xyz,strand),dot(r2.xyz,strand));
#endif
}
