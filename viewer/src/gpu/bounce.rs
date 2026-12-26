//! The shaders that spread light: bounces, sharp shadows, and both put
//! together. The light that arrives at every art pixel is kept for four
//! diagonal directions, as four tiles of one picture.

/// Numbers of the sharp lamps and the figures, for `SHADOW` and `GATHER`.
const NUMBERS: &str = r#"
// Four rows for each lamp: x, y, radius, where figures begin; strength, spill,
// distance from the wall, holder; direction; colour. See `Choice::numbers`.
// Then REST: figure pixels per art pixel, rays, soft light
// Then for each figure: tile x, y, how much of it shows; and the box around it.
const int REST=LAMPS*4, WHO=REST+1;
const vec2 DIR[4]=vec2[4](vec2(0.7071),vec2(-0.7071,0.7071),vec2(-0.7071),vec2(0.7071,-0.7071));
// The rules' fall-off, a little rounder at the lamp itself. What is too weak to
// see is left out.
float strength(int i, vec2 p){
  vec4 b=u[i*4+1]; if(b.x<=0.0) return 0.0;
  vec2 v=p-u[i*4].xy, way=u[i*4+2].xy; float r=length(v), g=b.x/sqrt(r*r+16.0);
  if(g<FAINT) return 0.0;
  if(way!=vec2(0)) g*=clamp((dot(v/max(r,0.01),way)-CONE.y)/(CONE.x-CONE.y),0.0,1.0)+b.y;
  return g*smoothstep(FAINT,FAINT*2.0,g); }
// Height of what is painted on the wall behind, in pixels.
float height(vec2 p){ return texelFetch(artn,ivec2(clamp(p,vec2(0),ART-1.0)),0).a*16.0; }
bool body(vec2 p, int i){ float S=u[REST].x; int side=int(64.0*S); ivec2 c=ivec2(floor(p*S)-floor(u[WHO+i*2].xy*S));
  if(any(lessThan(c,ivec2(0)))||any(greaterThanEqual(c,ivec2(side)))) return false;
  return texelFetch(chars,c+ivec2(i*side,0),0).a>0.5; }
float shown(int i){ return u[WHO+i*2].z; }
"#;

/// Walks cells one by one, so nothing thin is ever stepped over.
const WALK: &str = r#"
// Light left after one cell of coolant, acid and steam. See `pass` in light.rs.
const vec3 WET=vec3(0.977,0.938,0.961);
// Share of light that gets from p to l. A point inside a wall may be lit
// through the first few cells of that wall. A single falling grain dims the
// light, a few of them together block it. Liquids and steam take what they take
// in the rules, whose tiles count a slanted way as its longer side.
float path(vec2 p, vec2 l){
  vec2 a=p/2.0, d=l/2.0-a; ivec2 c=ivec2(floor(a)), e=ivec2(floor(l/2.0)), st=ivec2(sign(d));
  vec2 inv=1.0/max(abs(d),vec2(1e-5)), t=(vec2(st.x>0?1.0-fract(a.x):fract(a.x),st.y>0?1.0-fract(a.y):fract(a.y)))*inv; float T=1.0; bool in_wall=true;
  float way=max(abs(d.x),abs(d.y))/max(abs(d.x)+abs(d.y),1e-4);
  for(int i=0;i<520;i++){
    int id=int(texelFetch(cells,c,0).r*255.0+0.5);
    if(id==1||id==2){ if(!in_wall){ if(id==1) return 0.0; T*=0.30; if(T<0.01) return 0.0; } else if(i>4) return 0.0; else if(i>0) T*=0.45; } else { in_wall=false; if(id==3) T*=pow(WET.x,way); else if(id==5) T*=pow(WET.y,way); else if(id==6) T*=pow(WET.z,way); }
    if(c==e) return T;
    if(t.x<t.y){ t.x+=inv.x; c.x+=st.x; } else { t.y+=inv.y; c.y+=st.y; }
    if(any(lessThan(c,ivec2(0)))||any(greaterThanEqual(c,ivec2(ART/2.0)))) return T;
  } return 0.0; }
