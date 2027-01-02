//! Eigenständiger Einstieg. Kein lokaler PLAN-Checkout und kein Server erforderlich.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod ansicht;
mod anzeige;
mod app;
mod atelier;
mod aufnahme;
mod auswertung;
mod design;
mod entwurf;
mod fach;
mod ki;
mod kplan;
mod laufzeit;
mod modellblick;
mod pilot;
mod plan;
mod planauftrag;
mod profil;
mod programmsymbol;
mod spatial;
mod sprache;

use eframe::egui;
use std::{path::PathBuf, sync::atomic::AtomicBool};
fn main() -> Result<(), String> {
    #[cfg(windows)]
    programmsymbol::elternkonsole();
    let ergebnis = starten();
    #[cfg(windows)]
    if let Err(fehler) = &ergebnis {
        programmsymbol::startfehler(fehler);
    }
    ergebnis
}

fn starten() -> Result<(), String> {
    sprache::start();
    let mut raum = false;
    let mut fachansicht = false;
    let mut args = std::env::args_os().skip(1);
    let mut pfad = None;
    let mut aufnahme = None;
    let mut beleg = None;
    let mut einrichten = false;
    let mut rechenwerkzeuge = false;
    let mut bereich = None;
    let mut sicht = atelier::zeichnung::Sicht::Grundriss;
    let mut teil = None;
    let mut azimut = None;
    let mut bauteil = None;
    let mut ebene = None;
    let mut lage = false;
    let mut dachvergleich = false;
    let mut relief = None;
    let mut schatten = false;
    let mut zeit = None;
    let mut zweite_stunde = false;
    let mut freistellen = false;
    let mut schutz = None;
    let mut wandannahmen = None;
    let mut gesamt = false;
    let mut fensterbefunde = false;
    let mut strahl = false;
    let mut nah = false;
    let mut nur_haus = false;
    let mut ohne_fern = false;
    let mut alle_objekte = false;
    let mut schattenbericht = None;
    let mut schattenmodell = None;
    let mut tagesgang = false;
    let mut perspektive = false;
    let mut osm = false;
    let mut zweite = None;
    let mut oeffnungsbericht = None;
    let mut paare = Vec::new();
    let mut radius = 1.;
    let mut panel = true;
    let (mut tabelle, mut detail, mut drei) = (false, false, false);
    let mut frei = [false; 2];
    let mut original = None;
    let mut kartendetail = false;
    let mut begehung = false;
    let mut unterlage = false;
    let mut pruefen = false;
    let mut beispiel = false;
    let mut atelierhaus = false;
    let mut grat = false;
    let mut bild = None;
    let mut size = [1440., 900.];
    while let Some(a) = args.next() {
        // Alte Startskripte bleiben lesbar.
        match a
            .to_str()
            .map(|op| if op == "--astra" { "--agent" } else { op })
        {
            Some(
                op @ ("--agent"
                | "--aufnahme"
                | "--entwurf"
                | "--plan-entwurf"
                | "--plan-raum"
                | "--plan-ansicht"
                | "--plan-umgebung"
                | "--plan-ansicht-umgebung"
                | "--ort"
                | "--bild"
                | "--perspektivbild"
                | "--glb"
                | "--bericht"),
            ) => {
                let src = PathBuf::from(args.next().ok_or("Eingabedatei fehlt.")?);
                let out = PathBuf::from(args.next().ok_or("Ausgabedatei fehlt.")?);
                let basis = args.next().map(PathBuf::from);
                if (op != "--agent" && basis.is_some()) || args.next().is_some() {
                    return Err("Unerwartete weitere Eingabe.".into());
                }
                if matches!(op, "--bild" | "--perspektivbild" | "--glb") {
                    return atelier::raum::ausgabe::dateilauf(op, &src, &out);
                }
                return atelier::agentenlauf::dateilauf(op, &src, &out, basis.as_deref());
            }
            Some("--sprache" | "--lang") => {
                let code = args.next().ok_or("de | it | en")?;
                sprache::Sprache::lesen(code.to_str().ok_or("de | it | en")?)?.aktivieren();
            }
            Some("--ki-einrichten") => einrichten = true,
            Some("--3d") => sicht = atelier::zeichnung::Sicht::Raum,
            Some("--fach-3d") => {
                sicht = atelier::zeichnung::Sicht::Raum;
                fachansicht = true;
            }
            Some("--pruefstrahl") => strahl = true,
            Some("--auswahl-detail") => nah = true,
            Some("--fensterbefunde") => {
                sicht = atelier::zeichnung::Sicht::Raum;
                fensterbefunde = true;
            }
            Some("--hoehen") => sicht = atelier::zeichnung::Sicht::Hoehen,
            Some("--schnitt") => sicht = atelier::zeichnung::Sicht::Schnitt,
            Some("--objekt") => {
                bauteil = Some(
                    args.next()
                        .and_then(|s| s.into_string().ok())
                        .filter(|s| !s.trim().is_empty())
                        .ok_or("Bauteilkennung angeben.")?,
                );
            }
            Some("--teil") => {
                teil = Some(
                    args.next()
                        .and_then(|v| v.into_string().ok())
                        .ok_or("Name des Gebäudeteils fehlt.")?,
                );
            }
            Some("--azimut") => {
                azimut = Some(
                    args.next()
                        .and_then(|v| v.to_str()?.parse::<f32>().ok())
                        .filter(|v| v.is_finite() && v.abs() <= 360.)
                        .ok_or("Blickrichtung von −360 bis 360 Grad angeben.")?,
                );
            }
            Some("--perspektive") => perspektive = true,
            Some("--lage") => lage = true,
            Some("--dachvergleich") => dachvergleich = true,
            Some("--schatten") => {
                schatten = true;
                sicht = atelier::zeichnung::Sicht::Raum;
            }
            Some("--zeit") => {
                zeit = Some(
                    args.next()
                        .ok_or("Datum und Uhrzeit fehlen.")?
                        .to_string_lossy()
                        .to_string(),
                )
            }
            Some("--zweite-stunde") => zweite_stunde = true,
            Some("--freistellen") => freistellen = true,
            Some("--umfeld-einpassen") => gesamt = true,
            Some("--aufnahmezustand" | "--sonnenschutz-offen") => {
                if schutz.is_some() {
                    return Err("Nur einen Zustand für den Sonnenschutz wählen.".into());
                }
                schutz = Some(a.to_str() == Some("--aufnahmezustand"));
            }
            Some("--ohne-wandannahmen" | "--mit-wandannahmen") => {
                if wandannahmen.is_some() {
                    return Err("Für die Wanddicken nur einen Vergleichsfall wählen.".into());
                }
                wandannahmen = Some(a.to_str() == Some("--mit-wandannahmen"));
            }
            Some("--eigenverschattung") => nur_haus = true,
            Some("--ohne-fernhorizont") => ohne_fern = true,
            Some("--weitere-oberflaechen") => alle_objekte = true,
            Some("--schattenbericht") => {
                schattenbericht = Some(PathBuf::from(
                    args.next().ok_or("Datei für den Schattenbericht fehlt.")?,
                ))
            }
            Some("--tagesgang") => tagesgang = true,
            Some("--schattenmodell") => {
                schattenmodell = Some(PathBuf::from(
                    args.next().ok_or("Ziel für das Schattenmodell fehlt.")?,
                ))
            }
            Some("--gelaende") => relief = Some(false),
            Some("--oberflaeche") => relief = Some(true),
            Some("--osm") => osm = true,
            Some("--gegen") => {
                zweite = Some(PathBuf::from(
                    args.next().ok_or("Datei zum Vergleich angeben.")?,
                ))
            }
            Some("--oeffnungsbericht") => {
                oeffnungsbericht = Some(PathBuf::from(
                    args.next()
                        .ok_or("Dateiname zum Öffnungsvergleich fehlt.")?,
                ));
            }
            Some("--paare") => {
                let liste = args.next().ok_or("Geschosspaare angeben.")?;
                for p in liste.to_str().ok_or("Geschosspaare prüfen.")?.split(',') {
                    let (l, r) = p
                        .split_once('/')
                        .ok_or("Geschosspaare wie 0/0,1/1 angeben.")?;
                    paare.push([
                        l.parse::<usize>()
                            .map_err(|_| "Linke Ebene ab 0 angeben.")?,
                        r.parse::<usize>()
                            .map_err(|_| "Rechte Ebene ab 0 angeben.")?,
                    ]);
                }
            }
            Some("--radius") => {
                radius = args
                    .next()
                    .and_then(|v| v.to_str()?.replace(',', ".").parse::<f64>().ok())
                    .ok_or("Suchradius in Metern angeben.")?;
            }
            Some("--ebene") => {
                ebene = Some(
                    args.next()
                        .and_then(|a| a.to_str()?.parse::<usize>().ok())
                        .ok_or("Ebene ab 0 angeben.")?,
                )
            }
            Some("--blatt") => panel = false,
            Some("--tabelle") => tabelle = true,
            Some("--detail") => detail = true,
            Some("--drei-ansichten") => drei = true,
            Some("--tabelle-frei") => {
                tabelle = true;
                frei[0] = true;
            }
            Some("--detail-frei") => {
                detail = true;
                frei[1] = true;
            }
            Some("--original" | "--kameradetail") => {
                if original.is_some() {
                    return Err("Entweder die Aufnahme oder den Kamerastandort wählen.".into());
                }
                kartendetail = a.to_str() == Some("--kameradetail");
                original = Some(
                    args.next()
                        .and_then(|a| a.to_str()?.parse::<usize>().ok())
                        .filter(|n| *n > 0)
                        .ok_or("Bildnummer ab 1 angeben.")?,
                )
            }
            Some("--unterlage") => unterlage = true,
            Some("--begehung") => begehung = true,
            Some("--check") => pruefen = true,
            Some("--werkzeuge-pruefen") => match app::App::rechenwerkzeuge_pruefen() {
                Ok(bericht) => {
                    println!("{bericht}");
                    return Ok(());
                }
                Err(bericht) => {
                    println!("{bericht}");
                    return Err(
                        "Rechenwerkzeuge unvollständig. Hinweise im Prüfbericht beachten.".into(),
                    );
                }
            },
            Some("--rechenwerkzeuge") => rechenwerkzeuge = true,
            Some("--messbuch") => bereich = Some(app::Seite::Pruefung),
            Some("--uebergabe") => bereich = Some(app::Seite::Uebergabe),
            Some("--messlauf") => bereich = Some(app::Seite::Arbeit),
            Some("--beispiel") => beispiel = true,
            Some("--atelierhaus") => atelierhaus = true,
            Some("--grat") => grat = true,
            Some("--plan-3d") => raum = true,
            Some("--cpu") => {}
            Some("--capture") => {
                bild = Some(PathBuf::from(
                    args.next().ok_or("Dateiname für Sichtprobe fehlt.")?,
                ))
            }
            Some("--size") => {
                let size_arg = args.next().ok_or("Fenstergröße fehlt.")?;
                let (w, h) = size_arg
                    .to_str()
                    .and_then(|s| s.split_once('x'))
                    .ok_or("Erwartet wird Breite x Höhe.")?;
                let w: u32 = w.parse().map_err(|_| "Breite ungültig.")?;
                let h: u32 = h.parse().map_err(|_| "Höhe ungültig.")?;
                if !(720..=4096).contains(&w) || !(620..=2400).contains(&h) {
                    return Err("Unterstützte Größe 720×620 bis 4096×2400.".into());
                }
                size = [w as f32, h as f32]
            }
            Some("--help" | "-h") => {
                println!("{} [--sprache de|it|en] [Projekt.kplan | Aufmaß.survey.json | --atelierhaus | --beispiel] [Ort.kaufnahme | survey.receipt.json] [--objekt Kennung [--auswahl-detail | --pruefstrahl]] [--3d | --fach-3d | --fensterbefunde | --perspektive | --schnitt | --hoehen [--teil Name] [--azimut Grad]] [--ebene 0] [--blatt] [--tabelle | --tabelle-frei] [--detail | --detail-frei] [--drei-ansichten] [--check] [--messbuch | --uebergabe | --messlauf] [--ki-einrichten | --rechenwerkzeuge | --werkzeuge-pruefen] [--grat] [--size 1440x900] [--plan-3d] [--cpu] [--capture Ausgabe.png]\n[--lage] [--dachvergleich] [--osm] [--gelaende | --oberflaeche] [--original N] [--unterlage] [--begehung [--3d]] [--gegen Zweites.survey.json [--kameradetail N]] [--oeffnungsbericht Vergleich.json --paare 0/0,1/1 --radius 1.0]\n[--schatten --zeit JJJJ-MM-TTTHH:MM] [--freistellen | --eigenverschattung | --umfeld-einpassen] [--aufnahmezustand | --sonnenschutz-offen] [--ohne-wandannahmen | --mit-wandannahmen] [--ohne-fernhorizont] [--weitere-oberflaechen] [--schattenbericht Datei.json [--tagesgang]] [--schattenmodell Umfeld.glb|Sonne.png]\n--agent Auftrag.json Vorschlag.json [Aufmaß.survey.json]\n--ort Auftrag.json Kartendaten.json\n--aufnahme Auftrag.json Registrierung.json\n--entwurf Vorschlag.json Aufmaß.survey.json\n--plan-entwurf Aufmaß.survey.json Zeichnung.json\n--plan-raum | --plan-ansicht | --plan-umgebung | --plan-ansicht-umgebung Aufmaß.survey.json Modell.json\n--bild Aufmaß.survey.json Bild.png\n--perspektivbild Aufmaß.survey.json Perspektive.png\n--glb Aufmaß.survey.json Modell.glb\n--bericht Aufmaß.survey.json Prüfung.json",profil::NAME);
                return Ok(());
            }
            _ if aufnahme.is_none()
                && PathBuf::from(&a)
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("kaufnahme")) =>
            {
                aufnahme = Some(PathBuf::from(a))
            }
            _ if PathBuf::from(&a)
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("survey.receipt.json")) =>
            {
                if beleg.is_some() {
                    return Err("Einen einzelnen PLAN-Beleg wählen.".into());
                }
                beleg = Some(PathBuf::from(a))
            }
            _ if pfad.is_none()
                && PathBuf::from(&a).extension().is_some_and(|s| {
                    s.eq_ignore_ascii_case("kplan") || s.eq_ignore_ascii_case("json")
                }) =>
            {
                pfad = Some(PathBuf::from(a))
            }
            _ => return Err("Unbekannter Parameter. --help zeigt die Optionen.".into()),
        }
    }
    if kartendetail && (zweite.is_none() || unterlage || oeffnungsbericht.is_some()) {
        return Err("Für das Kameradetail zwei Aufmaße mit --gegen angeben.".into());
    }
    let mut stand = None;
    let mut dateiname = None;
    if atelierhaus && (beispiel || pfad.is_some()) {
        return Err("Das Atelierhaus separat öffnen.".into());
    }
    if aufnahme.is_some() || beleg.is_some() {
        if aufnahme.is_some() && beleg.is_some()
            || pruefen
            || raum
            || beispiel
            || einrichten
            || rechenwerkzeuge
        {
            return Err(
                "Mobile Aufnahme oder Importbeleg zur manuellen Prüfung einzeln öffnen.".into(),
            );
        }
        let datei = aufnahme.as_ref().or(beleg.as_ref()).unwrap();
        if !datei.is_file() {
            return Err("Datei fehlt.".into());
        }
        bereich = Some(app::Seite::Arbeit);
    }
    let einstieg = !atelierhaus
        && !beispiel
        && pfad.is_none()
        && bereich.is_none()
        && !pruefen
        && panel
        && !drei
        && !tabelle
        && !detail
        && sicht == atelier::zeichnung::Sicht::Grundriss;
    let quelle = if atelierhaus {
        let (p, s) = entwurf::atelierhaus()?;
        stand = Some(s);
        p
    } else if let Some(datei) = pfad {
        if datei
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("json"))
        {
            let (quelle, s) = entwurf::eigen(&datei)?
                .ok_or("Entwurf zuerst mit zugehöriger PLAN-Quelle öffnen.")?;
            stand = Some(s);
            dateiname = Some(datei);
            quelle
        } else {
            plan::Plan::oeffnen(&datei, &AtomicBool::new(false))?
        }
    } else if beispiel || pruefen {
        plan::Plan::beispiel()
    } else {
        let m = atelier::Modell::neu();
        let p = m.plan();
        let mut s = entwurf::Stand::default();
        s.fach.sichten(std::iter::empty());
        s.modell = Some(m);
        stand = Some(s);
        p
    };
    if beleg.is_some() && (quelle.bezug.beispiel || quelle.path.is_none()) {
        return Err("Zum Importbeleg das gespeicherte PLAN-Modell öffnen.".into());
    }
    let mut studie = None;
    if (strahl || nah)
        && (bauteil.is_none()
            || (!schatten && !fensterbefunde)
            || strahl && (!schatten || nah || freistellen)
            || gesamt
            || schattenbericht.is_some()
            || schattenmodell.is_some()
            || pruefen)
    {
        return Err("Für den Detailblick eine Wand oder Öffnung mit --objekt wählen. Prüfstrahlen sind nur in der Sonnenansicht mit eingeblendeten Hindernissen möglich.".into());
    }
    if fensterbefunde
        && (sicht != atelier::zeichnung::Sicht::Raum
            || schatten
            || schattenmodell.is_some()
            || schattenbericht.is_some()
            || lage
            || osm
            || dachvergleich
            || relief.is_some()
            || original.is_some()
            || perspektive
            || zweite.is_some()
            || stand.as_ref().and_then(|s| s.modell.as_ref()).is_none())
    {
        return Err("Für Fensterbefunde ein einzelnes SURVEY-Aufmaß in 3D wählen.".into());
    }
    if schatten || schattenmodell.is_some() || schattenbericht.is_some() {
        if lage
            || relief.is_some()
            || osm
            || original.is_some()
            || perspektive
            || zweite.is_some()
            || dachvergleich
            || teil.is_some()
            || azimut.is_some()
            || pruefen
        {
            return Err("Für den Schattenwurf eine einzelne 3D-Ansicht öffnen.".into());
        }
        let m = stand
            .as_ref()
            .and_then(|s| s.modell.as_ref())
            .ok_or("Schattenstudie erfordert ein SURVEY-Aufmaß.")?;
        let mut st = m.sonne.clone().unwrap_or_default();
        if let Some(mit) = wandannahmen {
            st.ohne_wandannahmen = !mit;
        }
        if let Some(mit) = schutz {
            st.aufnahmezustand = mit;
        }
        if gesamt && (freistellen || nur_haus || !st.umgebung) {
            return Err("Für die Gesamtansicht muss die Umgebung sichtbar sein.".into());
        }
        if let Some(t) = zeit {
            st.zeit = t;
            st.zweite_stunde = zweite_stunde;
        }
        if zweite_stunde {
            st.zweite_stunde = true;
        }
        if nur_haus {
            st.umgebung = false;
        }
        if ohne_fern {
            st.horizont = false;
        }
        if alle_objekte {
            st.restflaechen = true;
        }
        st.pruefen()?;
        if tagesgang && schattenbericht.is_none() {
            return Err("Tagesgang als Schattenbericht speichern.".into());
        }
        if schattenmodell.is_some() || schattenbericht.is_some() {
            if bild.is_some() {
                return Err("Sichtprobe und Schattenausgabe getrennt aufrufen.".into());
            }
            if let Some(p) = schattenmodell {
                atelier::raum::ausgabe::sonnenmodell(m, &st, &p, freistellen, gesamt)?;
            }
            if let Some(p) = schattenbericht {
                atelier::raum::ausgabe::sonnenbericht(m, &st, &p, tagesgang)?;
            }
            return Ok(());
        }
        studie = Some(st);
    } else if zeit.is_some()
        || wandannahmen.is_some()
        || schutz.is_some()
        || gesamt
        || freistellen
        || nur_haus
        || zweite_stunde
        || ohne_fern
        || alle_objekte
        || tagesgang
    {
        return Err("Für Sonnenstand und Umgebung --schatten auswählen.".into());
    }
    if teil.is_some() || azimut.is_some() {
        if sicht != atelier::zeichnung::Sicht::Hoehen
            || lage
            || original.is_some()
            || relief.is_some()
            || perspektive
            || zweite.is_some()
            || dachvergleich
        {
            return Err("Teil und Azimut nur im einzelnen Aufriss mit --hoehen verwenden.".into());
        }
        if let Some(n) = &teil {
            if !stand
                .as_ref()
                .and_then(|s| s.modell.as_ref())
                .is_some_and(|m| {
                    !m.staffeln.is_empty()
                        && (n.is_empty() || m.staffeln.iter().any(|s| s.name == *n))
                })
            {
                return Err("Der bezeichnete Teil ist in diesem Aufmaß nicht vorhanden.".into());
            }
        }
    }
    let standard_3d = sicht == atelier::zeichnung::Sicht::Raum
        && !fachansicht
        && !schatten
        && !fensterbefunde
        && !perspektive
        && relief.is_none()
        && !lage
        && original.is_none()
        && zweite.is_none()
        && !begehung;
    if standard_3d && stand.is_none() {
        raum = true;
    }
    if raum {
        let b = &quelle.bezug;
        let g = quelle.raummodell.abgleichen(
            &b.projekt_id,
            &quelle.raumkennung,
            &b.revision,
            &b.digest,
        )?;
        if pruefen {
            println!("{}", g.pruefbericht()?);
            return Ok(());
        }
    }
    if pruefen {
        if let Some(m) = stand.as_ref().and_then(|s| s.modell.as_ref()) {
            let mut bericht = m.uebersicht();
            if standard_3d {
                bericht["viewer"] = atelier::raum::gemeinsam::pruefen(m)?;
            }
            println!("{bericht}");
            return Ok(());
        }
        let d = fach::Fach::default();
        if !d.gueltig() || !d.vorschlag().gueltig() {
            return Err("Fachbeispiel ungültig.".into());
        }
        println!(
            "{}",
            serde_json::json!({"module":profil::ID,"plan":quelle.bezug,"levels":quelle.ebenen.len(),"objects":quelle.teile.len(),
            "summary":(!quelle.bezug.beispiel).then(||serde_json::json!({"columns":auswertung::SPALTEN,"levels":auswertung::gruppieren(&quelle),"elevationsM":quelle.hoehen.geschosse.iter().map(|g|g.z).collect::<Vec<_>>(),"stairOpenings":quelle.hoehen.geschosse.iter().map(|g|g.holes.len()).collect::<Vec<_>>(),"levelIssue":quelle.hoehen.zuordnung})),"hint":fach::pruefe(&quelle),"preview":quelle.bezug.beispiel.then(||d.empfehlung())})
        );
        return Ok(());
    }
    let vergleich = if let Some(datei) = zweite {
        if stand.is_none() {
            return Err("Zum Vergleich zuerst ein eigenes Aufmaß öffnen.".into());
        }
        Some(
            entwurf::eigen(&datei)?
                .and_then(|(_, s)| s.modell)
                .ok_or("Zweites SURVEY-Modell wählen.")?,
        )
    } else {
        None
    };
    if let Some(p) = oeffnungsbericht {
        let links = stand
            .as_ref()
            .and_then(|s| s.modell.as_ref())
            .ok_or("Linken SURVEY-Entwurf angeben.")?;
        let rechts = vergleich
            .as_ref()
            .ok_or("Rechten SURVEY-Entwurf nach --gegen angeben.")?;
        return atelier::abgleich::speichern(links, rechts, &paare, radius, &p);
    }
    if !paare.is_empty() || radius != 1. {
        return Err("Für einen Dateivergleich --oeffnungsbericht angeben.".into());
    }
    if begehung
        && (stand
            .as_ref()
            .and_then(|s| s.modell.as_ref())
            .is_none_or(|m| m.begehungen.is_empty())
            || original.is_some()
            || vergleich.is_some()
            || bauteil.is_some()
            || lage
            || dachvergleich
            || osm)
    {
        return Err("Für --begehung ein Aufmaß mit gespeicherter Begehung einzeln öffnen.".into());
    }
    let auswahl = if let Some(token) = bauteil {
        if vergleich.is_some() || lage || dachvergleich || original.is_some() || osm {
            return Err(
                "Ein einzelnes Bauteil im Aufmaß mit Grundriss, Schnitt, Höhen oder 3D öffnen."
                    .into(),
            );
        }
        let m = stand
            .as_ref()
            .and_then(|s| s.modell.as_ref())
            .ok_or("Bauteilauswahl erfordert ein SURVEY-Aufmaß.")?;
        let (k, o) = m
            .waende
            .iter()
            .enumerate()
            .find_map(|(i, w)| {
                if w.id == token {
                    Some((i, None))
                } else {
                    w.oeffnungen
                        .iter()
                        .position(|o| o.id == token)
                        .map(|j| (i, Some(j)))
                }
            })
            .ok_or_else(|| format!("{token} · Keine passende Wand oder Öffnung."))?;
        let w = &m.waende[k];
        if strahl && o.is_none() {
            return Err("Für den Prüfstrahl eine Öffnung wählen.".into());
        }
        if teil.as_ref().is_some_and(|s| s != &w.staffel) || ebene.is_some_and(|i| i != w.ebene) {
            return Err("Das Bauteil liegt außerhalb der gewählten Ansicht.".into());
        }
        Some((k, o))
    } else {
        None
    };
    let capture = bild.is_some();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        .with_min_inner_size([720., 620.])
        .with_icon(programmsymbol::fenster()?);
    #[cfg(target_os = "linux")]
    {
        viewport = viewport.with_app_id("com.kionov.survey");
    }
    if capture {
        viewport = viewport
            .with_active(false)
            .with_position([-8192., 0.])
            .with_taskbar(false)
            .with_decorations(false)
    }
    let config = eframe::NativeOptions {
        viewport,
        persist_window: false,
        ..Default::default()
    };
    // Der Konstruktor läuft nur einmal. Die zweite Referenz hält die beiden
    // nativen Symbole bis zur Rückkehr aus der Fenstersitzung am Leben.
    #[cfg(windows)]
    let fenstersymbole =
        std::rc::Rc::new(std::cell::RefCell::new(programmsymbol::Symbole::default()));
    #[cfg(windows)]
    let symbole = std::rc::Rc::clone(&fenstersymbole);
    ansicht3d::nativ::starten(
        profil::NAME,
        config,
        std::env::args_os().any(|a| a == "--cpu"),
        Box::new(move |cc| {
            #[cfg(windows)]
            symbole.borrow_mut().anbringen(cc);
            if capture {
                cc.egui_ctx.set_pixels_per_point(1.)
            }
            let mut app = app::App::neu(&cc.egui_ctx, quelle, grat, bild);
            app.dateiname = dateiname;
            app.startansicht(stand, sicht, ebene, panel);
            app.startfenster(tabelle,detail,drei,frei);
            #[cfg(feature = "produktfilm")]
            if atelierhaus { app.produktfilm()?; }
            if fachansicht {app.fachansicht();}
            if fensterbefunde {
                app.fensterpruefung(true);
            }
            if teil.is_some() || azimut.is_some() {
                app.aufriss_zeigen(teil, azimut);
            }
            if perspektive {
                app.perspektive_zeigen();
            }
            if let Some(n) = original.filter(|_| vergleich.is_none()) {
                app.original(n, unterlage);
            }
            if lage || dachvergleich || osm {
                app.lage_zeigen(dachvergleich, osm);
            }
            if let Some(o) = relief {
                app.relief_zeigen(o);
            }
            if let Some(st) = studie {
                app.schatten_zeigen(Some(st), freistellen, panel);
                if gesamt {
                    app.umfeld_einpassen();
                }
            }
            if begehung{app.begehung_starten(sicht==atelier::zeichnung::Sicht::Raum);}
            if let Some(m) = vergleich {
                app.vergleichen(m);
                if let Some(n) = original {
                    if !app.bildpaar(n,kartendetail){return Err(format!("Für Aufnahme #{n} fehlt das aktuelle gemeinsame Bildpaar oder der angeforderte Standort.").into());}
                }
            }
            if let Some((i, j)) = auswahl {
                app.bauteil_zeigen(i, j, panel);
                if strahl || nah {
                    app.pruefblick_zeigen(strahl)
                }
            }
            if einstieg{app.bereich_zeigen(app::Seite::Start);}
            if let Some(z)=bereich{app.bereich_zeigen(z);}
            if let Some(datei)=aufnahme{ app.aufnahme_zeigen(datei); }
            if let Some(datei)=beleg{ app.beleg_zeigen(&cc.egui_ctx,&[datei]); }
            if rechenwerkzeuge {app.rechenwerkzeuge_einrichten();}
            else if einrichten {app.ki_einrichten();}
            if raum {
                app.plan_3d();
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| e.to_string())
}
