// KIONOV.plan e37726a · Plan-Rust/src/raum/gpu/plan.wgsl
// SPDX-License-Identifier: AGPL-3.0-only
// Gemeinsame Orthoprojektion für Bauteile, Platten, Glas und Beschriftung.
// Das Speicherlayout folgt Uniform in gpu.rs. Die vier Schlüssel bezeichnen
// Auswahlgruppe, direkte Farbwahl, Fachfarben und transparente Referenzgruppe.
// Die Gruppen dienen der Darstellung. Fachkennungen löst der Host im Modell auf.
struct View {
    right: vec4f,
    up: vec4f,
    depth: vec4f,
    pixels: vec4f,
    lo:vec4f,
    hi:vec4f,
    keys:vec4u,
}
@group(0) @binding(0) var<uniform> cam: View;

// v ist bereits relativ zum lokalen Modellursprung. Bei der Orthoprojektion
// bleibt w = 1. Die Tiefe wird in gpu.rs für den Bereich 0 bis 1 umgerechnet.
fn project(v: vec3f) -> vec4f {
    let p = vec4f(v, 1.0);
    return vec4f(dot(cam.right, p), dot(cam.up, p), dot(cam.depth, p), 1.0);
}

fn rgba(rgb: vec3f, alpha: f32) -> vec4f {
    var c = clamp(rgb, vec3f(0.0), vec3f(1.0));
    // Ein sRGB-Ziel kodiert beim Schreiben selbst. Die aus der Anwendung
    // stammenden sRGB-Werte deshalb vorher in lineare Farben umrechnen.
    if cam.pixels.w > 0.5 {
        c = select(c / 12.92, pow((c + 0.055) / 1.055, vec3f(2.4)), c > vec3f(0.04045));
    }
    return vec4f(c, alpha);
}


// Messung und sichtbare Ansicht verwenden dieselbe räumliche Begrenzung.
fn out_of_box(p:vec3f) -> bool {
    return cam.lo.w>0.5 && (any(p<cam.lo.xyz-vec3f(0.000001)) || any(p>cam.hi.xyz+vec3f(0.000001)));
}
// STRUCT · Bauteilfarbe und Messwertfarbe bleiben getrennt.
// Jedes Instanzattribut beschreibt genau ein Dreieck oder eine Strecke.
struct Item {
    @location(0) a:vec3f,
    @location(1) b:vec3f,
    @location(2) c:vec3f,
    @location(3) rgb:u32,
    @location(4) group_id:u32,
    @location(5) width_or_light:f32,
}
struct Draw {
    @builtin(position) clip:vec4f,
    @location(0) p:vec3f,
    @location(1) color:vec4f,
    @location(2) edge:vec2f,
    @location(3) shape:vec2f,
    @location(4) @interpolate(flat) member:u32,
}
fn chosen(v:Item)->bool {
    return v.group_id != 0u && v.group_id == cam.keys.x;
}
fn tint(v:Item, light:f32, hot:vec3f)->vec4f {
    let c = unpack4x8unorm(v.rgb).xyz;
    let lit = select(c, hot, chosen(v) && cam.keys.z==0u);
    return rgba(select(lit * light,c,cam.keys.y == 1u),1.0);
}
@vertex
fn face(v:Item, @builtin(vertex_index) i:u32) -> Draw {
    // Gleiche in f64 ermittelte Normale wie in der Softwareausgabe.
    let light = v.width_or_light;
    let p = select(select(v.a,v.b,i==1u),v.c,i==2u);
    return Draw(project(p),p,tint(v,light,vec3f(0.0,0.62745,0.69412)),vec2f(0.0),vec2f(0.0),v.group_id);
}
@vertex
fn line(v:Item, @builtin(vertex_index) i:u32) -> Draw {
    let a = project(v.a);
    let b = project(v.b);
    let d = (b.xy - a.xy)/cam.pixels.xy;
    let len = length(d);
    let dir = select(vec2f(1.0,0.0),d/max(len,1e-6),len>1e-6);
    let ortho = vec2f(-dir.y,dir.x);
    let end = select(0.0,1.0,i==1u||i==2u||i==4u);
    let side = select(-1.0,1.0,i==2u||i==4u||i==5u);
    let radius = max(0.42,v.width_or_light*0.5) + select(0.0,0.5,chosen(v));
    let extra = (end*2.0-1.0)*(radius+0.65);
    let across = side*(radius+0.65);
    let xy = mix(a.xy,b.xy,end) + (ortho*across+dir*extra)*cam.pixels.xy;
    // Der geglättete Rand reicht über die Endpunkte hinaus. Die Tiefe
    // über denselben Weg fortsetzen, sonst verschwinden geneigte Kanten.
    let t = end + select(0.0,extra/max(len,1e-6),len>1.0);
    let offset = clamp(length(cam.depth.xyz) * 0.95 / max(cam.pixels.z,0.00001),0.000008,0.0015);
    let clip = vec4f(xy,clamp(mix(a.z,b.z,t)-offset,0.0,1.0),1.0);
    return Draw(clip,mix(v.a,v.b,t),tint(v,1.0,vec3f(0.0,0.455,0.518)),
                vec2f(end*len+extra,across),vec2f(len,radius),v.group_id);
}
fn coverage(v:Draw) -> f32 {
    var alpha = 1.0;
    // Der nächste Punkt auf der endlichen Strecke liegt zwischen den beiden
    // Enden. Sein Abstand ergibt runde Kappen und einen ein Pixel breiten Übergang.
    if v.shape.y>0.0 {
        let over = v.edge.x-clamp(v.edge.x,0.0,v.shape.x);
        let d = length(vec2f(over,v.edge.y));
        alpha = clamp(v.shape.y+0.5-d,0.0,1.0);
        if alpha < 0.01 { discard; }
    }
    return alpha;
}
@fragment
fn paint(v:Draw) -> @location(0) vec4f {
    if out_of_box(v.p) || (cam.keys.w!=0u && cam.keys.w==v.member) {discard;}
    return vec4f(v.color.xyz,coverage(v));
}
// Referenzpass aus PLAN. Die transparente Gruppe schreibt keine Tiefe.
@fragment
fn reference(v:Draw)->@location(0) vec4f {
    if cam.keys.w!=v.member || out_of_box(v.p) {discard;}
    let farbe=mix(v.color.xyz,rgba(vec3f(0.04,0.42,0.54),1.0).xyz,0.44);
    return vec4f(farbe,coverage(v)*select(0.29,0.47,v.shape.y>0.0));
}