"#;

/// How much of each sharp lamp arrives. Each of four tiles holds two lamps:
/// light on surfaces, then light in the air, which figures and smoke catch.
const SHADOW: &str = r#"
// Where the line from a to b crosses the box around a figure.
bool crosses(vec2 a, vec2 b, int i, out vec2 t){
  vec4 box=u[WHO+i*2+1]; vec2 d=b-a; d=mix(d,vec2(1e-4),lessThan(abs(d),vec2(1e-4)));
  vec2 s=(box.xy-a)/d, e=(box.zw-a)/d, n=min(s,e), f=max(s,e); t=vec2(max(max(n.x,n.y),0.0),min(min(f.x,f.y),1.0)); return t.x<t.y; }
// What is left of the light after the figures between a and b.
float figures(vec2 a, vec2 b, float holder){
  float T=1.0; for(int i=0;i<SLOTS;i++){ vec2 t; if(shown(i)<=0.0||float(i)==holder||!crosses(a,b,i,t)) continue;
    vec2 s=mix(a,b,t.x), e=mix(a,b,t.y); int n=clamp(int(ceil(distance(s,e))),1,40);
    for(int j=0;j<n;j++) if(body(mix(s,e,(float(j)+0.5)/float(n)),i)){ T*=mix(1.0,0.40,shown(i)); if(T<0.02) return 0.0; } }
  return T; }
// Pipes, posts and frames on the wall shade the bricks next to them.
float relief(vec2 p, vec2 l, float depth){
  vec2 v=l-p; float r=length(v), h=height(p), T=1.0; v/=max(r,1.0);
  for(int i=0;i<5;i++){ float s=float[5](1.0,2.5,4.5,7.0,10.0)[i]; if(s>=r) break;
    T=min(T,1.0-0.75*smoothstep(0.1,0.9,height(p+v*s)-h-s*depth/max(r,1.0))); }
  return T; }
void main(){
  ivec2 fc=ivec2(gl_FragCoord.xy), tile=fc/ivec2(LIT), q=fc-tile*ivec2(LIT); o=vec4(0); if(q.y>=360) return;
  vec2 p=vec2(q)+0.5; int id=int(texelFetch(cells,q/2,0).r*255.0+0.5); bool solid=id==1||id==2;
  for(int k=0;k<2;k++){ int i=(tile.x+tile.y*2)*2+k; if(strength(i,p)<=0.0) continue;
    vec2 at=u[i*4].xy, v=p-at, side=vec2(-v.y,v.x)/max(length(v),0.01)*u[i*4].z; float depth=u[i*4+1].z, holder=u[i*4+1].w, air=0.0, wall=0.0;
    // The outermost two rays first. Between two that find the same there is no
    // edge of a shadow, and most pixels are like that.
    int n=int(u[REST].y); vec2 first=vec2(0);
    for(int j=0;j<n;j++){
      if(j==1) first=vec2(air,wall); else if(j==2&&all(lessThan(abs(2.0*first-vec2(air,wall)),vec2(0.01)))){ n=2; break; }
      float place=float(j==0?0:j==1?n-1:j-1);
      vec2 l=at+side*((place+0.5)/float(n)*2.0-1.0); float a=path(p,l); if(a<=0.0) continue; air+=a;
      // A figure stands a little in front of the wall behind it, so its shadow
      // there is larger and moved. On the floor it starts at the feet.
      wall+=a*(solid?figures(p,l,holder):figures(mix(p,l,u[i*4].w/depth),mix(p,l,min(7.0/depth,0.95)),holder)); }
    air/=float(n); wall/=float(n);
    if(!solid&&wall>0.0) wall*=relief(p,at,depth);
    if(k==0) o.xy=vec2(wall,air); else o.zw=vec2(wall,air); } }"#;

