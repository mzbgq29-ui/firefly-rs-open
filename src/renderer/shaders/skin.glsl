layout(location=0) in vec3 pos;
layout(location=1) in vec3 normal;
layout(location=5) in vec2 scaleFlags;
layout(location=6) in uvec4 joints;
layout(location=7) in vec4 weights;
layout(location=8) in vec3 morphDelta;
layout(std140) uniform SkinContacts{
 vec4 capA[4];
 vec4 capRay[4];
 vec4 thighA[2];
 vec4 thighB[2];
 vec4 pelvisCenter;
 vec4 toLocalQ;
 vec4 fromLocalQ;
};
uniform sampler2D boneTex;
vec3 qrot(vec4 q,vec3 v){
 vec3 t=2.*cross(q.xyz,v);
 return v+q.w*t+cross(q.xyz,t);
}
vec3 normOrZero(vec3 v){
 float l=length(v);
 return l>1e-7?v/l:vec3(0.);
}
vec3 applyDrape(vec3 x,vec3 n,float restX){
 vec3 local=qrot(toLocalQ,x-pelvisCenter.xyz);
 vec3 localN=normOrZero(qrot(toLocalQ,n));
 float influence=clamp((2.6-local.z)/1.8,0.,1.);
 float side=restX>=0.?1.:-1.;
 local.x+=side*max(0.,0.37-side*local.x)*influence;
 float flare=clamp((-local.z+0.3)/3.1,0.,1.);
 float radius=1.7+1.09*flare;
 float shellOffset=0.06*max(0.,localN.y);
 float ratio=local.x/radius;
 float rear=(1.38+1.32*flare)*sqrt(max(0.,1.-ratio*ratio))+shellOffset;
 local.y+=max(0.,rear-local.y)*influence;
 return pelvisCenter.xyz+qrot(fromLocalQ,local);
}
vec3 applyPush(vec3 x,vec3 n){
 if(x.z>13.5)return x;
 int capCount=int(pelvisCenter.w+0.5);
 for(int i=0;i<4;i++){
  if(i>=capCount)break;
  vec3 a=capA[i].xyz;
  float r=capA[i].w;
  vec3 ray=capRay[i].xyz;
  float invLenSq=capRay[i].w;
  float k=clamp(dot(x-a,ray)*invLenSq,0.,1.);
  vec3 d=x-a-ray*k;
  float lenSq=dot(d,d);
  if(lenSq<r*r){
   float len=sqrt(lenSq);
   vec3 dir=len>0.?d/len:vec3(0.);
   x+=dir*min(r-len,0.28);
  }
 }
 vec3 u=qrot(toLocalQ,x-pelvisCenter.xyz);
 vec3 localN=normOrZero(qrot(toLocalQ,n));
 float hem=clamp((-u.z-0.58)/1.3,0.,1.);
 if(hem>0.){
  vec2 rawDir=u.xy*vec2(0.55,1.);
  float dl=length(rawDir);
  vec2 dir=dl>1e-7?rawDir/dl:vec2(0.);
  float limit=0.;
  for(int i=0;i<2;i++){
   float along=clamp((thighA[i].z-x.z)*thighA[i].w,0.,1.);
   vec2 center=mix(thighA[i].xy,thighB[i].xy,along);
   float radius=1.116-0.145*along+0.078*max(0.,-dir.y);
   limit=max(limit,dot(dir,center)+radius);
  }
  float shellOffset=0.025*max(0.,dot(localN.xy,dir));
  float gap=limit+shellOffset-dot(dir,u.xy);
  float correction=gap>0.085?gap:(max(0.,gap+0.085)*max(0.,gap+0.085))/0.34;
  x+=qrot(fromLocalQ,vec3(dir*correction*hem,0.));
 }
 return x;
}
void skinRows(out vec4 r0,out vec4 r1,out vec4 r2){
 r0=vec4(0.);r1=vec4(0.);r2=vec4(0.);
 for(int i=0;i<4;i++){
  float w=weights[i];
  if(w!=0.){
   int b=int(joints[i]);
   r0+=texelFetch(boneTex,ivec2(0,b),0)*w;
   r1+=texelFetch(boneTex,ivec2(1,b),0)*w;
   r2+=texelFetch(boneTex,ivec2(2,b),0)*w;
  }
 }
}
vec3 skinPosNormal(vec4 r0,vec4 r1,vec4 r2,out vec3 nWs){
 vec4 p0=vec4(pos+morphDelta,1.);
 vec3 pWs=vec3(dot(r0,p0),dot(r1,p0),dot(r2,p0));
 nWs=vec3(dot(r0.xyz,normal),dot(r1.xyz,normal),dot(r2.xyz,normal));
 int fl=int(scaleFlags.y+0.5);
 if((fl&16)!=0)pWs=applyPush(pWs,nWs);
 if((fl&32)!=0)pWs=applyDrape(pWs,nWs,pos.x);
 return pWs;
}
