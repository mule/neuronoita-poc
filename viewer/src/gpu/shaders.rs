//! All shaders. Every pass draws one rectangle over its target, except
//! particles. In every texture row 0 is the top of the picture.
pub const VERTEX: &str = r#"#version 330
in vec2 pos; out vec2 uv;
void main(){ uv = pos*0.5+0.5; gl_Position = vec4(pos,0.0,1.0); }"#;

/// Light from the open sky, for each pixel travelled through it: at the top and
/// at the bottom of the picture. The rules know nothing of it, so it stays too
/// weak to make a hidden place look lit. A test in `scene.rs` adds it up.
pub const SKY: [[f32; 3]; 2] = [
    [0.000026, 0.000046, 0.000118],
    [0.000080, 0.000062, 0.000140],
];
/// Light from above the picture.
pub const ABOVE: [f32; 3] = [0.010, 0.009, 0.022];

/// Shows whether a card takes this kind of shader at all.
pub const TRIAL: &str = r#"#version 330
in vec2 uv; out vec4 o;
void main(){ o=vec4(uv,0,1); }
"#;
pub const DOT_VERTEX: &str = r#"#version 330
in vec2 pos; in vec2 tex; in vec4 colour; in float kind;
out vec2 uv; out vec4 c; flat out float k;
void main(){ uv=tex; c=colour; k=kind;
  gl_Position = vec4(pos/vec2(320.0,180.0)-1.0, 0.0, 1.0); }"#;

/// Starts every fragment shader. Its numbers and `COMMON` follow.
pub const HEAD: &str = r#"#version 330
out vec4 o;"#;
pub const COMMON: &str = r#"
const float UNSEEN=0.004;       // less than this of a view is none
const vec2 ART=vec2(640,360);   // art pixels, two for each cell
const vec2 LIT=vec2(640,384);   // light is also worked out a little below
const float TAU=6.2831853;
float hash(vec2 p){ vec3 q=fract(vec3(p.xyx)*0.1031); q+=dot(q,q.yzx+33.33); return fract((q.x+q.y)*q.z); }
float vnoise(vec2 p){ vec2 i=floor(p), f=fract(p); f=f*f*(3.0-2.0*f);
  return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y); }
float fbm(vec2 p){ return vnoise(p)*0.5+vnoise(p*2.03+7.1)*0.27+vnoise(p*4.1+3.7)*0.15+vnoise(p*8.3+1.3)*0.08; }
// Tubes hum a little. On average they give 0.94 of their light, as the rules
// assume.
float hum(vec3 tube){ return 0.94+0.06*sin(u[0].x*50.0+dot(tube,vec3(9,5,7))); }
vec3 fire(float h){ return h<0.0?vec3(0):vec3(1.9*smoothstep(0.0,0.45,h), 1.0*smoothstep(0.15,0.9,h), 0.75*smoothstep(0.55,1.3,h)); }
"#;

/// Smooths cells over a few ticks, so that liquid surfaces and gas do not
/// flicker. Channels: coolant, acid, steam, plasma.
pub const FIELD: &str = r#"
uniform sampler2D cells, old; // u0.x: how much is new
void main(){
  ivec2 p=ivec2(gl_FragCoord.xy);
  int id=int(texelFetch(cells,p,0).r*255.0+0.5);
  vec4 now=vec4(id==3,id==5,id==6,id==4);
  o=mix(texelFetch(old,p,0),now,u[0].x); }"#;

/// Light sources and what blocks light, one texel per art pixel.
/// Alpha is absorption per pixel travelled.
pub const EMIT: &str = r#"
uniform sampler2D cells, field, art, chars, smoke, lights;
// u0: time, figure pixels per art pixel
// then for each figure: tile x, y, how much of it shows, and what `SCENE` says
// then CUT: areas of the lamps with sharp shadows, then how sharp they are
// These shine: signs, tubes and lamps, the open sky, acid, coolant, plasma, the
// small lamps on figures, and `lights`, which holds the game's moving lights
// and bolts. The rules know only lamps and moving lights, so the others
// stay too weak to make a hidden place look lit. The exception is plasma, which
// no scene has: it can only be painted. A glow that is only drawn, like the
// haze around a flash, gives no light here.
const int CUT=1+SLOTS;
void main(){
  ivec2 q=ivec2(gl_FragCoord.xy); vec3 e=vec3(0); float a=0.0;
  if(q.y>=360){ o=vec4(0,0,0,2.5); return; }
  int id=int(texelFetch(cells,q/2,0).r*255.0+0.5);
  vec2 at=(vec2(q)+0.5)/ART; vec4 f=texture(field,at); float t=u[0].x;
  vec4 sign=texelFetch(art,q+ivec2(0,720),0);
  if(sign.a>0.0){ float soft=1.0; vec2 p=vec2(q)+0.5;
    for(int i=0;i<LAMPS;i++){ vec4 r=u[CUT+i]; if(p.x>r.x&&p.y>r.y&&p.x<r.z&&p.y<r.w) soft=1.0-u[CUT+LAMPS+i/4][i%4]; }
    e+=sign.rgb*sign.rgb*sign.a*hum(sign.rgb)*soft; }
  // The sky shines in where the wall is broken.
  if(texelFetch(art,q,0).a<0.5) e+=mix(SKY_TOP,SKY_LOW,at.y);
  e+=vec3(0.30,0.85,0.06)*f.g*0.0025*(0.8+0.4*vnoise(vec2(q)*0.06+t*0.5));
  e+=vec3(0.02,0.22,0.42)*f.r*0.004;
  e+=vec3(0.62,0.24,0.06)*f.a*(0.5+0.7*vnoise(vec2(q)*0.2+vec2(0,t*9.0)));
  a+=f.r*0.012+f.g*0.03+f.b*0.02;
  if(id==1){ a=2.5; e=vec3(0); }
  if(id==2){ a+=2.5; e*=0.2; }
  a+=texture(smoke,at).a*0.035;
  if(id!=1) e+=texture(lights,at).rgb;
  int S=int(u[0].y), side=64*S;
  for(int i=0;i<SLOTS;i++) if(u[1+i].z>0.0){
    ivec2 c=q*S-ivec2(floor(u[1+i].xy*u[0].y));
    if(all(greaterThanEqual(c,ivec2(0)))&&all(lessThan(c,ivec2(side)))){
      // Average the finer figure pixels, so small lamps do not blink.
      vec3 lamp=vec3(0); float body=0.0;
      for(int y=0;y<S;y++) for(int x=0;x<S;x++){
        ivec2 k=min(c+ivec2(x,y),ivec2(side-1))+ivec2(i*side,0); vec4 col=texelFetch(chars,k,0);
        if(col.a>0.5){ body+=1.0; lamp+=col.rgb*col.rgb*texelFetch(chars,k+ivec2(0,side),0).b; } }
      float n=u[1+i].z/float(S*S); a+=0.11*body*n; e+=lamp*n*0.20; } }
  o=vec4(e,a); }"#;

