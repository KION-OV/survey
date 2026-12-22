// Einheitliche Mausprobe für die Fachprogramme. Aus dem gerenderten Bild
// wird ein sichtbares Bauteil ausgewählt. Keine festen Pixelkoordinaten.
fn sichtbares_bauteil(a: &ansicht3d::Ansicht, vorher: Option<&str>) -> (Pos2, String) {
    let m = a.sichtbar();
    let (b, r) = a.viewer.bildstand(m).expect("3D-Bild fehlt");
    let szene = m.szene();
    let index = ansicht3d::treffer::Index::neu(&szene);
    for j in 2..18 {
        for i in 2..18 {
            let ort = r.lerp_inside(vec2(i as f32 / 20., j as f32 / 20.));
            let punkt = (ort - r.min) * b.ss as f32;
            let (id, _, xyz) = index.punkt(&szene, b, punkt, a.viewer.schnitt, true);
            if let Some(k) = m.kennung(id) {
                if Some(k.id.as_str()) != vorher && xyz.is_some() && b.hit(ort - r.min) == id {
                    return (ort, k.id.clone());
                }
            }
        }
    }
    panic!("Kein zweites sichtbares Bauteil");
}