/// Puts soft and sharp light together. The upper half is light in the air, the
/// lower half light on surfaces with every shadow. It also carries light a few
/// pixels into solids, so that their faces can be drawn.
const GATHER: &str = r#"
float near(vec2 p){ return textureLod(blur,clamp(p,vec2(2),ART-2.0)/LIT,0.0).a; }
// The part of nine points around p that figures cover: the soft shade that they
// leave on what is close to them.
float shade(vec2 p, vec2 d, bool solid){
  float s=0.0;
  for(int i=0;i<SLOTS;i++){ vec4 box=u[WHO+i*2+1];
    if(shown(i)<=0.0||any(lessThan(p,box.xy-10.0))||any(greaterThan(p,box.zw+10.0))) continue;
    for(int j=0;j<9;j++){ vec2 at;
      if(solid) at=vec2(float(j%3-1)*1.5,-1.5-float(j/3)*2.0);
      else { float a=(float(j%3)-1.0)*0.45, m=float[3](2.5,5.5,9.5)[j/3]; at=mat2(cos(a),sin(a),-sin(a),cos(a))*d*m; }
      if(body(p+at,i)) s+=shown(i)/9.0; } }
  return min(s,1.0); }
void main(){
  ivec2 fc=ivec2(gl_FragCoord.xy); bool wall=fc.y>=768; if(wall) fc.y-=768;
  ivec2 tile=fc/ivec2(LIT), q=fc-tile*ivec2(LIT); int k=tile.x+tile.y*2; o=vec4(0); if(q.y>=360) return;
  vec2 p=vec2(q)+0.5, base=vec2(tile*ivec2(LIT))+0.5, d=DIR[k]; bool solid=texelFetch(emit,q,0).a>=1.0; vec3 c=vec3(0);
  if(!solid) c=textureLod(light,(base-0.5+clamp(p,vec2(1),LIT-1.0))/(LIT*2.0),0.0).rgb;
  else { float w=0.0, best=0.0;
    for(int i=0;i<8;i++){ ivec2 e=ivec2[8](ivec2(1,0),ivec2(-1,0),ivec2(0,1),ivec2(0,-1),ivec2(1,1),ivec2(-1,1),ivec2(1,-1),ivec2(-1,-1))[i];
      for(int r=1;r<=9;r+=(r<3?1:2)){ ivec2 s=q+e*r;
        if(any(lessThan(s,ivec2(0)))||s.x>=640||s.y>=360) break;
        if(texelFetch(emit,s,0).a<1.0){ float g=exp(-float(r)*(i>3?1.41:1.0)*0.30); c+=textureLod(light,(base+vec2(s))/(LIT*2.0),0.0).rgb*g; w+=g; best=max(best,g); break; } } }
    if(w>0.0) c*=best*1.2/w; }
  c*=u[REST].z;
  if(wall){
    if(!solid){ float h=height(p), T=1.0;
      for(int i=0;i<4;i++){ float s=float[4](1.5,3.0,5.0,8.0)[i]; T=min(T,1.0-0.65*smoothstep(0.2,1.2,height(p+d*s)-h-s*0.30)); } c*=T;
      // Dark corners where the wall meets metal and dust.
      c*=(1.0-0.55*smoothstep(0.25,1.9,near(p+d*5.0)))*(1.0-0.30*smoothstep(0.15,1.6,near(p))); }
    c*=1.0-(solid?0.75:0.72)*shade(p,d,solid); }
  for(int i=0;i<LAMPS;i++){ float g=strength(i,p); if(g<=0.0) continue;
    vec4 v=texelFetch(vis,q+ivec2(i/2%2,i/4)*ivec2(LIT),0); float s=i%2==0?(wall?v.x:v.y):(wall?v.z:v.w); if(s<=0.0) continue;
    // The squares of the four directions add up to one, so the mean is g.
    // Right at the lamp there is no direction, so each gets the mean.
    vec2 to=u[i*4].xy-p; float r=length(to), w=r>0.01?max(0.0,dot(to/r,d)):0.5; c+=4.0*u[i*4+3].rgb*(g*s*w*w); }
  o=vec4(c,1); }"#;

