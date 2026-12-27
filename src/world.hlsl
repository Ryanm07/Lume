// Espaço local do planeta: +Z aponta para o observador. A malha e o céu usam a mesma câmera.
cbuffer World : register(b0) {
 float4 cam; // proporção, escala, longitude, latitude
 float4 world; // tempo, aurora, semente, qualidade
 float4 live; // grave, agudo, impacto, idade
 float4 music; // gelo, energia, ritmo, timbre
 float4 climate; // grave médio, ar, variação, segunda semente
 float4 geo; // mar, relevo, calor, tempestades
 float4 weather; // gelo natural, cobertura, atmosfera, escala
 float4 orbit; // ângulo, achatamento, raios
 float4 shape; // opacidade e divisões dos anéis, olho da tempestade
 float4 airColor, waterColor, vegetation;
 float4 craters[5];
 float4 moons[4];
 float4 beat; // frente de onda, vórtice, eixo dos ventos, minerais
};
#define heat geo.z
#define storm geo.w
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
float3 halo(){return lerp(airColor.rgb,float3(.33,.76,1),frost);}
float tilt(){return clamp(orbit.y-.55*(cam.w+.17),.05,.92);}
float2 project(float2 p){return p*cam.y/float2(cam.x,1);}
struct Quad{float4 pos:SV_Position;float2 uv:TEXCOORD;};
Quad quad(uint id:SV_VertexID){
 Quad o;float2 v=float2(id==1?3:-1,id==2?3:-1);
 o.pos=float4(v,0,1);o.uv=v*float2(cam.x,1)/cam.y;return o;
}
float4 belt(float2 q,bool front){
 if(shape.x<.001)return 0;
 float2 p=rot(q,orbit.x);
 if((p.y<0)!=front)return 0;
 p.y/=tilt();
 float r=length(p);
 float a=orbit.z,b=orbit.w;
 if(r<a||r>b)return 0;
 float3 pt=float3(q,-p.y*sqrt(1-tilt()*tilt()));
 float lighting=smoothstep(.87,1.07,length(pt-sun()*min(dot(pt,sun()),0)));
 float g=n(float3(r*118,2,4))*.6+n(float3(r*350,5,8))*.4;
 float arc=atan2(p.y,p.x)+clock*.09;
 float rock=n(float3(r*92,arc*120,2));
 float alpha=(.13+.68*g+.27*step(.76,rock))*smoothstep(0,.035,min(r-a,b-r));
 float bands=frac((r-a)/(b-a)*shape.y);
 alpha*=sqrt(shape.x)*smoothstep(0,.075,min(bands,1-bands));
 float3 col=lerp(halo()*.76,float3(1,.88,.67),g*g+rock*.3)*(.19+lighting*(.68+live.z*.24));
 return float4(col*alpha,alpha);
}
// O plano do disco é compartilhado com a projeção das faixas em galaxy.rs.
// Faixas de poeira absorvem a luz por cima dos braços e do núcleo.
float3 spiral(Quad i){
 float2 p=cam.zw+float2(i.uv.x,-i.uv.y);
 float2 q=rot(p,.24);q.y/=.64;
 float r=length(q);
 float3 dustCoord=float3(rot(q,-2.6*r)*3.8,1.73);
 float broad=fb(dustCoord);
 float2 st=rot(q,-4.55*r+.54*(broad-.52));
 float3 u=float3(st.x*13,st.y*29,3);
 float strand=fb(u+3.2*broad);
 float silk=fb(u*5+strand*2);
 float grit=n(u*41);
 float phi=atan2(st.y,st.x);
 float phase=2*phi+2.4*(strand-.5)+.8*(silk-.5);
 float limb=.5+.5*cos(phase);
 float arm=pow(limb,4)+.46*pow(.5+.5*cos(phase+1.28),9);
 float farFade=1-smoothstep(.63,1.18,r);
 float knots=saturate((strand*.5+silk*.3+broad*.2-.24)*2);
 float brightness=(.19+1.04*arm)*knots*farFade*smoothstep(.025,.32,r);
 float3 cloud=lerp(float3(.11,.32,.56),float3(.52,.74,.95),saturate(silk*2-.72));
 cloud=lerp(cloud,float3(.99,.38,.22),smoothstep(.52,.79,broad)*.81);
 float3 col=float3(.008,.014,.039)+float3(.016,.028,.049)*broad;
 col+=cloud*brightness*(.59+.86*pow(grit,6));
 col+=float3(.3,.34,.46)*pow(knots,3)*exp(-2.7*r);
 col+=float3(1,.53,.28)*exp(-5.4*r)*(.58+.4*strand);
 col+=float3(1,.75,.48)*exp(-14*r)*1.15+float3(1,.91,.84)*exp(-38*length(p))*1.6;
 float lane=pow(.5+.5*cos(phase-.81),6)*smoothstep(.29,.69,strand+.52*(silk-.5));
 col*=1-float3(.79,.86,.93)*lane*farFade*smoothstep(.028,.29,r);
 col+=float3(.99,.28,.24)*smoothstep(.63,.85,silk)*arm*farFade*.82;
 // De perto, os braços dão lugar a uma nebulosa presa ao disco, sem esticar.
 float near=smoothstep(2,9,cam.y);
 if(near>0){
  float warp=fb(float3(p*9,7));
  float3 v=float3(p*17+warp*3.4,5+warp*1.6);
  float gas=fb(v);
  float wisp=fb(v*3.6+gas*2.3);
  float veil=smoothstep(.36,.74,gas*.68+wisp*.32);
  float glowing=.16+.84*smoothstep(.1,.9,.5+.5*cos(2*atan2(q.y,q.x)-9.1*r));
  float3 tint=lerp(float3(.10,.27,.50),float3(.66,.24,.27),smoothstep(.46,.66,warp));
  float3 mist=float3(.008,.013,.030)+tint*veil*veil*(.10+.34*glowing)*farFade;
  mist+=float3(.42,.66,.92)*pow(veil*wisp,3)*.30*glowing*farFade;
  mist+=float3(1,.53,.28)*exp(-5.4*r)*(.10+.30*veil)+float3(1,.88,.74)*exp(-30*length(p))*1.5;
  col=lerp(col,mist,near);
  brightness=lerp(brightness,.35*veil,near);
 }
 // Estrelas de fundo com paralaxe em três planos.
 [unroll]for(int j=0;j<3;j++){
   float rate=(j==0?88:j==1?207:397);
   float2 cell=i.uv*cam.y*rate+cam.zw*float2(1,-1)*rate*(.03+.17*j);
   float2 id=floor(cell);
   float pick=hash(id+12);
   float2 delta=frac(cell)-.15-.7*float2(hash(id+8),hash(id+39));
   float s=exp(-dot(delta,delta)*(j==0?135:47));
   col+=lerp(float3(.62,.77,1),float3(1,.88,.75),pick)*s*smoothstep(.934-.24*brightness,1,hash(id+6))*(.26+.88*brightness)*lerp(1,.28,smoothstep(3,15,cam.y));
 }
 if(near>0){
  float2 sky=i.uv*cam.y*25+cam.zw*float2(1,-1)*4;
  float2 spot=floor(sky);
  float2 off=frac(sky)-.2-.6*float2(hash(spot+3),hash(spot+51));
  float shine=smoothstep(.72,1,hash(spot+17));
  col+=lerp(float3(.60,.76,1),float3(1,.86,.70),hash(spot+29))*shine*near*(1.1*exp(-dot(off,off)*1500)+.10*exp(-dot(off,off)*160));
 }
 float grain=hash(floor(i.pos.xy))-.5;
 return max(0,col*(1+.12*grain)+grain*.013);
}
float opacity(){return vegetation.w<0?saturate(-vegetation.w):1;}
float4 debris(Quad i):SV_Target{return opacity()*belt(i.uv,true);}
float4 space(Quad i):SV_Target{
 if(world.y<0)return float4(spiral(i),1);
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
 float backdrop=saturate(-vegetation.w-1);
 if(vegetation.w<0)col*=backdrop;
 float satellite=0;
 col+=tint*weather.z*(.14+.86*k)*(exp(-d*9)*.32+exp(-d*36)*.56)*(.82+.42*live.x+.48*live.z);
 float2 polar=rot(q,shape.z*.52);
 if(world.y>0 && polar.y>.56){
 float az=atan2(polar.x,polar.y)+clock*.04;
 float height=max(0,r-.99);
 float fold=fb(float3(az*6+height*.7,clock*.12,seed));
 float silk=n(float3(az*79+fold*7,height*2,clock*.12));
 float curtain=exp(-height*(7+6*fold))*smoothstep(.56,1.,polar.y)*smoothstep(.22,.64,fold);
 col+=lerp(float3(.1,.85,.62),float3(.23,.44,.91),saturate(height*5))*curtain*world.y*(.36+.45*silk)*(.9+.6*live.y);
 }
 [unroll]for(int m=0;m<4;m++){
 float4 moon=moons[m];
 float life=smoothstep(.07+.19*m,.29+.19*m,age);
 if(moon.y*life<.001)continue;
 float a=clock*(.035+m*.01)+moon.x;
 float2 center=rot(float2(cos(a),sin(a)*.79)*moon.z,moon.w);
 // Limita a órbita vertical no enquadramento inicial, ainda permitindo zoom manual.
 center.y*=min(1.,1.19/(moon.z*length(float2(sin(moon.w),.79*cos(moon.w)))));
 float2 delta=(q-center)/(life*moon.y);
 if(dot(delta,delta)<1){
 satellite=1;
 float3 normal=float3(delta,sqrt(saturate(1-dot(delta,delta))));
 col=(.45+.4*fb(normal*4))*lerp(tint,1,.58)*(.08+.92*saturate(dot(normal,sun())))+tint*.3*pow(1-normal.z,3);
 }}
 float4 band=belt(q,false);
 float mask=vegetation.w<0?max(satellite,band.a+backdrop*(1-band.a)):1;
 return opacity()*float4(col*(1-band.a)+band.rgb,mask);
}
// Caldeiras vulcânicas e impactos com borda elevada.
float caldera(float3 p){
 float d=2;
 [unroll]for(int k=0;k<5;k++){
 float4 crater=craters[k];
 d=min(d,length(p-crater.xyz)/max(.001,crater.w));
 }
 return d;
}
// A frente de onda segue os meridianos locais e se dissipa antes de recomeçar.
float swell(float3 p){
 float distanceToFront=dot(p,normalize(float3(shape.z,.9,shape.w)))+1-beat.x*2;
 return exp(-distanceToFront*distanceToFront*61)*sin(3.14159265*beat.x)*saturate(live.x+live.z+.32*live.y);
}
float terrain(float3 p){
 float3 u=p*(1.6+weather.w);
 u.xy=rot(u.xy,beat.z*.29);
 u.y*=.78+.64*beat.w;
 u+=.68*float3(n(u.zxy),n(u.yzx+7),n(u+11));
 float f=fb(u)+.03*(music.y-.28);
 float ridge=1-abs(f*2-1);
 float r=caldera(p);
 float h=(f-geo.x)*lerp(.18+geo.y*.39,.19,heat)+max(0,f-geo.x)*(.12+.18*geo.y)*n(u*4);
 h+=storm*.11*pow(saturate((f-.21)*1.5),3);
 h+=heat*.045*pow(saturate(ridge),6);
 float rock=.075*exp(-abs(r-.75)*13)-.092*(1-smoothstep(.3,.75,r));
 float cone=(.18+.067*live.x)*saturate(1-r)-.12*(1-smoothstep(.12,.27,r));
 h+=lerp(rock,cone,heat);
 float mountain=smoothstep(.008,.14,h);
 return h+mountain*(.052*live.x+.044*live.z)*(.32+.68*ridge)+.029*swell(p);
}
struct Vertex{float4 pos:SV_Position;float3 p:TEXCOORD0;float3 v:TEXCOORD1;float h:TEXCOORD2;float3 normal:TEXCOORD3;};
Vertex globe(uint id:SV_VertexID){
 uint rows=world.w>.5?192:96;
 float lon=(id%(2*rows+1))*3.14159265/rows;
 float lat=(float(id/(2*rows+1))/rows-.5)*3.14159265;
 float3 p=float3(cos(lon)*cos(lat),sin(lat),sin(lon)*cos(lat));
 float h=terrain(p);
 h+=.019*live.x*(n(p*5)-.25);
 float3 v=orient(p)*(1+max(h,0));
 // Derivadas da altura em duas tangentes suavizam as faces da malha.
 float3 a=normalize(cross(p,abs(p.y)<.97?float3(0,1,0):float3(1,0,0)));
 float3 b=cross(p,a);
 float stepSize=world.w>.5?.009:.018;
 float3 gradient=(terrain(normalize(p+a*stepSize))-terrain(normalize(p-a*stepSize)))*a+
 (terrain(normalize(p+b*stepSize))-terrain(normalize(p-b*stepSize)))*b;
 Vertex o;o.normal=orient(normalize(p-gradient/(stepSize*2)));o.pos=float4(project(v.xy),.5-v.z*.29,1);o.p=p;o.v=v;o.h=h;return o;
}
float clouds(float3 p){
 p.xz=rot(p.xz,clock*(.018+.007*climate.x));
 float2 a=p.xy-shape.zw;
 float spin=smoothstep(.23,.84,beat.y);
 float jets=smoothstep(.7,1.32,abs(beat.z))*(1-.8*spin);
 p.xy=rot(a,(.12+3.18*spin)*exp(-dot(a,a)*3)+.19*sin(clock*.4)+.14*live.y)+shape.zw;
 p.xy=rot(p.xy,beat.z);
 p.y+=jets*.048*sin(7*p.x+clock*.35);
 float3 u=p*float3(2+weather.w-jets,3+weather.w+jets*9,3);
 u+=float3(fb(u),fb(u+12),fb(u-9))*1.45;
 float w=fb(u+clock*.023)+.14*(fb(p*24+clock*.056)-.5);
 w+=storm*spin*(.13*sin(35*length(a)+atan2(a.y,a.x)*3+clock*.28+5*fb(u))-.09);
 float cutoff=.664-.194*weather.y+.082*(beat.w-.5);
 return smoothstep(cutoff,cutoff+.19,w+.016*live.y+.008*live.z);
}
float4 surface(Vertex i):SV_Target{
 float3 p=normalize(i.p),v=normalize(i.v);
 float3 normal=normalize(i.normal);
 if(dot(normal,v)<0)normal=-normal;
 float3 L=sun();
 float light=dot(v,L);
 float day=smoothstep(-.27,.42,light);
 float3 tint=halo();
 float detail=fb(p*39);
 float micro=n(p*227);
 float h=i.h+(detail-.5)*.046;
 float land=smoothstep(-.002,.003,h);
 float slope=saturate(1-dot(v,normal));
 float3 stone=lerp(float3(.19,.12,.085),float3(.86,.68,.46),detail);
 stone*=lerp(float3(.78,.81,1.34),float3(1.23,.97,.73),beat.w);
 float3 green=vegetation.rgb*lerp(float3(.07,.19,.15),float3(.94,.89,.69),detail);
 float3 coast=waterColor.rgb*lerp(.34,1.07,saturate(1+h*32));
 float3 ocean=lerp(waterColor.rgb*.11,coast,exp(min(0,h)*21));
 float3 landColor=lerp(stone,green,saturate((.14-h)*7+age*.65-slope*1.5));
 landColor=lerp(landColor,float3(.98,.66,.32),climate.z*(1-smoothstep(.004,.026,h)));
 landColor=lerp(landColor,stone*float3(.55,.53,.82),storm*.86);
 landColor=lerp(landColor,stone*.36,heat);
 ocean=lerp(ocean,float3(.24,.04,.025),heat);
 float3 base=lerp(ocean,landColor,land);
 float snow=smoothstep(.99,1.18,abs(p.y)+h*1.47+detail*.15+frost*1.42+weather.x*.32);
 snow=max(snow,smoothstep(.15,.24,h))*max(saturate(frost*1.8),saturate(weather.x*2.4-heat*.78-storm*.55));
 base=lerp(base,lerp(float3(.27,.52,.69),float3(.97,1,1),detail+.22),snow);
 base*=.64+.42*detail+.2*micro;
 float3 rough=normalize(v+float3(ddx(detail),-ddy(detail),0)*.56);
 float3 N=normalize(lerp(rough,normal,land*.85));
 float diffuse=saturate(dot(N,L)*.93+.1);
 // Somente a passagem de fundo desenha a atmosfera. Na malha, a luz
 // indireta do céu continua multiplicada pela cor e pela rugosidade da rocha.
 float skylight=saturate(.29+.58*normal.y+.33*normal.z);
 float3 col=base*(.064+.16*skylight+day*(.075+diffuse*.98));
 col+=stone*land*.09*skylight*(1-day)*(1-snow);
 float3 plane=normalize(float3(rot(float2(0,sqrt(1-tilt()*tilt())),-orbit.x),tilt()));
 float lightAngle=dot(L,plane);
 if(abs(lightAngle)>.001){
 float t=-dot(v,plane)/lightAngle;
 float radius=length(v+L*t);
 if(t>0)col*=1-.36*shape.x*smoothstep(orbit.z,orbit.z+.04,radius)*(1-smoothstep(orbit.w-.04,orbit.w,radius));}
 float spec=pow(saturate(dot(reflect(-L,rough),float3(0,0,1))),48);
 float surge=swell(p);
 float foam=exp(-abs(h+.018+.04*live.x)*105)*(.42+.5*live.x);
 float shimmer=smoothstep(.46,.69,detail+.11*live.y);
 col+=(1-land)*(1-snow)*(.4+.6*day)*(1-heat)*(
   float3(1,.92,.72)*spec*(.58+.66*live.y)+
   lerp(waterColor.rgb,1,.44)*(foam*.46+.31*surge+.22*live.y*shimmer+.068*live.z));
 col+=land*(1-snow)*surge*(.19+.19*live.x)*lerp(tint,stone,.37);
 float lava=0;
 if(heat>.01){
 float vein=abs(fb(p*7+detail*.25)-.49);
 lava=(exp(-vein*(136-82*live.x))+.26*exp(-vein*18))*smoothstep(-.04,.028,h+.018);
 lava+=smoothstep(.105,.18,h)*.27+1.65*(1-smoothstep(.12,.29,caldera(p)));
 col+=float3(1,.14+.23*live.x,.018+.06*live.z)*lava*heat*(.71+1.65*live.x+.89*live.z+surge)*(1-snow);
 }
 float towns=smoothstep(.42,.74,n(p*16)) * smoothstep(.57,.86,micro)*smoothstep(.0,.012,h)*(1-smoothstep(.03,.15,h));
 col+=float3(1,.62,.19)*towns*age*4*(1-day)*(1-snow);
 float cover=1-.94*land*smoothstep(.018,.115,h);
 float cloud=clouds(p)*cover;
 float shadow=world.w>.5?clouds(p+float3(-.019,.022,.007))*cover:cloud;
 col*=1-shadow*.38;
 float3 mist=lerp(tint*.16,float3(1,.985,.94),day*(.53+.47*diffuse));
 float folds=fb(p*34+clock*.12);
 mist*=.69+.47*folds+.36*(cloud-shadow)+.18*live.y;
 mist+=tint*.46*live.z*folds;
 {
 mist=lerp(mist,mist*float3(.45,.45,.82)+float3(.33,.52,1)*(.25+.46*live.z+.23*live.x)*cloud*folds,storm);
 col+=storm*float3(.11,.28,.51)*exp(-abs(h-.015)*88)*(.3+.4*live.x);
 }
 col=lerp(col,min(mist,1),cloud*(.24+.20*cloud));

 // Acentos locais: luz nas encostas e nas bordas das nuvens, sem pulsar a tela toda.
 float glint=live.z*(.31*land*detail+.45*cloud*(1-cloud));
 col+=lerp(tint,float3(1,.88,.68),.24)*glint*(.34+.66*day);
 col+=tint*live.y*.13*(1-land)*pow(detail,2);
 col=min(col,.72)+.28*(1-exp(-max(col-.72,0)*3.57));
 return opacity()*float4(pow(max(col,0),.91),1);
}
