in vec2 st;
uniform mat4 inverseVP;
uniform vec3 eye;
uniform vec2 resolution;
uniform float horizon,phase;
uniform int environment;
out vec4 frag;
float hash(vec2 p){
 vec3 a=fract(p.xyx*vec3(.1031,.11369,.13787));
 a+=dot(a,a.yzx+19.19);
 return fract((a.x+a.y)*a.z);
}
float noise(vec2 p){
 vec2 f=fract(p);p=floor(p);f=f*f*(3.-2.*f);
 return mix(mix(hash(p),hash(p+vec2(1,0)),f.x),mix(hash(p+vec2(0,1)),hash(p+1.),f.x),f.y);
}
float stars(vec2 p,float size){
 vec2 idx=floor(p);
 float r=hash(idx+10.);
 vec2 d=(fract(p)-.12-.76*vec2(hash(idx),hash(idx+42.)))/size;
 float l=dot(d,d);
 float core=exp(-l)+.09*exp(-l*.08);
 vec2 ray=abs(d);
 float crossLight=exp(-min(ray.x,ray.y)*5.-max(ray.x,ray.y)*.45);
 return (core+step(.989,r)*crossLight)*pow(r,12.);
}
vec3 sky(vec2 p,float h){
 vec2 k=p*vec2(6.,8.);k.y+=k.x*.64;
 float cloud=.46*noise(k)+.26*noise(2.3*k)+.17*noise(5.4*k)+.11*noise(16.*k);
 float path=1.-smoothstep(.0,.33,abs(p.y-.4-.69*p.x+.16*cloud));
 float dust=stars(p*48.,.043)+.39*stars(p*73.+7.,.058)+.068*stars(p*117.,.165);
 vec3 mist=vec3(.011,.019,.057)*pow(cloud*1.63,3.)*(.36+path*1.25);
 vec3 c=mix(vec3(.0068,.0056,.023),vec3(.033,.061,.148),smoothstep(-.24,.54,p.x-.22*p.y));
 c+=mist+vec3(.065,.089,.18)*exp(-10.*h);
 c+=dust*vec3(1.,.95,.87)*(.60+.72*path);
 if(environment==1)c=mix(vec3(.061,.019,.075),vec3(1.24,.47,.15),exp(-2.8*max(0.,h+st.x*.29)))+mist*vec3(5.,2.,1.)+dust*.36;
 if(environment==2)c=c*vec3(.18,1.17,.77)+vec3(.002,.21,.17)*exp(-4.*length(p-vec2(-.14,.41)));
 return c;
}
void main(){
 vec4 point=inverseVP*vec4(st*2.-1.,.5,1.);
 vec3 ray=normalize(point.xyz/point.w-eye);
 vec2 p=vec2((st.x-.5)*resolution.x/resolution.y,st.y);
 float h=st.y-horizon;
 vec3 c=sky(p+vec2(.018*sin(phase),.009*(1.-cos(phase))),max(h,0.));
 vec3 glow=environment==1?vec3(1.8,.64,.16):environment==2?vec3(.055,.72,.64):vec3(.54,.485,1.34);
 if(h<0.&&ray.z<-.001&&eye.z>0.){
    vec3 pos=eye-eye.z*ray/ray.z;
    float r=length(pos.xy);
    c=mix(vec3(.166,.178,.345),vec3(.058,.066,.145),smoothstep(0.,.28,-h));
    c+=.052*exp(-45.*abs(h+.14));
    c*=environment==1?vec3(1.66,.86,.52):environment==2?vec3(.15,.69,.53):vec3(1.);
    if(r<26.){
       float shade=visibility(pos,light.z);
       float a=atan(pos.y,pos.x)+phase*.125;
       float ticks=1.-smoothstep(.065,.143,abs(fract(a*19.099)-.5));
       float ring=1.-smoothstep(.065,.145,abs(r-7.85));
       ring+= (1.-smoothstep(.086,.20,abs(r-13.4)))*smoothstep(-.74,-.51,cos(8.*a));
       ring+=ticks*step(8.12,r)*step(r,8.56)*.31;
       c+=ring*glow*1.83;
       float contact=length(vec2(abs(pos.x)-1.39,(pos.y+.51)*.50));
       c*=mix(vec3(.19,.18,.26),vec3(1.),mix(shade,1.,.54*smoothstep(2.,19.,r)))*(1.-.7*exp(-3.3*contact*contact));
    }
 }
 float spread=.004+.018*exp(-23.*p.x*p.x);
 float band=exp(-max(0.,h)/spread+min(h,0.)*640.);
 c+=glow*(2.8*band+.35*exp(-abs(h)*39.));
 frag=vec4(c,1.);
}
