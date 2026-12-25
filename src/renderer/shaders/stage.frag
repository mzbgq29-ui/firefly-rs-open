in vec2 st;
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
vec3 sky(vec2 p,float h,int environment,float phase){
 vec2 k=p*vec2(4.,6.);k.y+=k.x*.64;
 float cloud=.46*noise(k)+.26*noise(2.3*k)+.17*noise(5.4*k)+.11*noise(16.*k);
 float path=1.-smoothstep(.0,.33,abs(p.y-.4-.69*p.x+.16*cloud));
 float dust=stars(p*41.,.034)+.44*stars(p*64.+7.,.044)+.051*stars(p*113.,.125);
 vec3 mist=mix(vec3(.045,.012,.079),vec3(.009,.043,.075),.5+.5*sin(phase))*pow(cloud*1.62,3.)*(.36+path*1.25);
 vec3 c=mix(vec3(.0065,.0056,.023),vec3(.014,.018,.057),smoothstep(-.24,.54,p.x-.22*p.y));
 c+=mist+vec3(.113,.166,.338)*exp(-10.8*h);
 c+=dust*vec3(.69,.876,1.12)*(.67+.85*path);
 if(environment==1)c=mix(vec3(.061,.019,.075),vec3(1.24,.47,.15),exp(-2.8*max(0.,h+st.x*.29)))+mist*vec3(5.,2.,1.)+dust*.36;
 if(environment==2)c=c*vec3(.18,1.17,.77)+vec3(.002,.21,.17)*exp(-4.*length(p-vec2(-.14,.41)));
 return c;
}
void main(){
 int environment=int(lightEnv.w+0.5);
 vec3 light=lightEnv.xyz;
 vec3 eye=eyeTaps.xyz;
 vec2 resolution=screen.xy;
 vec3 sideAxis=stageParams.xyz;
 float phase=stageParams.w;
 float horizon=extra.x;
 vec4 point=inverseVP*vec4(st*2.-1.,.5,1.);
 vec3 ray=normalize(point.xyz/point.w-eye);
 vec2 p=vec2((st.x-.5)*resolution.x/resolution.y,st.y);
 float h=st.y-horizon-.006+.052*p.x*p.x;
 vec3 c=sky(p+vec2(.28*sin(phase),.049*(1.-cos(phase))),max(h,0.),environment,phase);
 vec3 glow=environment==1?vec3(1.8,.64,.16):environment==2?vec3(.055,.72,.64):vec3(.54,.485,1.34);
 if(h<0.&&ray.z<-.001&&eye.z>0.){
    vec3 pos=eye-eye.z*ray/ray.z;
    float r=length(pos.xy);
    c=mix(vec3(.144,.153,.316),vec3(.077,.082,.164),smoothstep(0.,.28,-h));
    c+=.052*exp(-45.*abs(h+.14));
    c*=environment==1?vec3(1.66,.86,.52):environment==2?vec3(.15,.69,.53):vec3(1.);
    if(r<26.){
       float shade=visibility(pos,light.z);
       // Both ring segment counts repeat at a quarter revolution.
       float a=atan(pos.y,pos.x)-phase*.25;
       float aa=clamp(fwidth(r)*.46,.024,.27);
       float segment=smoothstep(-.70,-.66,cos(a*8.));
       float inner=1.-smoothstep(.08-aa,.08+aa,abs(r-8.1));
       float outer=1.-smoothstep(.096-aa,.096+aa,abs(r-14.9));
       c+=glow*2.12*(inner*segment+outer*smoothstep(-.55,-.48,cos(12.*a)));
       c+=glow*.045*exp(-abs(r-8.1)*3.2)*segment;
       if(environment==0){
          vec3 mirrorPos=pos-2.*sideAxis*dot(pos,sideAxis);
          float fillShadow=visibility(mirrorPos+sideAxis*(.19*dot(pos,cross(sideAxis,vec3(0.,0.,-1.)))),light.z);
          c*=mix(.785,1.,fillShadow);
       }
       float contact=length(vec2(abs(pos.x)-1.39,(pos.y+.51)*.50));
       c*=mix(vec3(.19,.18,.26),vec3(1.),mix(shade,1.,.66*smoothstep(2.,15.,r)))*(1.-.7*exp(-3.3*contact*contact));
    }
 }
 float spread=.0037+.011*exp(-24.*p.x*p.x);
 float band=exp(-max(0.,h)/spread+min(h,0.)*640.);
 c+=glow*(3.58*band+.41*exp(-abs(h)*47.));
 if(environment==0){
    float upper=st.y-.97-.054*p.x*p.x;
    c+=vec3(.091,.094,.132)*exp(-abs(upper)*180.);
    c*=1.-.20*smoothstep(.26,1.12,length(p-vec2(0.,.53)));
 }
 frag=vec4(c,1.);
}
