// Espaço local do planeta: +Z aponta para o observador. A malha e o céu usam a mesma câmera.
cbuffer World : register(b0) {
 float4 cam; // proporção, escala, longitude, latitude
 float4 world; // tempo, bioma, semente, qualidade
 float4 live; // grave, agudo, impacto, idade
 float4 music; // gelo, energia, ritmo, timbre
 float4 climate; // grave médio, ar, variação, segunda semente
};
#define kind world.y
#define clock world.x
#define age live.w
#define frost music.x
#define seed world.z
Texture3D<float> field:register(t0);
SamplerState linearWrap:register(s0);
float n(float3 p){return field.SampleLevel(linearWrap,(p+float3(seed,climate.w,seed*0.47))/64,0);}
float fb(float3 p){
 float a=n(p)*.53+n(p.yzx*2.08+8)*.265+n(p.zxy*4.23)*.13+n(p*8.59)*.062;
 if(world.w>.5)a+=.03*n(p.zxy*17.2);
 return a;
}
float2 rot(float2 v,float a){float s,c;sincos(a,s,c);return float2(c*v.x-s*v.y,s*v.x+c*v.y);}
float3 orient(float3 v){v.xz=rot(v.xz,cam.z);v.yz=rot(v.yz,cam.w);return v;}
float3 sun(){return normalize(float3(-.81,.66,.38));}
float hash(float2 p){float3 v=frac(p.xyx*float3(.1031,.1030,.0973));v+=dot(v,v.yzx+33.33);return frac((v.x+v.y)*v.z);}
float3 sky(){
 return kind==0?float3(.18,.76,1):kind==1?float3(1,.28,.06):kind==2?float3(.56,.88,.81):kind==3?float3(.49,.36,1):float3(1,.69,.41);
}
float3 halo(){return lerp(sky(),float3(.33,.76,1),frost);}
float2 project(float2 p){return p*cam.y/float2(cam.x,1);}
struct Quad{float4 pos:SV_Position;float2 uv:TEXCOORD;};
Quad quad(uint id:SV_VertexID){
 Quad o;float2 v=float2(id==1?3:-1,id==2?3:-1);
 o.pos=float4(v,0,1);o.uv=v*float2(cam.x,1)/cam.y;return o;
}
float4 belt(float2 q,bool front){
 if(kind!=1 && kind!=4)return 0;
 float2 p=rot(q,kind==1?-.34:.52);
 if((p.y<0)!=front)return 0;
 p.y/=kind==1?.28:.34;
 float r=length(p);
 float a=kind==1?1.23:1.31, b=kind==1?1.83:1.43;
 if(r<a||r>b)return 0;
 float3 pt=float3(p.x,p.y*.28,-p.y);
 float lighting=smoothstep(.87,1.07,length(pt-sun()*min(dot(pt,sun()),0)));
 float g=n(float3(r*118,2,4))*.6+n(float3(r*350,5,8))*.4;
 float arc=atan2(p.y,p.x)+clock*.09;
 float rock=n(float3(r*92,arc*120,2));
 float alpha=(.13+.68*g+.27*step(.76,rock))*smoothstep(0,.035,min(r-a,b-r));
 if(kind==1)alpha*=.1+.9*smoothstep(.006,.022,abs(r-1.62))*smoothstep(.002,.008,abs(r-1.38));
 float3 col=lerp(halo()*.5,float3(1,.88,.67),g*g+rock*.3)*(.19+lighting*(.68+live.z*.16));
 return float4(col*alpha,alpha);
}
float4 debris(Quad i):SV_Target{return belt(i.uv,true);}
float4 space(Quad i):SV_Target{
 float2 q=i.uv;
 float r=length(q), d=max(r-1,0);
 float3 tint=halo();
 float k=saturate(.5+dot(float3(q,0),sun())*.49);
 float3 col=float3(.009,.014,.037)+tint*(.012+.09*exp(-d*2.5));
 float2 v=q*cam.y;
 float dust=fb(float3(v*2,3)+3*fb(float3(v,7)));
 col+=tint*pow(saturate(dust),4)*.29;
 [unroll]for(int j=0;j<3;j++){
 float2 cell=v*(j*54+32)+seed;
 float2 id=floor(cell);
 float rand=hash(id);
 float2 delta=frac(cell)-.15-.7*float2(hash(id+8),hash(id+39));
 col+=smoothstep(.925,1,rand)*exp(-dot(delta,delta)*(350-j*135))*(.52-.16*j)*lerp(tint,1,.6);
 }
 col+=tint*(.14+.86*k)*(exp(-d*9)*.32+exp(-d*36)*.56)*(1+.18*live.x);
 if(kind==0){
 float mid=1.036+.036*sin(q.x*11+clock*.28)+.013*sin(q.x*27+clock*.3);
 col+=float3(.12,1,.68)*exp(-abs(r-mid)*22)*smoothstep(.55,1.,q.y)*(.13+.43*n(float3(q.x*110,q.y*3,clock*.3)));
 }
 [unroll]for(int m=0;m<3;m++){
 float life=smoothstep(.1+.28*m,.32+.28*m,age);
 float a=clock*(.035+m*.01)+.6+m*2.75+seed*.16;
 float2 delta=(q-float2(cos(a)*1.48,sin(a)*1.19))/max(.001,life*(.097-.019*m));
 if(dot(delta,delta)<1){
 float3 normal=float3(delta,sqrt(saturate(1-dot(delta,delta))));
 col=(.45+.4*fb(normal*4))*lerp(tint,1,.58)*(.08+.92*saturate(dot(normal,sun())))+tint*.3*pow(1-normal.z,3);
 }}
 float4 band=belt(q,false);
 return float4(col*(1-band.a)+band.rgb,1);
}
float terrain(float3 p){
 float3 u=p*(2.65+climate.z*4+music.z*.06);
 u+=.68*float3(n(u.zxy),n(u.yzx+7),n(u+11));
 float f=fb(u);
 float ridge=1-abs(f*2-1);
 if(kind==1)return (f-.48)*.2+.055*pow(ridge,6)+.018*live.x*ridge;
 if(kind==3)return pow(saturate((f-.21)*1.5),3)*.32-.025;
 float sea=kind==0?.58:kind==2?.415:.515;
 return (f-sea)*(kind==2?.55:.24)+max(0,f-sea)*(.2+.08*live.x)*n(u*4);
}
struct Vertex{float4 pos:SV_Position;float3 p:TEXCOORD0;float3 v:TEXCOORD1;float h:TEXCOORD2;};
Vertex globe(uint id:SV_VertexID){
 uint rows=world.w>.5?192:96;
 float lon=(id%(2*rows+1))*3.14159265/rows;
 float lat=(float(id/(2*rows+1))/rows-.5)*3.14159265;
 float3 p=float3(cos(lon)*cos(lat),sin(lat),sin(lon)*cos(lat));
 float h=terrain(p);
 float3 v=orient(p)*(1+max(h,0));
 Vertex o;o.pos=float4(project(v.xy),.5-v.z*.29,1);o.p=p;o.v=v;o.h=h;return o;
}
float clouds(float3 p){
 p.xz=rot(p.xz,clock*(.018+.007*climate.x));
 float2 a=p.xy-float2(.24,.35);
 if(kind==3||kind==0)p.xy=rot(a,2.7*exp(-dot(a,a)*3)+.2*sin(clock*.4))+float2(.24,.35);
 float3 u=p*float3(3,5,3);
 u+=float3(fb(u),fb(u+12),fb(u-9))*1.45;
 float w=fb(u+clock*.023);
 float cutoff=kind==1?.67:kind==3?.42:kind==4?.49:.53;
 return smoothstep(cutoff,cutoff+.19,w+live.y*.032);
}
float4 surface(Vertex i):SV_Target{
 float3 p=normalize(i.p),v=normalize(i.v);
 float3 normal=normalize(cross(ddy(i.v),ddx(i.v)));
 if(dot(normal,v)<0)normal=-normal;
 float3 L=sun();
 float light=dot(v,L), rim=1-saturate(v.z);
 float day=smoothstep(-.27,.42,light);
 float3 tint=halo();
 float detail=fb(p*39);
 float micro=n(p*227);
 float h=i.h+(detail-.5)*.046;
 float land=smoothstep(-.002,.003,h);
 float slope=saturate(1-dot(v,normal));
 float3 stone=lerp(float3(.19,.12,.085),float3(.86,.68,.46),detail);
 float3 green=lerp(float3(.04,.18,.12),float3(.5,.72,.21),detail);
 float3 coast=lerp(float3(.04,.35,.49),float3(.11,.93,.77),saturate(1+h*32));
 float3 ocean=lerp(float3(.01,.048,.17),coast,exp(min(0,h)*21));
 float3 landColor=lerp(stone,green,saturate((.14-h)*7+age*.65-slope*1.5));
 if(kind==4)landColor=lerp(float3(.98,.66,.32),green,smoothstep(.004,.026,h));
 if(kind==3){landColor=stone*float3(.55,.53,.82);ocean=float3(.05,.025,.105);}
 if(kind==1){landColor=stone*.44;ocean=float3(.24,.04,.025);}
 float3 base=lerp(ocean,landColor,land);
 float snow=smoothstep(.82,.98,abs(p.y)+h*1.67+detail*.15+frost*1.26);
 snow=max(snow,smoothstep(.145,.24,h));
 base=lerp(base,lerp(float3(.27,.52,.69),float3(.97,1,1),detail+.22),snow);
 base*=.72+.36*detail+.18*micro;
 float3 rough=normalize(v+float3(ddx(detail),-ddy(detail),0)*.56);
 float3 N=normalize(lerp(rough,normal,land*.85));
 float diffuse=saturate(dot(N,L)*.93+.1);
 float3 col=base*(.06+day*(.14+diffuse*1.12));
 float spec=pow(saturate(dot(reflect(-L,rough),float3(0,0,1))),48);
 col+=float3(1,.92,.72)*spec*(1-land)*(.62+.35*live.y);
 float lava=0;
 if(kind==1){
 float vein=abs(fb(p*7+detail*.25)-.49);
 lava=(exp(-vein*104)+.18*exp(-vein*18))*smoothstep(-.04,.028,h+.018);
 lava+=smoothstep(.065,.11,h)*.75;
 col+=float3(1,.21,.018)*lava*(1.1+.74*live.x+.32*live.z)*(1-snow);
 }
 float towns=smoothstep(.55,.76,n(p*20)) * smoothstep(.67,.84,micro)*smoothstep(.0,.012,h)*(1-smoothstep(.03,.11,h));
 col+=float3(1,.64,.23)*towns*age*3*(1-day)*(1-snow);
 float cloud=clouds(p);
 float shadow=world.w>.5?clouds(p+float3(-.019,.022,.007)):cloud;
 col*=1-shadow*.38;
 float3 mist=lerp(tint*.16,float3(1,.985,.94),day*(.53+.47*diffuse));
 if(kind==3)mist=mist*float3(.58,.49,.85)+tint*live.z*.42*pow(cloud,3);
 col=lerp(col,mist,cloud*(.54+.36*cloud));
 col+=tint*pow(rim,2.6)*(.26+.63*day+.19*live.y);
 col+=tint*.12*day*rim;
 return float4(pow(max(col,0),.88),1);
}