/// Light in open space around each point, for surfaces that face the viewer.
/// Alpha counts open texels, so solids do not darken the average.
pub const FILL: &str = r#"
in vec2 uv; uniform sampler2D light, cells;
void main(){ vec3 s=vec3(0); vec2 p=uv*LIT;
  for(int k=0;k<4;k++) s+=textureLod(light,(vec2(k&1,k>>1)*LIT+clamp(p,vec2(0.5),LIT-0.5))/(LIT*vec2(2,4)),0.0).rgb*0.25;
  int id=int(texelFetch(cells,ivec2(min(p,ART-1.0)/2.0),0).r*255.0+0.5);
  float a=(id==1||id==2||p.y>359.0)?0.0:1.0; o=vec4(s*a,a); }"#;

/// Halves a picture. Averaging absorption keeps thin walls dark.
pub const HALVE: &str = r#"
in vec2 uv; uniform sampler2D src; // u0.xy: half a source texel
void main(){ vec2 d=u[0].xy;
  o=(texture(src,uv+vec2(-d.x,-d.y))+texture(src,uv+vec2(d.x,-d.y))+texture(src,uv+vec2(-d.x,d.y))+texture(src,uv+d))*0.25; }"#;

pub const DOT: &str = r#"
in vec2 uv; in vec4 c; flat in float k;
void main(){
  vec2 p=uv*2.0-1.0; float r=dot(p,p); float a=1.0;
  if(k>=1.0){ // smoke, with its own shape in k
    float n=vnoise(uv*3.0+k*17.0)*0.6+vnoise(uv*7.0+k*31.0)*0.4;
    a=smoothstep(1.0,0.0,r)*smoothstep(0.25,0.75,n+0.25*(1.0-r)); a*=c.a; o=vec4(c.rgb*a,a); return; }
  if(k>0.4){ a=max(0.0,1.0-r); a*=a; }
  o=vec4(c.rgb*a*c.a,a*c.a); }"#;

/// The picture itself.
pub const SCENE: &str = r#"
in vec2 uv;
uniform sampler2D cells, field, light, art, artn, chars, add, smoke, prev, fill, fill2, sight;
// u0: time, figure pixels per art pixel, 1 for haze and rain, base light
// then for each figure: tile x, y, how much of it shows, and how well it is made
// out, plus 2 if it is hurt
// Red in `sight` is what the player sees. Alpha of the result is the part that
// figures cover, which the veil never cuts.
#define TIME u[0].x
#define HAZE (u[0].z>0.5)
#define BASE u[0].w
// 768 reads the light on surfaces, where figures throw shadows. 0 reads the
// light in the air, which the figures themselves catch.
float ON_WALL=768.0;
vec3 from(vec2 p,int k){ return textureLod(light,(vec2(k&1,k>>1)*LIT+clamp(p,vec2(0.5),LIT-0.5)+vec2(0,ON_WALL))/(LIT*vec2(2,4)),0.0).rgb; }
const vec2 DIR[4]=vec2[4](vec2(0.7071),vec2(-0.7071,0.7071),vec2(-0.7071),vec2(0.7071,-0.7071));
vec3 mean(vec2 p){ return (from(p,0)+from(p,1)+from(p,2)+from(p,3))*0.25; }
// Light arriving at a surface that faces n, and its gloss.
vec3 lit(vec2 p, vec2 n, float gloss, out vec3 spec){
  spec=vec3(0); float nz=sqrt(max(0.05,1.0-dot(n,n))); vec3 sum=vec3(0);
  for(int k=0;k<4;k++){ vec3 L=from(p,k); float d=dot(n,DIR[k]);
    sum+=L*max(0.0,nz*0.75+d*1.5);
    vec3 h=normalize(vec3(DIR[k],0.8)); spec+=L*pow(max(0.0,dot(vec3(n,nz),h)),14.0)*gloss; }
  return sum*0.25+vec3(0.010,0.011,0.018)*BASE; }
