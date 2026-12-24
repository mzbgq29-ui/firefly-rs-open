uniform sampler2D depthMap;
uniform mat4 lightVP;
uniform int taps;
uniform vec3 light;
const vec2 disk[16]=vec2[16](
 vec2(.13,.11),vec2(-.49,.15),vec2(.34,-.70),vec2(.65,.53),
 vec2(-.65,-.55),vec2(.03,.76),vec2(.84,-.12),vec2(-.78,.50),
 vec2(-.11,-.38),vec2(.38,.38),vec2(-.94,-.07),vec2(.02,-.96),
 vec2(.49,-.24),vec2(-.36,.88),vec2(-.38,-.77),vec2(.92,.28));
float visibility(vec3 pos,float nl){
 vec3 p=(lightVP*vec4(pos,1.)).xyz*.5+.5;
 // Receiver plane depth gradient in light UVs. Slanted pleats must not shadow themselves.
 vec3 dx=dFdx(p),dy=dFdy(p);
 float det=dx.x*dy.y-dx.y*dy.x;
 vec2 slope=vec2(dx.z*dy.y-dy.z*dx.y,dx.x*dy.z-dy.x*dx.z);
 slope=abs(det)>1e-10?clamp(slope/det,vec2(-1.5),vec2(1.5)):vec2(0.);
 if(any(lessThan(p,vec3(0.)))||any(greaterThan(p,vec3(1.))))return 1.;
 float pix=1./float(textureSize(depthMap,0).x);
 float z=p.z-(.00058+(.55+1.55*(1.-clamp(nl,0.,1.)))*pix);
 float blockers=0.,sum=0.;
 for(int i=0;i<taps;++i){
    vec2 off=disk[i]*.0038;
    float b=texture(depthMap,p.xy+off).r-dot(off,slope);
    if(b<z){sum+=b;blockers+=1.;}
 }
 if(blockers==0.)return 1.;
 float radius=clamp((z-sum/blockers)*.083,1.25*pix,.012);
 float vis=0.;
 // Rotate the disk at screen-pixel scale to break up repeated blocker silhouettes.
 float theta=6.283185*fract(52.982*fract(dot(floor(gl_FragCoord.xy),vec2(.06711,.005837))));
 vec2 cs=vec2(cos(theta),sin(theta));
 mat2 rot=mat2(cs,vec2(-cs.y,cs.x));
 for(int i=0;i<taps;++i){
    vec2 off=rot*disk[i]*radius;
    float test=texture(depthMap,p.xy+off).r-z-dot(off,slope);
    vis+=smoothstep(-pix*.67,pix*.67,test);
 }
 return vis/float(taps);
}
