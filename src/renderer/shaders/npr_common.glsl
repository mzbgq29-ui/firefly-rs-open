float sat(float x){return clamp(x,0.,1.);}
float sq(float x){return x*x;}
float spot(vec2 p){return exp(-dot(p,p));}
vec3 grade(vec3 c){
 int environment=int(lightEnv.w+0.5);
 if(environment==1)return c*vec3(1.13,.785,.615)+vec3(.018,.004,.006);
 if(environment==2)return c*vec3(.61,.79,1.02)+vec3(.001,.006,.01);
 return c;
}
float depthAt(sampler2D depthTex,vec2 px){
 ivec2 size=textureSize(depthTex,0);
 float z=texelFetch(depthTex,clamp(ivec2(px),ivec2(0),size-1),0).r;
 return 1./mix(1./1.5,1./650.,z);
}
float projectedScale(){
 return screen.y*screen.z*gl_FragCoord.w;
}
float band(float d){
 float w=clamp(.62*fwidth(d),.006,.021);
 return smoothstep(-w,w,d);
}
vec3 pigment(vec3 a,float shadow){
 float y=dot(a,vec3(.27,.61,.12));
 return max(vec3(0.),a+(a-y)*shadow*.106);
}
vec3 silhouette(sampler2D surfaceDepth,vec3 n,vec3 c,float direct,float strength){
 int environment=int(lightEnv.w+0.5);
 vec2 axis=(mat3(view)*n).xy;
 vec2 outward=axis*inversesqrt(.024+dot(axis,axis));
 float scale=projectedScale();
 float w=clamp(.038*scale,.9,3.2);
 float z=1./gl_FragCoord.w;
 float stepDepth=depthAt(surfaceDepth,gl_FragCoord.xy+outward*w)-z;
 float visible=smoothstep(.18,.44,stepDepth);
 float lobe=smoothstep(.04,.58,direct+.18*axis.y);
 vec3 rim=environment==1?vec3(1.,.655,.392):vec3(.724,.795,1.);
 return c+visible*lobe*strength*rim;
}