// Light on a figure, from the side it comes from. Never so bright that the
// figure bleaches.
vec3 on_body(vec2 p, vec2 n){
  n=clamp(n*1.25,-0.95,0.95); float nz=sqrt(max(0.05,1.0-dot(n,n))), top=0.0; vec3 sum=vec3(0);
  for(int k=0;k<4;k++){ vec3 L=from(p,k); sum+=L*(max(0.0,nz*0.28+dot(n,DIR[k])*1.9)+0.10); top=max(top,max(L.r,max(L.g,L.b))); }
  return sum*0.75/max(1.0,top*1.05); }
// Light in the open around a solid, which has none inside.
vec3 around(vec2 p){ vec2 c=p/LIT, d=vec2(0.5/40.0,0.5/24.0);
  vec4 s=texture(fill,c+d)+texture(fill,c-d)+texture(fill,c+vec2(d.x,-d.y))+texture(fill,c+vec2(-d.x,d.y));
  d*=2.0;
  vec4 w=texture(fill2,c+d)+texture(fill2,c-d)+texture(fill2,c+vec2(d.x,-d.y))+texture(fill2,c+vec2(-d.x,d.y));
  s+=w*0.35; return s.rgb/(s.a+0.45)*min(1.0,s.a*1.6)+vec3(0.016,0.020,0.034)*BASE; }
vec4 wetAt(vec2 p){ return texture(field,p/ART); }
// Liquid averaged sideways, so that a wandering cell does not break a surface.
float level(vec2 p){ vec4 a=wetAt(p)*2.0+wetAt(p+vec2(3,0))+wetAt(p-vec2(3,0))+wetAt(p+vec2(6,0))+wetAt(p-vec2(6,0));
  return (a.r+a.g)/6.0; }
int cell(ivec2 q){
  if(any(lessThan(q,ivec2(0)))||any(greaterThanEqual(q,ivec2(ART)))) return 1;
  int id=int(texelFetch(cells,q/2,0).r*255.0+0.5); return id==1||id==2?id:0; }
// Solid material at an art pixel. Corners are cut the way pixel-art upscalers
// do it, which turns stairs into slopes.
int solid(ivec2 q){
  int e=cell(q); ivec2 side=(q&1)*2-1;
  int h=cell(q+ivec2(side.x*2,0)), v=cell(q+ivec2(0,side.y*2));
  int ho=cell(q-ivec2(side.x*2,0)), vo=cell(q-ivec2(0,side.y*2));
  return h==v && h!=ho && v!=vo ? h : e; }

// One figure at a point, in figure pixels. Picks whole pixels but softens
// their borders by one screen pixel, so uneven zoom does not make them crawl.
float bodyAt(ivec2 k,int i){ int n=int(64.0*u[0].y); return any(lessThan(k,ivec2(0)))||any(greaterThanEqual(k,ivec2(n)))?0.0:texelFetch(chars,k+ivec2(i*n,0),0).a; }
vec4 who(vec2 c,int i,out vec4 n){
  int side=int(64.0*u[0].y); vec2 g=c-0.5, b=floor(g), f=g-b;
  float big=float(textureSize(prev,0).y)/(ART.y*u[0].y);
  f=clamp((f-0.5)*max(big,1.0)+0.5,0.0,1.0);
  vec4 s=vec4(0); n=vec4(0);
  for(int j=0;j<4;j++){ ivec2 z=ivec2(j&1,j>>1), k=clamp(ivec2(b)+z,ivec2(0),ivec2(side-1))+ivec2(i*side,0);
    float w=(z.x==1?f.x:1.0-f.x)*(z.y==1?f.y:1.0-f.y); vec4 t=texelFetch(chars,k,0); w*=t.a;
    s+=vec4(pow(t.rgb,vec3(2.2))*w,w); n+=texelFetch(chars,k+ivec2(0,side),0)*w; }
  if(s.a>0.001){ s.rgb/=s.a; n/=s.a; } return s; }

// A small sign with a bad contact goes dark for a moment now and then. Only
// the tube: its light in the scene stays, because hiding depends on it.
float stutter(ivec2 q){ float id=floor(texelFetch(artn,q+ivec2(0,720),0).r*255.0+0.5);
  return id>0.0&&hash(vec2(floor(TIME*11.0),id))<0.10?0.35:1.0; }

