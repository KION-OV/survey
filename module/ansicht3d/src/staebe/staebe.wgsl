// SPDX-License-Identifier: AGPL-3.0-only
// Dieselben lokalen Meter und dieselbe Kamerabasis wie in gpu::Uniform.
struct Sicht {
    rechts:vec4f, oben:vec4f, tiefe:vec4f, pixel:vec4f,
    unten:vec4f, grenze:vec4f, kennung:vec4u,
}
@group(0) @binding(0) var<uniform> cam:Sicht;
struct Stab {
    @location(0) a:vec3f, @location(1) radius:f32,
    @location(2) b:vec3f, @location(3) id:u32,
    @location(4) rgb:u32,
}
struct Fragment {
    @builtin(position) clip:vec4f,
    @location(0) ort:vec3f,
    @location(1) farbe:vec3f,
}
fn proj(p:vec3f)->vec3f {
    let v=vec4f(p,1.0);
    return vec3f(dot(cam.rechts,v),dot(cam.oben,v),dot(cam.tiefe,v));
}
fn farbe(rgb:u32,id:u32,l:f32)->vec3f {
    var c=select(unpack4x8unorm(rgb).xyz,vec3f(1.,65./255.,15./255.),id==cam.kennung.x)*l;
    if cam.kennung.y!=0u {c=unpack4x8unorm(id).xyz;}
    if cam.pixel.w>0.5 {
        return select(c/12.92,pow((c+0.055)/1.055,vec3f(2.4)),c>vec3f(0.04045));
    }
    return c;
}
// Vier Eckpunkte als Dreiecksstreifen, ohne Alpha-Fransen oder Tiefenversatz.
@vertex
fn achse(s:Stab,@builtin(vertex_index) i:u32)->Fragment {
    return band(s,i);
}
fn band(s:Stab,i:u32)->Fragment{
    let a=proj(s.a);
    let b=proj(s.b);
    let schritt=vec2f(cam.pixel.x,-cam.pixel.y);
    let pa=round(a.xy/schritt*32.)/32.;
    let pb=round(b.xy/schritt*32.)/32.;
    let d=pb-pa;
    let len=length(d);
    let dir=select(d/max(len,1e-6),vec2f(1.,0.),len<1e-6);
    let ende=(i&2u)!=0u;
    let breite=select(1.,2.*s.radius*cam.pixel.z,cam.kennung.z!=0u);
    let quer=select(-0.5,0.5,(i&1u)!=0u)*breite;
    let p=select(a,b,ende);
    let k=dir*(max(0.,breite-len)*select(-0.5,0.5,ende))+vec2f(-dir.y,dir.x)*quer;
    // Gleiches Subpixelraster wie bei der Zeigerprobe auf der CPU.
    let xy=round((select(pa,pb,ende)+k)*256.)/256.*schritt;
    return Fragment(vec4f(xy,p.z,1.),select(s.a,s.b,ende),farbe(s.rgb,s.id,1.));
}
// Feste Lichtrichtung im Modellraum. Eine Drehung der Kamera bewegt das Licht nicht.
fn licht(u:vec3f,v:vec3f,q:vec4f,i:u32)->f32{
    if cam.kennung.w==0u || i>=72u {return q.w;}
    let n=u*q.x+v*q.y;
    return 0.70+0.29*dot(n,normalize(vec3f(-0.4,-0.6,1.)));
}
// Alle Instanzen teilen dasselbe geschlossene Zwölfeck mit zwei Stirnflächen.
@vertex
fn rund(s:Stab,@location(5) v:vec4f,@builtin(vertex_index) i:u32)->Fragment {
    let t=normalize(s.b-s.a);
    let u=normalize(cross(select(vec3f(0.,0.,1.),vec3f(0.,1.,0.),abs(t.z)>0.99),t));
    let p=select(s.a,s.b,v.z>0.5)+s.radius*(u*v.x+cross(t,u)*v.y);
    return Fragment(vec4f(proj(p),1.),p,farbe(s.rgb,s.id,licht(u,cross(t,u),v,i)));
}
// Anfangs- und Endring werden mit dem nächsten Abschnitt geteilt.
// Die oberen acht Bits enthalten die beiden Flags für freie Enden.
@vertex
fn bogen(s:Stab,@location(5) v:vec4f,
         @location(6) ua:vec3f,@location(7) va:vec3f,
         @location(8) ub:vec3f,@location(9) vb:vec3f,
         @builtin(vertex_index) i:u32)->Fragment {
    let ende=v.z>0.5;
    let u=select(ua,ub,ende);
    let w=select(va,vb,ende);
    let deckel=select(1u,2u,ende);
    let innen=i>=72u && ((s.rgb>>24u)&deckel)==0u;
    let p=select(s.a,s.b,ende)+select(s.radius*(u*v.x+w*v.y),vec3f(0.),innen);
    return Fragment(vec4f(proj(p),1.),p,farbe(s.rgb,s.id,licht(u,w,v,i)));
}
@vertex
fn beton(@location(0) p:vec3f,@location(1) l:f32,
         @location(3) id:u32,@location(4) rgb:u32)->Fragment {
    return Fragment(vec4f(proj(p),1.),p,farbe(rgb,id,l));
}
fn tiefe(f:Fragment)->vec3f {
    if cam.kennung.w==0u || cam.kennung.y!=0u {return f.farbe;}
    return mix(f.farbe,vec3f(0.9,0.94,1.),0.22*clamp(2.*f.clip.z-0.5,0.,1.));
}
@fragment
fn glas(f:Fragment)->@location(0) vec4f {
    if any(f.ort<cam.unten.xyz)||any(f.ort>cam.grenze.xyz){discard;}
    return vec4f(tiefe(f),0.16);
}
@fragment
fn malen(f:Fragment)->@location(0) vec4f {
    return vec4f(tiefe(f),1.);
}
@fragment
fn schneiden(f:Fragment)->@location(0) vec4f {
    if any(f.ort<cam.unten.xyz)||any(f.ort>cam.grenze.xyz){discard;}
    return vec4f(tiefe(f),1.);
}
