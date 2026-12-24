in vec2 xy;
in vec3 glowColor;
out vec4 frag;
void main(){float r=dot(xy,xy);frag=vec4(glowColor*(exp(-33.*r)*2.1+.28*exp(-5.4*r)),0.);}