// The city behind everything, from far to near. Its lights are only here.
vec3 sky(vec2 p){
  float t=TIME; vec2 g=floor(p); float y=g.y/ART.y;
  float mist=fbm(vec2(g.x*0.008+t*0.02,g.y*0.016-t*0.004));
  vec3 smog=mix(vec3(0.005,0.008,0.028),vec3(0.034,0.034,0.092),smoothstep(0.05,0.70,y));
  smog=mix(smog,vec3(0.22,0.055,0.10),smoothstep(0.45,1.0,y)*0.75);
  vec3 c=mix(vec3(0.007,0.008,0.030),smog,smoothstep(-0.25,0.9,y))*(0.6+0.8*mist);
  // A ringed giant behind the smog.
  vec2 m=g-vec2(500,66); float r=length(m);
  if(r<46.0){ vec2 n=m/46.0; float day=clamp(dot(normalize(vec3(n,sqrt(max(0.0,1.0-dot(n,n))))),normalize(vec3(-0.75,-0.45,0.35))),0.0,1.0);
    float band=0.75+0.35*vnoise(vec2(m.x*0.02+3.0,m.y*0.22+m.x*0.05)); c=mix(c,vec3(0.42,0.27,0.40)*band*day*0.34+c*0.35,0.85); }
  vec2 flat_=vec2(m.x*0.94+m.y*0.34,(m.y*0.94-m.x*0.34)*4.2); float ring=length(flat_);
  if(ring>58.0&&ring<88.0&&(r>46.0||flat_.y>0.0)) c+=vec3(0.24,0.17,0.25)*(0.25+0.75*vnoise(vec2(ring*0.55,1.0)))*0.30;
  for(int i=0;i<3;i++){
    float fog=(i==0?0.55:i==1?0.38:0.14)+0.35*(mist-0.5);
    // Air traffic between the rows.
    if(i>0) for(int l=0;l<3;l++){ float lane=float(70+l*34+i*22), speed=(l==1?-1.0:1.0)*float(14+l*7+i*6);
      float at=(g.x+0.5-t*speed)/46.0, car=floor(at), along=fract(at)*46.0, sway=floor(1.5*sin(car*3.0+t*0.4));
      if(hash(vec2(car,lane))>0.55&&abs(g.y-lane-sway)<0.5+float(i-1)&&along<2.0+float(i)*1.5) c+=(speed>0.0?vec3(1.6,0.25,0.12):vec3(1.1,1.2,1.5))*0.55; }
    ivec2 q=ivec2(g)+ivec2(130,0);
    vec4 s=texelFetch(art,q+ivec2(640,i*360),0);
    if(s.a>0.0){ vec3 b=pow(s.rgb,vec3(2.2));
      if(s.a>0.75) b*=(i==0?0.45:i==1?0.60:0.55)*(hash(vec2(q/ivec2(4,5)))>0.985?step(0.4,vnoise(vec2(t*4.0,q.x))):1.0);
      else b+=smog*0.10;
      c=mix(b,smog*(0.45+0.8*mist),clamp(fog*(0.55+0.6*y),0.0,0.95)); }
    // Rain sheets hang between the rows.
    if(HAZE){ vec2 w=vec2((p.x+p.y*0.16)/(1.0+float(i)*0.6),p.y); float s=hash(vec2(floor(w.x),float(i)*7.0));
      float f=fract((w.y-t*(260.0+90.0*float(i)+80.0*s))/(90.0+60.0*s)+s*9.0);
      if(s>0.72-float(i)*0.05) c+=(smog+0.02)*smoothstep(0.86,1.0,f)*(0.30+0.22*float(i)); }
  }
  return c; }
vec3 backdrop(vec2 p){
  ivec2 q=clamp(ivec2(floor(p)),ivec2(0),ivec2(ART)-1);
  vec4 w=texelFetch(art,q,0); vec3 c, sp;
  if(w.a<0.5) c=sky(p);
  else { vec4 n=texelFetch(artn,q,0); vec2 nn=n.xy*2.0-1.0;
    c=pow(w.rgb,vec3(2.2))*lit(p,nn*0.85,n.b*0.35,sp); c+=sp*0.16;
    // Rain runs down the walls outside.
    if(HAZE&&q.x>=INDOORS) c*=0.8+0.5*vnoise(vec2(float(q.x)*0.8,float(q.y)*0.05-TIME*2.0)); }
  vec4 sign=texelFetch(art,q+ivec2(0,720),0);
  if(sign.a>0.0) c=mix(sign.rgb*sign.rgb,vec3(1),0.12)*3.0*hum(sign.rgb)*stutter(q)+0.03;
  return c; }

