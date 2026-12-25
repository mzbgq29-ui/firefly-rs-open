in vec3 P,N,T;
in vec2 uv;
uniform sampler2D baseMap;
uniform vec4 tint;
out vec4 frag;
void main(){
 vec4 a=texture(baseMap,uv)*tint;
 if(a.a<.015)discard;
 vec3 v=normalize(eyeTaps.xyz-P);
 vec3 hp=(invHead*vec4(P,1.)).xyz;
 vec3 V=mat3(invHead)*v;
 if(hp.z<18.89||uv.x>.71||V.y>-.53||hp.x*V.x<-.34)discard;
 frag=vec4(grade(vec3(.18,.086,.069)),.51*smoothstep(.55,.91,-V.y));
}
