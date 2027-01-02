//! Erst die Einpassung liefert XYZ im Projektbezug. Die unveränderte
//! Punktansicht bleibt zum Setzen der Referenzen und Kontrollpunkte erhalten.
use super::{canvas, Item, Plan};
use crate::modellblick::{self, objekt, Fenster, Inhalt, Wahl};
use ansicht3d::{bau, Herkunft, Objekt, Punkt};
use eframe::egui::Ui;

#[derive(Default)]
pub(crate) struct Messbilder {
    pub(super) bestand: Fenster<usize>,
    pub(super) dach: Fenster<usize>,
    pub(super) vorschau: Messbild,
    pub(super) station: Messbild,
    pub(super) auswahl: Messbild,
}

#[derive(Default)]
pub(super) struct Messbild {
    bild: Fenster<usize>,
    fach: bool,
}

impl Messbild {
    pub(super) fn zeigen(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        punkte: &[[f64; 4]],
        teile: &[Item],
        auswahl: Option<usize>,
    ) -> Option<usize> {
        let name = if punkte.is_empty() {
            "survey/messbauteile"
        } else {
            "survey/einpassung"
        };
        let bezug = &p.bezug;
        let stand = modellblick::stand(
            &bezug.projekt_id,
            name,
            &bezug.revision,
            &(&bezug.digest, &p.raumkennung, teile, punkte),
        );
        self.bildschirm(ui, stand, punkte, teile, auswahl, false)
    }

    pub(super) fn lokal(
        &mut self,
        ui: &mut Ui,
        quelle: &str,
        key: &str,
        punkte: &[[f64; 4]],
        teile: &[Item],
        auswahl: Option<usize>,
    ) -> Option<usize> {
        let stand = modellblick::stand(quelle, "survey/scan", key, &(teile, punkte));
        self.bildschirm(ui, stand, punkte, teile, auswahl, true)
    }

    fn bildschirm(
        &mut self,
        ui: &mut Ui,
        stand: Result<ansicht3d::Stand, String>,
        punkte: &[[f64; 4]],
        teile: &[Item],
        auswahl: Option<usize>,
        lokal: bool,
    ) -> Option<usize> {
        if punkte.is_empty() && teile.is_empty() {
            return None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.fach, false, crate::sprache::t("3D-Modell"));
            ui.selectable_value(
                &mut self.fach,
                true,
                crate::sprache::t("Fachansicht · Messlinien"),
            );
            if !self.fach {
                ui.small(crate::sprache::t(
                    "Entwurf · Orange = Öffnung prüfen · rotes Kreuz = Sichtlücke",
                ));
                if let Some(i) = auswahl.and_then(|n| teile.get(n)) {
                    let (color, text) = super::raum::status(i);
                    ui.colored_label(color, crate::sprache::meldung(text));
                }
            }
        });
        if self.fach {
            canvas(ui, punkte, teile, auswahl.unwrap_or(usize::MAX));
            return None;
        }
        match stand.and_then(|s| {
            self.bild.zeigen(
                ui,
                s,
                || {
                    if lokal {
                        inhalt_mit_bezug(punkte, teile, true)
                    } else {
                        inhalt(punkte, teile)
                    }
                },
                auswahl,
                360.,
                |_| {},
            )
        }) {
            Ok(Wahl::Objekt(n)) => Some(n),
            Ok(_) => None,
            Err(e) => {
                ui.label(crate::sprache::meldung(e));
                None
            }
        }
    }
}