pub fn shadow() -> String {
    format!("uniform sampler2D cells, chars, artn;{NUMBERS}{WALK}{SHADOW}")
}
pub fn gather() -> String {
    format!("uniform sampler2D light, emit, vis, blur, artn, chars;{NUMBERS}{GATHER}")
}

/// Light that solid surfaces and the back wall send on, added to what shines.
/// It reads the light of the picture before, so each picture adds one bounce.
/// There is one tile for each direction group of rays, holding only the faces
/// those rays can see. Otherwise a thin wall lit on one side glows on both.
pub const BOUNCE: &str = r#"
uniform sampler2D emit, light, soft, art, cells;
// u0: what surfaces send back, what the wall does for each pixel, share of the
// sharp lamps that bounces
const vec2 DIR[4]=vec2[4](vec2(0.7071),vec2(-0.7071,0.7071),vec2(-0.7071),vec2(0.7071,-0.7071));
vec3 from(vec2 p,int k){ vec2 c=vec2(k&1,k>>1)*LIT+clamp(p,vec2(1.0),LIT-1.0);
  return mix(textureLod(soft,c/(LIT*2.0),0.0).rgb,textureLod(light,c/(LIT*vec2(2,4)),0.0).rgb,u[0].z); }
void main(){
  ivec2 fc=ivec2(gl_FragCoord.xy), tile=fc/ivec2(LIT), q=fc-tile*ivec2(LIT); vec4 m=texelFetch(emit,q,0); o=m;
  if(q.y>=360) return;
  vec2 ray=DIR[tile.x+tile.y*2], p=vec2(q)+0.5;
  if(m.a>1.0){
    int id=int(texelFetch(cells,q/2,0).r*255.0+0.5);
    vec3 al=id==2?vec3(0.72,0.50,0.36):texelFetch(art,q+ivec2(0,360),0).rgb; al=min(al*u[0].x,vec3(0.85));
    vec3 sum=vec3(0); float w=0.0;
    for(int i=0;i<8;i++){ ivec2 d=ivec2[8](ivec2(1,0),ivec2(-1,0),ivec2(0,1),ivec2(0,-1),ivec2(1,1),ivec2(-1,1),ivec2(1,-1),ivec2(-1,-1))[i];
      if(dot(vec2(d),ray)>-0.1) continue;
      // The far, blurred levels need the glow to be as deep as their texels.
      for(int r=1;r<=8;r*=2){ ivec2 s=q+d*r;
        if(any(lessThan(s,ivec2(0)))||s.x>=640||s.y>=360) break;
        if(texelFetch(emit,s,0).a<1.0){ vec2 n=normalize(vec2(d)), at=vec2(s)+0.5; vec3 E=vec3(0); float c=0.0;
          for(int k=0;k<4;k++){ float g=max(0.0,dot(DIR[k],n)); E+=from(at,k)*g; c+=g; }
          float g=1.0/float(r); sum+=E/c*g; w+=g; break; } } }
    if(w>0.0) o.rgb+=al*sum/w*m.a;
  } else if(texelFetch(art,q,0).a>0.5){
    // The wall behind catches light and gives some of it back to the room.
    vec3 al=min(texelFetch(art,q,0).rgb*2.3,vec3(0.80)), L=vec3(0);
    for(int k=0;k<4;k++) L+=from(p,k)*0.25;
    o.rgb+=al*L*u[0].y; o.a+=u[0].y;
  } }"#;

