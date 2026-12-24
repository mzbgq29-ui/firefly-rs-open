in vec2 st;
uniform sampler2D sourceMap;
uniform int extractLight;
out vec4 frag;
vec3 sampleLight(vec2 uv){
 vec3 c=texture(sourceMap,uv).rgb;
 if(extractLight==0)return c;
 float peak=max(max(c.r,c.g),c.b);
 return c*clamp((peak-1.18)/max(peak,.01),0.,1.);
}
void main(){
 // The three bilinear taps per axis approximate a separable Gaussian at half scale.
 vec2 t=1./vec2(textureSize(sourceMap,0));
 vec3 sum=vec3(0.);
 for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++){
    float w=(i==0?.5:.25)*(j==0?.5:.25);
    sum+=w*sampleLight(st+t*vec2(i,j)*1.5);
 }
 frag=vec4(sum,1.);
}
