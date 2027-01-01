// SPDX-License-Identifier: AGPL-3.0-only
// Mit staebe.wgsl gemeinsam übersetzt. Ohne Beton ist die Breite des
// Achsbandes genau ein Pixel. Im Mischbild gilt der tatsächliche Durchmesser.
struct Strecke { a:vec3f, id:u32, b:vec3f, rgb:u32 }
struct Box { mitte:vec4f, halb:vec4f }
@group(1) @binding(0) var<storage,read> seg:array<Strecke>;
@group(1) @binding(1) var<storage,read> liste:array<u32>;
@group(1) @binding(2) var<storage,read> boxen:array<Box>;
@group(1) @binding(3) var<storage,read> raster:array<f32>;
@group(1) @binding(4) var<storage,read_write> ausgabe:array<u32>;
@group(1) @binding(5) var<storage,read_write> befehl:array<u32>;
// Ohne Beton liegen die Koordinaten der Tiefenproben fortlaufend im
// Zusatzpuffer, mit Beton die Radien aller Achsen in Zeichenreihenfolge.
@group(1) @binding(6) var<storage,read> zusatz:array<f32>;
@vertex
fn probe(@builtin(instance_index) g:u32,@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    let n=6u*g;
    let a=vec3f(zusatz[n],zusatz[n+1u],zusatz[n+2u]);
    let b=vec3f(zusatz[n+3u],zusatz[n+4u],zusatz[n+5u]);
    return band(Stab(a,0.,b,0u,0u),i).clip;
}
@vertex
fn sichtbar(@builtin(instance_index) n:u32,@builtin(vertex_index) i:u32)->Fragment {
    let j=liste[n/N]*N+n%N;
    if j>=arrayLength(&seg) {return Fragment(vec4f(2.,2.,1.,1.),vec3f(0.),vec3f(0.));}
    let s=seg[j];
    var r=0.;
    if cam.kennung.z!=0u {r=zusatz[j];}
    return band(Stab(s.a,r,s.b,s.id,s.rgb),i);
}
fn relevant(g:u32)->bool {
    let hbox=boxen[g];
    let p=proj(hbox.mitte.xyz);
    let halb=hbox.halb.xyz;
    let h=vec3f(dot(abs(cam.rechts.xyz),halb),dot(abs(cam.oben.xyz),halb),dot(abs(cam.tiefe.xyz),halb));
    let size=vec2i(round(2./cam.pixel.xy));
    let m=(vec2f(1.,1.)+p.xy*vec2f(1.,-1.))/cam.pixel.xy;
    // 0,71 Pixel für die Ecken eines kurzen Bandes, dazu Rundungsreserve.
    let r=h.xy/cam.pixel.xy+0.75;
    let lo=max(vec2i(0),vec2i(floor(m-r)));
    let hi=min(size-1,vec2i(floor(m+r)));
    // Bei weit auseinander liegenden Achsen ist direktes Zeichnen billiger.
    // So bleibt auch bei ungünstig sortierten Daten die Schleife begrenzt.
    if any(hi<lo) {return false;}
    if (hi.x-lo.x+1)*(hi.y-lo.y+1)>512 {return true;}
    let z=p.z-h.z-0.000002;
    let stride=size.x;
    for(var y=lo.y;y<=hi.y;y++){
        for(var x=lo.x;x<=hi.x;x++){
            if raster[y*stride+x]>=z {
                return true;
            }
        }
    }
    return false;
}

// Die Reihenfolge bei gleicher Tiefe muss der direkten Zeichnung entsprechen.
// Erst pro 64 Gruppen zwei Bitmasken hinter der Ergebnisliste speichern.
var<workgroup> maske:array<atomic<u32>,2>;
@compute @workgroup_size(64)
fn pruefe(@builtin(global_invocation_id) id:vec3u, @builtin(local_invocation_index) k:u32){
    let n=arrayLength(&boxen);
    if id.x<n && relevant(id.x){
        atomicOr(&maske[k/32u],1u<<(k%32u));
    }
    workgroupBarrier();
    if k<2u {
        ausgabe[n+id.x/64u*2u+k]=atomicLoad(&maske[k]);
    }
}

// Jede Arbeitsgruppe verdichtet 64 Wörter. Für die Startposition zählen
// alle Bits früherer Blöcke sowie die Bits der früheren Wörter im Block.
var<workgroup> vor:array<u32,64>;
var<workgroup> hier:array<u32,64>;
@compute @workgroup_size(64)
fn ordnen(@builtin(global_invocation_id) id:vec3u,@builtin(local_invocation_index) k:u32){
    let n=arrayLength(&boxen);
    let anzahl=((n+63u)/64u)*2u;
    var summe=0u;
    for(var j=k;j<id.x;j+=64u){
        summe+=countOneBits(ausgabe[n+j]);
    }
    var bits=0u;
    if id.x<anzahl {bits=ausgabe[n+id.x];}
    vor[k]=summe;
    hier[k]=countOneBits(bits);
    workgroupBarrier();
    if id.x>=anzahl {return;}
    var pos=0u;
    for(var j=0u;j<64u;j++){
        pos+=vor[j]+select(0u,hier[j],j<k);
    }
    while bits!=0u {
        ausgabe[pos]=id.x*32u+firstTrailingBit(bits);
        pos++;
        bits&=bits-1u;
    }
    if id.x+1u==anzahl { befehl[1]=pos*N; }
}