void main(){
  vec2 wp=uv*ART; float seen=texture(sight,uv).r;
  if(seen<UNSEEN){ // Nothing to draw, unless a figure reaches in.
    bool near=false; for(int i=0;i<SLOTS;i++) near=near||u[1+i].z>0.0&&all(greaterThanEqual(wp,u[1+i].xy))&&all(lessThan(wp,u[1+i].xy+64.0));
    if(!near){ o=vec4(0); return; } }
  float keep=0.0; vec2 pq=floor(wp)+0.5; ivec2 q=ivec2(floor(wp)); float t=TIME;
  int id=solid(q); vec3 sp; vec3 col; float calm=1.0; // 0 behind somebody
  ivec2 cq=q/2; vec4 raw=texelFetch(cells,cq,0); int rid=int(raw.r*255.0+0.5);

  // Liquids. Settled cells use the smoothed field, single drops the raw cell.
  vec2 wob=vec2(0,0.9*sin(pq.x*0.16+t*2.6)+0.6*sin(pq.x*0.37-t*3.7));
  vec4 f=wetAt(pq+wob);
  float wet=f.r+f.g; bool liquid=wet>0.5;
  int below=int(texelFetch(cells,min(cq+ivec2(0,1),ivec2(319,179)),0).r*255.0+0.5);
  vec4 av=(wetAt(pq+vec2(0,-2))+wetAt(pq+vec2(0,2))+wetAt(pq+vec2(1,-4))+wetAt(pq+vec2(-1,4))+wetAt(pq+vec2(1.5,0.5))+wetAt(pq-vec2(1.5,0.5)))/6.0;
  float loose=av.r+av.g;
  if(!liquid&&loose>0.20) liquid=true;
  if((rid==3||rid==5)&&(raw.a>0.5||below==0)&&loose<0.12) liquid=true;
  if(liquid) wet=max(wet,loose);
  bool acid=wet>0.05?f.g+av.g>f.r+av.r:rid==5;

  if(id==1){
    vec4 m=texelFetch(art,q+ivec2(0,360),0); vec4 n=texelFetch(artn,q+ivec2(0,360),0);
    vec2 nn=n.xy*2.0-1.0; vec3 al=pow(m.rgb,vec3(2.2)); float gl=n.b;
    // Edges come from the live cells, so painted, cut and corroded metal has
    // them too.
    float up=float(solid(q-ivec2(0,1))!=1), dn=float(solid(q+ivec2(0,1))!=1);
    float lf=float(solid(q-ivec2(1,0))!=1), rt=float(solid(q+ivec2(1,0))!=1);
    nn=clamp(nn+vec2(rt-lf,dn-up)*0.7,-0.95,0.95);
    if(up+dn+lf+rt>0.0){ al=mix(al,vec3(0.30,0.33,0.40),0.30*up+0.12*(lf+rt)); gl=max(gl,0.6*up); }
    vec3 fl=around(wp); float face=clamp(0.62-0.55*nn.y+0.25*nn.x,0.0,1.4);
    col=al*lit(wp,nn,gl,sp)*1.15+sp*(0.10+0.6*al);
    col+=al*fl*face*1.5+fl*gl*pow(clamp(0.55-0.75*nn.y,0.0,1.0),9.0)*0.30;
    // Wet top edges mirror what stands on them.
    int top=0; for(int i=1;i<=4;i++) if(solid(q-ivec2(0,i))==0){ top=i; break; }
    if(top>0){ vec2 ru=vec2(wp.x+0.7*sin(pq.x*1.7),floor(wp.y)-float(top)*3.0-1.0)/ART;
      if(ru.y>0.0) col+=min(textureLod(prev,ru,0.0).rgb,vec3(2))*0.42*exp(-0.55*float(top-1)); }
    // Fresh corrosion next to acid.
    if(wetAt(pq+vec2(0,-2)).g>0.4&&up>0.5) col+=vec3(0.10,0.35,0.02);
  } else if(id==2){
    float tone=rid==2?raw.g:0.5;
    vec2 g=vec2(0); for(int i=1;i<=3;i++){ int k=i*2-1;
      g.x+=float(solid(q+ivec2(k,0))==0)-float(solid(q-ivec2(k,0))==0);
      g.y+=float(solid(q+ivec2(0,k))==0)-float(solid(q-ivec2(0,k))==0); }
    float grain=hash(vec2(q)+floor(tone*37.0)*3.0);
    vec2 nn=clamp(g*0.26+vec2(grain-0.5,hash(vec2(q.yx)+tone*91.0)-0.5)*0.9,-0.9,0.9);
    vec3 al=mix(vec3(0.22,0.105,0.085),vec3(0.62,0.40,0.27),clamp(tone*0.9+0.35*(grain-0.5),0.0,1.0));
    if(wet>0.2) al*=vec3(0.45,0.55,0.6);
    col=al*lit(wp,nn,0.35,sp)*1.3+sp*0.12+al*around(wp)*clamp(0.75-0.6*nn.y,0.1,1.4);
    // A few grains are glassy.
    if(grain>0.965) col+=sp*2.2+al*mean(wp)*1.2;
    if(solid(q-ivec2(0,1))==0) col*=1.35;
  } else {
    // Whatever stands behind the liquid, bent if there is any.
    vec2 bp=wp; float depth=0.0, body=0.0; vec3 figure=vec3(0); bool narrow=false;
    if(liquid){
      bp+=vec2(sin(pq.y*0.35+t*3.0)+sin(pq.y*0.17-t*1.7+pq.x*0.1),cos(pq.x*0.23+t*2.1))*1.4;
      vec4 east=wetAt(pq+vec2(9,0)), west=wetAt(pq-vec2(9,0));
      narrow=east.r+east.g<0.5&&west.r+west.g<0.5;
      depth=26.0; for(int i=1;i<26;i++){ if(level(pq+wob-vec2(0,i))<0.24){ depth=float(i); break; } }
    }
    col=backdrop(bp); ON_WALL=0.0;
    // Whatever is close behind the player steps back.
    if(u[1].z>0.5) col*=mix(0.50,1.0,smoothstep(9.0,40.0,length(wp-u[1].xy-vec2(32,40))));
    // A lit sign right behind somebody would swallow a white jacket, so the
    // tubes dim there and the haze thins.
    for(int i=0;i<SLOTS;i++) if(u[1+i].z>0.0) calm=min(calm,1.0-u[1+i].z*(1.0-smoothstep(16.0,42.0,length(wp-u[1+i].xy-vec2(32,40)))));
    col=mix(min(col,vec3(0.05)+col*0.03),col,calm);
    // The player has the first slot and stands in front.
    for(int i=SLOTS-1;i>=0;i--) if(u[1+i].z>0.0){
      vec3 was=col; float on=u[1+i].z, there=0.0;
      float S=u[0].y; vec2 cp=(liquid?mix(wp,bp,0.25):wp)*S-floor(u[1+i].xy*S); ivec2 c=ivec2(floor(cp));
      if(all(greaterThanEqual(c,ivec2(1)))&&all(lessThan(c,ivec2(64.0*S)-1))){
        vec4 n; vec4 a=who(cp,i,n); float edge=0.0; vec3 behind=col; bool hurt=u[1+i].w>1.5; float clear=hurt?u[1+i].w-2.0:u[1+i].w;
        for(int j=0;j<4;j++) edge=max(edge,bodyAt(c+ivec2(j==0?1:j==1?-1:0,j==2?1:j==3?-1:0),i));
        if(edge>0.5||a.a>0.5){ behind=hurt?vec3(1.4,0.05,0.08):min(col*0.22,vec3(0.02)); if(a.a<=0.5){ col=behind; figure=vec3(0.004); body=0.75*on; there=1.0; } }
        if(a.a>0.02){
          vec3 al=a.rgb; vec2 nn=n.xy*2.0-1.0;
          // Strong coloured light may tint the figure. The floor keeps it
          // readable in the dark.
          lit(wp,nn,0.6,sp); sp=min(sp,vec3(0.6))*0.4;
          vec3 lamp=on_body(wp,nn); lamp=mix(vec3(max(lamp.r,max(lamp.g,lamp.b))),lamp,0.85);
          col=al*(max(lamp,vec3(0.24*mix(0.12,1.0,clear)))+0.05*max(0.0,-nn.y))+sp*0.08+al*n.b*0.95;
          // Rim light on the side that faces the brightest direction.
          for(int j=0;j<4;j++){ ivec2 s=ivec2(sign(DIR[j]));
            float em=max(1.0-bodyAt(c+ivec2(s.x,0),i),1.0-bodyAt(c+ivec2(0,s.y),i)); col+=em*from(wp,j)*0.055; }
          if(n.b<0.5){ // A steady rim from above and behind, whatever the lamps do.
            float top=1.0-bodyAt(c-ivec2(0,1),i), side=1.0-bodyAt(c-ivec2(1,0),i);
            col+=max(vec3(0.30,0.38,0.55)*top,vec3(0.26,0.15,0.36)*side)*(0.22+0.9*al)*mix(0.20,1.0,clear); }
          col=mix(behind,col,a.a); if(a.a>0.5){ figure=col; body=0.74*on; }
        }
        col=mix(was,col,on); keep=max(keep,max(there,a.a)*on);
      } }
    vec3 L=mean(wp);
    if(liquid){
      if(narrow){
        // Falling water: long bright threads.
        float th=vnoise(vec2(pq.x*0.9,pq.y*0.06-t*7.0)), tw=vnoise(vec2(pq.x*0.5+9.0,pq.y*0.16-t*13.0));
        vec3 tint=acid?vec3(0.35,1.0,0.05):vec3(0.18,0.62,0.95);
        col=mix(col,tint*(L*1.4+(acid?0.45:0.05)),0.55)+tint*(L*2.2+(acid?0.6:0.07))*smoothstep(0.55,0.95,th*0.6+tw*0.5);
      } else {
        if(acid){
          float sw=fbm(pq*0.045+vec2(t*0.10,-t*0.16)), glow=1.0/(1.0+depth*0.22);
          vec3 inner=mix(vec3(0.010,0.045,0.002),vec3(0.13,0.42,0.015),smoothstep(0.30,0.75,sw));
          col=mix(col*vec3(0.30,0.75,0.10),inner,0.74)+vec3(0.30,0.90,0.05)*glow*0.40;
          // Bubbles climb and pop.
          vec2 g=vec2(pq.x/7.0,(pq.y+t*9.0)/11.0); vec2 b=floor(g); float r=hash(b);
          vec2 bc=(g-b-vec2(0.3+0.4*r,0.5))*vec2(7,11); float bd=length(bc);
          if(r>0.72&&bd<0.7+1.1*fract(r*7.0)) col+=vec3(0.35,0.8,0.10)*0.30;
        } else {
          vec3 absorb=exp(-vec3(0.10,0.030,0.016)*(depth+3.0));
          float ca=vnoise(pq*vec2(0.10,0.15)+vec2(t*0.6,t*0.35)), cb=vnoise(pq*vec2(0.12,0.13)-vec2(t*0.5,t*0.2)+5.0);
          float net=pow(1.0-abs(ca-cb),14.0)*exp(-depth*0.035);
          col=col*absorb*0.9+vec3(0.02,0.30,0.52)*(L*0.8+0.012)+vec3(0.25,0.8,1.0)*net*(L*0.9+0.006);
        }
        // Mirror of the last picture, strongest at a shallow angle.
        vec2 ru=(wp-vec2(1.6*sin(pq.y*1.3+t*5.0),2.0*depth+1.0))/ART;
        if(ru.y>0.0&&ru.x>0.0&&ru.x<1.0) col+=min(textureLod(prev,ru,0.0).rgb,vec3(3))*(acid?0.15:0.42)*exp(-depth*0.11);
        if(depth<=1.5) col+=(acid?vec3(0.7,1.3,0.25):vec3(0.45,0.85,1.1))*(L*1.6+0.10);
        else if(depth<=2.5) col*=0.8;
        // Froth where cells keep moving.
        float fr=smoothstep(0.45,1.0,4.0*wet*(1.0-wet))*smoothstep(7.0,1.0,depth)*step(0.62,hash(vec2(q)+floor(t*12.0)));
        col+=fr*(acid?vec3(0.4,0.8,0.1):vec3(0.35,0.55,0.65))*(L+0.05);
      }
      // Whoever is under the surface must stay readable.
      if(body>0.0) col=mix(col,figure,body);
    }
    // Gases.
    vec2 gp=pq+vec2(3.0*(vnoise(pq*0.12+vec2(0,t*3.0))-0.5),0.5);
    vec4 g=(wetAt(gp)*2.0+wetAt(gp+vec2(3,1))+wetAt(gp+vec2(-3,2))+wetAt(gp+vec2(1,-4))+wetAt(gp+vec2(-1,5)))/6.0;
    float st=smoothstep(0.02,0.55,g.b*(0.6+0.9*fbm(pq*0.09+vec2(0,t*1.6))));
    col=mix(col,vec3(0.75,0.82,0.95)*(L*1.5+0.015),st*0.72);
    float pl=g.a*(0.45+1.15*vnoise(vec2(pq.x*0.22,pq.y*0.10+t*8.0)));
    if(pl>0.015) col+=fire(pl*2.1)*1.9;
    // Sparks and smoke only where the player sees, also in front of a figure.
    vec4 s=texture(smoke,pq/ART)*seen;
    col=col*(1.0-s.a)+s.rgb*(L*1.8+0.012)+texture(add,pq/ART).rgb*seen;
  }
  // Light scatters in drifting mist, so beams show in the air. The mist lies
  // between the figures and the wall, so shadows show in it too.
  ON_WALL=768.0;
  if(HAZE){
    float m=fbm(vec2(pq.x*0.011-t*0.035,pq.y*0.022+t*0.012)), low=smoothstep(120.0,320.0,wp.y), k=id==0?1.0:0.35;
    col+=min(mean(wp),vec3(1.5))*(0.025+0.085*m*(0.6+low))*k*(0.25+0.75*calm);
    col=mix(col,vec3(0.030,0.018,0.046)*(0.6+m),0.10*m*k);
  }
  o=vec4(max(col,vec3(0)),keep); }"#;

