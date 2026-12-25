in vec2 st;
uniform sampler2D scene,glowA,glowB,glowC,glowD,glowE;
uniform int radius,hdr;
out vec4 frag;
vec3 srgb(vec3 x){
 return mix(1.055*pow(x,vec3(1./2.4))-.055,12.92*x,lessThanEqual(x,vec3(.0031308)));
}
// Keep the painted midtones linear. Fit a filmic shoulder only to the upper range.
vec3 film(vec3 x){
 vec3 u=max(x-.78,0.);
 return min(x,vec3(.78))+.22*(1.-exp(-u*(1.+1.75*u)/.22));
}
void main(){
 vec3 c;
 if(radius==0){
   c=texture(scene,st).rgb;
 }else{
   vec2 texel=1./vec2(textureSize(scene,0));
   c=vec3(0.);float w=0.;
   for(int j=-radius;j<=radius;j++)for(int i=-radius;i<=radius;i++){
     vec2 d=vec2(i,j);float w0=exp(-2.37*dot(d,d));
     c+=texture(scene,st+d*texel).rgb*w0;w+=w0;
   }
   c/=w;
 }
 if(hdr!=0){
   c+=.054*texture(glowA,st).rgb+.044*texture(glowB,st).rgb+
      .031*texture(glowC,st).rgb+.019*texture(glowD,st).rgb+.012*texture(glowE,st).rgb;
 }
 frag=vec4(srgb(film(max(c,0.))),1.);
}
