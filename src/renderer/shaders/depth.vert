uniform mat4 vp;
void main(){
 vec4 r0,r1,r2;
 skinRows(r0,r1,r2);
 vec3 nWs;
 vec3 pWs=skinPosNormal(r0,r1,r2,nWs);
 gl_Position=vp*vec4(pWs,1.);
}