/// One radiance cascade. Level n has probes 2^n points apart, 4^(n+1)
/// directions, and covers a ring of distances that grows by four each level.
/// Texels are grouped by direction, so the coarser level can be read with
/// ordinary bilinear filtering. Fine probes ignore neighbours behind a wall.
pub const CASCADE: &str = r#"
uniform sampler2D scene, upper, near;
// u0: level, start, length, steps    u1: last level, art pixels between points,
// half a texel of the scene picture
vec2 tile0;
vec4 march(vec2 a, vec2 b){
  float len=distance(a,b), ds=len/u[0].w; vec2 dir=(b-a)/max(len,1e-4); vec3 rad=vec3(0); float T=1.0;
  for(int i=0;i<int(u[0].w);i++){
    vec2 s=a+dir*((float(i)+0.5)*ds);
    // The open sky above.
    if(s.y<0.0) return vec4(rad+T*ABOVE,0);
    if(s.x<0.0||s.x>=LIT.x||s.y>=LIT.y) return vec4(rad,0);
    vec4 m=textureLod(scene,(tile0+clamp(s,vec2(u[1].z),LIT-u[1].z))/(LIT*2.0),0.0); float k=exp(-m.a*ds);
    // Exact for an even stretch, so dense walls do not shine too brightly.
    rad+=T*m.rgb*(m.a>0.001?(1.0-k)/m.a:ds); T*=k; if(T<0.004) return vec4(rad,0);
  }
  return vec4(rad,T); }
// A finer probe must not borrow from one inside or behind a wall: it would see
// the lit face of that wall from the back. Higher up rays outrun the offset.
bool behind(vec2 p, vec2 q){ int n=int(ceil(distance(p,q)));
  for(int i=1;i<=n;i++) if(textureLod(near,mix(p,q,float(i)/float(n))/(LIT*2.0),0.0).a>1.2) return true;
  return false; }
void main(){
  int lv=int(u[0].x), side=2<<lv; float gap=u[1].y*float(1<<lv); ivec2 size=ivec2(LIT/gap);
  ivec2 fc=ivec2(gl_FragCoord.xy), tile=fc/size, probe=fc-tile*size;
  int d=tile.x+tile.y*side, count=side*side; vec2 p=(vec2(probe)+0.5)*gap;
  int group=d*4/count; tile0=vec2(group&1,group>>1)*LIT;
  float ang=(float(d)+0.5)/float(count)*TAU; vec2 dir=vec2(cos(ang),sin(ang)), a=p+dir*u[0].y;
  vec4 r=march(a,a+dir*u[0].z); o=vec4(r.rgb,1);
  if(lv>=int(u[1].x)||r.a<=0.0) return;
  int us=side*2; ivec2 ut=size/2; vec2 at=p/(gap*2.0)-0.5;
  vec2 b=floor(at), f=at-b; vec4 w; bool open=true;
  for(int j=0;j<4;j++){ ivec2 e=ivec2(j&1,j>>1); w[j]=(e.x==1?f.x:1.0-f.x)*(e.y==1?f.y:1.0-f.y);
    if(lv<2&&behind(p,(vec2(clamp(ivec2(b)+e,ivec2(0),ut-1))+0.5)*gap*2.0)){ w[j]=0.0; open=false; } }
  float all4=w.x+w.y+w.z+w.w; if(all4>0.0) w/=all4; else open=true;
  vec3 sum=vec3(0); vec2 c=clamp(at+0.5,vec2(0.5),vec2(ut)-0.5);
  if(open) for(int k=0;k<4;k++){ int dd=d*4+k; sum+=textureLod(upper,(vec2(dd%us,dd/us)*vec2(ut)+c)/vec2(ut*us),0.0).rgb; }
  else for(int j=0;j<4;j++) if(w[j]>0.0){ ivec2 up=clamp(ivec2(b)+ivec2(j&1,j>>1),ivec2(0),ut-1);
    for(int k=0;k<4;k++){ int dd=d*4+k; sum+=w[j]*texelFetch(upper,ivec2(dd%us,dd/us)*ut+up,0).rgb; } }
  o.rgb+=r.a*sum*0.25; }"#;
