in vec3 P,N,T;
in vec2 uv;
uniform sampler2D baseMap;
uniform vec4 tint,ink;
uniform int kind;
out vec4 frag;
vec3 outlineColor(vec3 a,float x){
 float hi=max(max(a.r,a.g),a.b);
 vec3 hue=a/max(.01,hi);
 vec3 line=(.009+.047*hi)*hue*vec3(1.,.78,.91);
 if(kind==5)line=mix(line,vec3(.044,.025,.036),.90);
 if(kind==1||kind==4)line=vec3(.117,.046,.042);
 if(kind==7)line=vec3(.014,.012,.05);
 return mix(line,ink.rgb,.04)*(.82+.24*sat(x));
}
void main(){
 vec4 a=texture(baseMap,uv)*tint;
 if(a.a<.015)discard;
 vec3 n=normalize(N+vec3(0.,0.,1e-7));
 vec3 v=normalize(eyeTaps.xyz-P);
 if(kind!=1&&dot(v,n)<0.)n=-n;
 float x=dot(n,lightEnv.xyz);
 frag=vec4(grade(outlineColor(a.rgb,x)),ink.a*a.a);
}