pub const BLUR_UP: &str = r#"
in vec2 uv; uniform sampler2D src; // u0: a source texel, strength
void main(){ vec2 d=u[0].xy; vec3 c=texture(src,uv).rgb*4.0;
  c+=(texture(src,uv+vec2(d.x,0)).rgb+texture(src,uv-vec2(d.x,0)).rgb+texture(src,uv+vec2(0,d.y)).rgb+texture(src,uv-vec2(0,d.y)).rgb)*2.0;
  c+=texture(src,uv+d).rgb+texture(src,uv-d).rgb+texture(src,uv+vec2(d.x,-d.y)).rgb+texture(src,uv+vec2(-d.x,d.y)).rgb;
  o=vec4(c/16.0*u[0].z,1); }"#;

/// Adds the glow and turns light into screen colours, like film does.
pub const GRADE: &str = r#"
in vec2 uv; uniform sampler2D hdr, bloom; // u0: time, 1 if alpha says what is known, 1 for an old lens and film
void main(){
  vec2 c=uv-0.5; vec3 x=texture(hdr,uv).rgb; bool lens=u[0].z>0.5;
  if(lens){ vec2 s=c*dot(c,c)*0.006; x.r=texture(hdr,uv+s).r; x.b=texture(hdr,uv-s).b; }
  x=(x*0.94+texture(bloom,uv).rgb*0.16)*1.55;
  vec3 col=clamp((x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14),0.0,1.0);
  float l=dot(col,vec3(0.3,0.59,0.11));
  // Cool shadows, warm highlights.
  col+=mix(vec3(-0.004,0.004,0.016),vec3(0.016,0.002,-0.012),smoothstep(0.05,0.7,l));
  col=mix(vec3(l),col,1.14); col=mix(col,col*col*(3.0-2.0*col),0.35);
  col=pow(max(col,vec3(0)),vec3(1.0/2.2));
  // The colours above turn black into night blue. The unknown stays black.
  if(u[0].y>0.5) col*=0.10+0.90*texture(hdr,uv).a;
  if(lens){ col*=1.0-dot(c,c)*0.62; col+=(hash(gl_FragCoord.xy+fract(u[0].x)*311.0)-0.5)*0.022; }
  // Noise below one step hides bands in the dark.
  o=vec4(col+(hash(gl_FragCoord.xy)-0.5)/255.0,1); }"#;