pub(super) fn inhalt(punkte: &[[f64; 4]], teile: &[Item]) -> Result<Inhalt<usize>, String> {
    inhalt_mit_bezug(punkte, teile, false)
}
fn inhalt_mit_bezug(
    punkte: &[[f64; 4]],
    teile: &[Item],
    lokal: bool,
) -> Result<Inhalt<usize>, String> {
    let mut bild = Inhalt::default();
    let cad = if lokal {
        Herkunft::ZOben
    } else {
        Herkunft::PlanYAbwaerts
    };
    if !punkte.is_empty() {
        let mut wolke = objekt(
            "messpunkte".into(),
            "Messpunkte",
            if lokal {
                crate::sprache::satz!("{} Scanpunkte ohne Einpassung", punkte.len())
            } else {
                crate::sprache::satz!("{} eingepasste Punkte", punkte.len())
            },
        );
        wolke.punkte.extend(
            punkte
                .iter()
                .map(|&[_, x, y, z]| (cad.punkt([x, y, z]), [36, 139, 145])),
        );
        bild.teile.push((wolke, None));
    }
    let mut offen = 0;
    for (n, i) in teile.iter().enumerate() {
        if i.old_base.is_some() {
            bild.hinweise.push(format!("{} gehört zu einer früheren Revision und bleibt bis zur neuen Einpassung ausgeblendet.",i.id));
            continue;
        }
        let vorschau = !punkte.is_empty();
        let id = if vorschau {
            format!("flaeche/{n}")
        } else {
            format!("bauteil/{}", i.id)
        };
        let name = if vorschau {
            crate::sprache::satz!(
                "{} · Messfläche {}",
                if i.source.kind.is_empty() {
                    crate::sprache::t(&i.kind)
                } else {
                    super::station::bezeichnung(&i.source)
                },
                n + 1
            )
        } else {
            format!("{} · {}", crate::sprache::t(&i.kind), i.id)
        };
        let [x, y, z, grad, w, h, t] = i.geom;
        let wand = i.kind == "Wand";
        if (!wand && i.kind != "Decke")
            || !i.geom.iter().all(|v| v.is_finite())
            || w <= 0.
            || h <= 0.
            || t < 0.
            || !wand && !i.holes.is_empty()
            || i.holes.len() > 1024
        {
            return Err(format!("{name} · Maße, Öffnungen oder Flächentyp prüfen."));
        }
        let tiefe = if !vorschau && !i.proof.depth_ref.trim().is_empty() {
            t
        } else {
            0.
        };
        if tiefe == 0. {
            offen += 1;
        }
        let status = if tiefe == 0. {
            " · Dicke offen"
        } else if !i.accepted {
            " · Entwurf"
        } else {
            ""
        };
        let mut o = objekt(
            id.clone(),
            if wand { "Wände" } else { "Decken" },
            format!("{name}{status} · {}", super::raum::status(i).1),
        );
        let (s, c) = grad.to_radians().sin_cos();
        // geom beginnt an der gemessenen Vorderseite bzw. Unterkante.
        // Der Projektbezug ist derselbe wie in der Übergabe an die Zeichnung.
        let ort = |u: f64, v: f64, d: f64| -> Punkt {
            let (q, r) = if wand { (d, v) } else { (v, d) };
            [x + c * u - s * q, y + s * u + c * q, z + r]
        };
        let mut schnitte = vec![0., w];
        for (k, a) in i.holes.iter().enumerate() {
            let [u, v, b, g] = a.rect;
            if !a.rect.iter().all(|z| z.is_finite())
                || u < 0.
                || v < 0.
                || b <= 0.
                || g <= 0.
                || u + b > w + 1e-8
                || v + g > h + 1e-8
                || i.holes[..k].iter().any(|alt| {
                    let [p, q, r, l] = alt.rect;
                    u < p + r && p < u + b && v < q + l && q < v + g
                })
            {
                return Err(format!(
                    "{name} · Öffnung {} liegt außerhalb oder überlappt. Maße korrigieren.",
                    k + 1
                ));
            }
            schnitte.extend([u, (u + b).min(w)]);
            let mut rahmen = objekt(
                format!("{id}/oeffnung/{k}"),
                "Öffnungen",
                format!(
                    "{name} · {} · {}",
                    if a.kind.is_empty() {
                        "Öffnung"
                    } else {
                        &a.kind
                    },
                    if a.confirmed {
                        "bestätigt"
                    } else {
                        "zu prüfen"
                    }
                ),
            );
            let farbe = if a.confirmed {
                [10, 123, 136]
            } else {
                [212, 120, 23]
            };
            for d in [0., tiefe].into_iter().take(if tiefe > 0. { 2 } else { 1 }) {
                let pts = [
                    ort(u, v, d),
                    ort(u + b, v, d),
                    ort(u + b, v + g, d),
                    ort(u, v + g, d),
                ]
                .map(|p| cad.punkt(p));
                for j in 0..4 {
                    rahmen.linien.push(([pts[j], pts[(j + 1) % 4]], farbe, 2.));
                }
            }
            bild.teile.push((rahmen, Some(n)));
        }
        // Open sight lines are annotations in the measured plane, never voids.
        for (k, gap) in i.proof.unresolved.iter().enumerate() {
            let Ok([u, v, b, g]) = serde_json::from_value::<[f64; 4]>(gap["rect"].clone()) else {
                continue;
            };
            if !wand || b <= 0. || g <= 0. || u + b <= 0. || v + g <= 0. || u >= w || v >= h {
                continue;
            }
            let mut mark = objekt(
                format!("{id}/sichtluecke/{k}"),
                "Sichtlücken",
                format!(
                    "{name} · {}",
                    gap["retake"]["action"]
                        .as_str()
                        .unwrap_or("Rand vor Ort prüfen")
                ),
            );
            let corners = [[u, v], [u + b, v], [u + b, v + g], [u, v + g]]
                .map(|[a, b]| cad.punkt(ort(a.clamp(0., w), b.clamp(0., h), 0.)));
            for [j, l] in [[0, 1], [1, 2], [2, 3], [3, 0], [0, 2], [1, 3]] {
                mark.linien
                    .push(([corners[j], corners[l]], [196, 53, 32], 2.));
            }
            bild.teile.push((mark, Some(n)));
        }
        schnitte.sort_by(f64::total_cmp);
        schnitte.dedup();
        let farbe = if !i.pending.is_empty() || i.correcting {
            [234, 164, 147]
        } else if i.accepted {
            [161, 210, 201]
        } else if wand {
            [235, 225, 199]
        } else {
            [174, 190, 202]
        };
        for paar in schnitte.windows(2) {
            let (l, r) = (paar[0], paar[1]);
            let mut luecken = i
                .holes
                .iter()
                .filter_map(|a| {
                    let [u, v, b, g] = a.rect;
                    (l < u + b && r > u).then_some((v, (v + g).min(h)))
                })
                .collect::<Vec<_>>();
            luecken.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut unten = 0.;
            for (oben, weiter) in luecken.into_iter().chain([(h, h)]) {
                if oben > unten {
                    let seite = |d| {
                        [
                            ort(l, unten, d),
                            ort(r, unten, d),
                            ort(r, oben, d),
                            ort(l, oben, d),
                        ]
                    };
                    if tiefe > 0. {
                        bau::koerper(&mut o, seite(0.), seite(tiefe), farbe);
                    } else {
                        bau::flaeche(&mut o, seite(0.), farbe);
                    }
                }
                unten = weiter;
            }
        }
        if o.dreiecke.is_empty() {
            return Err(format!(
                "{name} · Kein Flächenrest. Öffnungen und Umriss prüfen."
            ));
        }
        if !lokal {
            spiegeln(&mut o);
        }
        bild.teile.push((o, Some(n)));
    }
    if bild.teile.is_empty() {
        return Err("Keine Messflächen im aktuellen Stand. Frühere Zuordnungen prüfen.".into());
    }
    if offen > 0 {
        bild.hinweise.push(format!(
            "{offen} Flächen ohne belegte Dicke. Nur die gemessene Seite ist sichtbar."
        ));
    }
    bild.hinweise.push("Orange markiert ungeprüfte Öffnungen. Die Auswahl im Bild ändert keine Nachweise oder Freigaben.".into());
    Ok(bild)
}
pub(super) fn spiegeln(o: &mut Objekt) {
    for (p, _) in &mut o.dreiecke {
        *p = Herkunft::PlanYAbwaerts.dreieck(*p);
    }
}

