in vec3 P,N,T;
in vec2 uv;
uniform sampler2D baseMap,lockMap,surfaceDepth;
uniform vec4 tint;
out vec4 frag;
float innerLine(){
 ivec2 size=textureSize(lockMap,0);
 ivec2 p=ivec2(gl_FragCoord.xy);
 float z=texelFetch(lockMap,p,0).r;
 float front=z;
 const ivec2 stepUV[4]=ivec2[4](ivec2(-1,0),ivec2(0,1),ivec2(1,0),ivec2(0,-1));
 for(int i=0;i<4;i++){
  front=min(front,texelFetch(lockMap,clamp(p+stepUV[i],ivec2(0),size-1),0).r);
 }
 float distanceToEye=1./gl_FragCoord.w;
 float jump=(z-front)*distanceToEye*distanceToEye/6.;
 return (1.-step(.999999,z))*smoothstep(.015+.00051*distanceToEye,.061+.00067*distanceToEye,jump);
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
 vec3 hp=(invHead*vec4(P,1.)).xyz;
 float back=smoothstep(-.19,.92,hp.y);
 float lit=band(x+.068)*smoothstep(.29,.68,vis);
 float recess=1.-band(x+.45);
 vec3 shade=mix(vec3(.705,.663,.707),vec3(.525,.502,.577),recess);
 vec3 lightTint=mix(vec3(1.048,1.006,.959),vec3(1.007,.989,.963),back);
 vec3 c=pigment(a.rgb,1.-lit)*mix(shade,lightTint,lit);
 float strand=dot(normalize(T+vec3(1e-6)),normalize(light+v));
 float y=dot(a.rgb,vec3(.27,.61,.12));
 float silk=spot(vec2((hp.z-19.645+.06*hp.x*hp.x)/.135,strand*2.4));
 c*=1.+silk*lit*(1.-back)*smoothstep(.51,.78,y)*vec3(.123,.091,.067);
 float low=(1.-smoothstep(14.56,18.98,hp.z))*back;
 c*=mix(vec3(1.),vec3(.687,.685,.692),low);
 c*=mix(vec3(1.),vec3(.954,.939,.943),back*(1.-lit));
 float overlap=innerLine()*(.42+.43*back);
 c*=mix(vec3(1.),vec3(.11,.081,.105),overlap);
 c=silhouette(surfaceDepth,n,c,x,.112);
 if(environment!=0){
  float bounce=smoothstep(-.32,.77,dot(n,v))*(1.-smoothstep(-.32,.48,x));
  c=max(c,a.rgb*vec3(.41,.44,.58)*bounce);
 }
 frag=vec4(min(grade(c),vec3(1.)),a.a);
}