/// Steadies the player's sight and gives it soft edges, at one texel per art
/// pixel. It opens fast and closes slowly. In: red is the view, green a guess of
/// what lies in a small gap, alpha is 1 for metal and dust.
pub const SEE: &str = r#"
uniform sampler2D sight, old; // u0: share of the new value when opening and when closing
void main(){
  ivec2 q=ivec2(gl_FragCoord.xy), c=q/2, end=ivec2(319,179); vec2 p=(vec2(q)+0.5)*0.5; vec4 own=texelFetch(sight,c,0); vec2 v=vec2(0);
  if(own.a>0.5){
    // The faces of walls and heaps, a few cells deep.
    v=own.rg;
    for(int y=-6;y<=6;y++) for(int x=-6;x<=6;x++){ ivec2 k=c+ivec2(x,y);
      float near=(7.0-length(vec2(k)+0.5-p))*0.45; if(near<=0.0||any(lessThan(k,ivec2(0)))||any(greaterThan(k,end))) continue;
      vec4 s=texelFetch(sight,k,0); if(s.a<0.5) v=max(v,s.rg*min(near,1.0)); }
  } else {
    float n=0.0;
    for(int y=-1;y<=1;y++) for(int x=-1;x<=1;x++){ vec4 s=texelFetch(sight,clamp(c+ivec2(x,y),ivec2(0),end),0); if(s.a>0.5) continue;
      vec2 d=max(vec2(0),1.3-abs(vec2(c+ivec2(x,y))+0.5-p)); float w=d.x*d.y; v+=s.rg*w; n+=w; }
    v/=max(n,0.001);
  }
  v=smoothstep(vec2(0.05),vec2(0.60),v); vec2 b=texelFetch(old,q,0).rg;
  o=vec4(mix(b,v,mix(vec2(u[0].y),vec2(u[0].x),step(b,v))),0,1); }"#;