#[test]
fn gemessene_flaeche_und_oeffnung_ohne_fiktive_dicke() {
    let mut i = Item {
        kind: "Wand".into(),
        id: "Messwand".into(),
        geom: [10., 5., 1., 0., 4., 3., 0.24],
        holes: vec![super::Hole {
            rect: [1., 0.8, 1.2, 1.4],
            ..Default::default()
        }],
        ..Default::default()
    };
    let lokal = inhalt_mit_bezug(&[[2., 10., 5., 1.]], std::slice::from_ref(&i), true).unwrap();
    assert_eq!(lokal.teile[0].0.punkte[0].0, [10., 5., 1.]);
    let wand = &lokal.teile.last().unwrap().0;
    assert!(
        !wand.dreiecke.is_empty()
            && wand
                .dreiecke
                .iter()
                .flat_map(|(p, _)| p)
                .all(|v| v[1] == 5.)
    );
    let bild = inhalt(&[], std::slice::from_ref(&i)).unwrap();
    let o = &bild.teile.last().unwrap().0;
    assert!(o.dreiecke.iter().flat_map(|(p, _)| p).all(|v| v[1] == -5.));
    let a: f64 = o
        .dreiecke
        .iter()
        .map(|([x, y, z], _)| {
            ((y[0] - x[0]) * (z[2] - x[2]) - (y[2] - x[2]) * (z[0] - x[0])).abs() / 2.
        })
        .sum();
    assert!((a - (4. * 3. - 1.2 * 1.4)).abs() < 1e-8);
    i.proof.depth_ref = "T1".into();
    let bild = inhalt(&[], std::slice::from_ref(&i)).unwrap();
    assert!(bild
        .teile
        .last()
        .unwrap()
        .0
        .dreiecke
        .iter()
        .flat_map(|(p, _)| p)
        .any(|v| (v[1] + 5.24).abs() < 1e-9));
    i.holes.push(i.holes[0].clone());
    assert!(inhalt(&[], &[i]).is_err());
}