/// Lays the still over the memory where the player sees well.
pub const KEEP: &str = r#"
in vec2 uv; uniform sampler2D still, sight;
void main(){ float m=smoothstep(0.60,0.85,texture(sight,uv).r); o=vec4(texture(still,uv).rgb*m,m); }"#;

/// The same for small gaps that the player has not seen into. It is drawn under
/// what is there, so the first look at a gap stays.
pub const GUESS: &str = r#"
in vec2 uv; uniform sampler2D still, sight;
void main(){ float m=smoothstep(0.50,0.80,texture(sight,uv).g); o=vec4(texture(still,uv).rgb*m,m); }"#;

/// Puts the memory where the player does not see, and marks who is not seen.
pub const VEIL: &str = r#"
in vec2 uv; uniform sampler2D scene, sight, mem, guess, chars;
// u0: time, figure pixels per art pixel
// then for each figure: tile x, y, how strong its mark of the last place is, and
// how strong the warning that it could notice the player
float body(ivec2 k,int i){ int n=int(64.0*u[0].y); return any(lessThan(k,ivec2(0)))||any(greaterThanEqual(k,ivec2(n)))?0.0:step(0.5,texelFetch(chars,k+ivec2(i*n,0),0).a); }
void main(){
  vec4 s=texture(scene,uv); vec2 wp=uv*ART; float t=u[0].x, S=u[0].y, v=max(texture(sight,uv).r,s.a); if(v<UNSEEN) v=0.0;
  ivec2 q=ivec2(clamp(wp,vec2(0),ART-1.0)); vec4 m=texelFetch(mem,q,0), g=texelFetch(guess,q,0); float rest=(1.0-m.a)*g.a;
  // Flat and blue, so nobody takes it for a dark room in sight.
  vec3 c=m.rgb+g.rgb*(1.0-m.a); float l=dot(c,vec3(0.3,0.5,0.2)); l=l/(l+0.09);
  vec3 hid=vec3(0.015,0.026,0.049)*(0.16+l)*(m.a+rest*0.85);
  // What is in sight is never darker than the memory of it.
  vec3 col=mix(hid,s.rgb+hid*0.8,v); float known=max(m.a+rest,v);
  for(int i=1;i<SLOTS;i++){ vec4 f=u[1+i]; if(f.z+f.w<=UNSEEN) continue;
    ivec2 k=ivec2(floor((wp-f.xy)*S)); if(any(lessThan(k,ivec2(-1)))||any(greaterThan(k,ivec2(64.0*S)))) continue;
    float a=body(k,i), edge=max(max(body(k+ivec2(1,0),i),body(k-ivec2(1,0),i)),max(body(k+ivec2(0,1),i),body(k-ivec2(0,1),i)))*(1.0-a);
    // The two differ in more than colour: this one is a still, broken line, and
    // the warning a whole one with stripes that climb and a pulse.
    float gaps=step(0.5,fract((wp.x*0.6+wp.y)*0.125));
    col=mix(col,vec3(0.022,0.055,0.088),a*0.75*f.z)+vec3(0.075,0.25,0.40)*edge*gaps*f.z;
    float stripe=0.55+0.45*step(0.5,fract(wp.y*0.25+t*2.0));
    col=mix(col,vec3(0.30,0.055,0.016)*stripe,a*0.85*f.w)+vec3(1.3,0.28,0.06)*edge*f.w*(0.75+0.25*sin(t*9.0));
    known=max(known,max(a,edge)*max(f.z,f.w)); }
  o=vec4(col,known); }"#;
