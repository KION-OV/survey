//! Ephemeral conversation. Model suggestions are resolved locally against the current draft.
pub(super) mod ort;
use super::*;
use crate::atelier::{messbuch::Ziel, Modell};
use crate::{
    atelier::agentenlauf::{client, Denkstufe},
    fach::Fach,
    ki::Verbindung,
};
pub(crate) enum Action {
    Apply(Box<Survey>),
    Import,
    Book(Ziel, bool),
    Storey(String),
    Undo,
}
struct Preview {
    ticket: Option<auftrag::Auftrag>,
    action: Action,
    label: String,
    launch: Option<&'static str>,
}
struct Pending {
    output: Task,
    stop: Stop,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
#[derive(Default)]
pub(crate) struct Dialog {
    input: String,
    turns: Vec<Value>,
    pending: Option<Pending>,
    preview: Option<Preview>,
    fingerprint: String,
    scope: Vec<usize>,
    message: String,
    prior: Option<Value>,
    reference: Option<ort::Referenz>,
}
fn target(
    s: &Survey,
    ix: usize,
    kind: &str,
    num: usize,
) -> Resultat<(Option<usize>, Option<usize>)> {
    let i = &s.items[ix];
    if !matches!(kind, "window" | "door" | "opening" | "gap") {
        return Ok((None, None));
    }
    let mut choices = Vec::new();
    if kind != "gap" {
        for (k, h) in i.holes.iter().enumerate() {
            if kind == "opening"
                || kind == "window" && h.kind == "Fenster"
                || kind == "door" && h.kind == "Tür"
            {
                choices.push((h.rect[0], Some(k), None));
            }
        }
    }
    if kind == "gap" {
        for (k, g) in i.proof.unresolved.iter().enumerate() {
            if let Some(x) = g["rect"][0].as_f64() {
                choices.push((x, None, Some(k)))
            }
        }
    }
    choices.sort_by(|a, b| a.0.total_cmp(&b.0));
    if choices.is_empty() {
        return Err(format!("Dafür fehlt eine eindeutige Stelle. Es gibt {} Öffnungen und {} ungeklärte Sichtlücken. Welche Lücke von links oder welchen Wandabschnitt meinst du?",i.holes.len(),i.proof.unresolved.len()));
    }
    if num == 0 && choices.len() != 1 || num > choices.len() {
        return Err(format!(
            "Ich finde {} passende Stellen. Welche meinst du, vom Wandanfang aus gezählt?",
            choices.len()
        ));
    }
    let (_, h, g) = choices[num.saturating_sub(1)];
    Ok((h, g))
}
fn apply(next: Survey, label: String) -> Preview {
    Preview {
        ticket: None,
        action: Action::Apply(Box::new(next)),
        label,
        launch: None,
    }
}
fn prepare(
    f: &Fach,
    p: &Plan,
    scope: &[usize],
    proposal: &Value,
    last: Option<&str>,
    plan_choice: Option<&str>,
) -> Resultat<Preview> {
    use crate::sprache::{meldung, satz, t};
    let tool = proposal["tool"].as_str().ok_or("Absicht unklar")?;
    let a = &proposal["args"];
    if tool == "ask" {
        return Err(a["question"]
            .as_str()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or("Was möchtest du am Aufmaß prüfen oder ändern?")
            .into());
    }
    if tool == "undo" {
        let title = last.ok_or("Es gibt noch keinen rücknehmbaren Schritt.")?;
        return Ok(Preview {
            ticket: None,
            action: Action::Undo,
            label: satz!("Letzten Entwurfsschritt „{title}“ zurücknehmen?"),
            launch: None,
        });
    }
    let mut s = f.survey.clone();
    s.detail = false;
    if tool == "reconstruct" && f.pilot.paths.is_empty() {
        return Ok(Preview{ticket:None,action:Action::Import,label:"Fotos, Videos oder Scans lokal auswählen. Vor der Verarbeitung Herkunft und Einwilligung prüfen.".into(),launch:None});
    }
    if !f.lokal {
        return Err(
            "Du siehst die Beispielansicht. Welche eigenen Aufnahmen möchtest du einlesen?".into(),
        );
    }
    if tool == "coverage" {
        let mut hints = if s.mobil.empty() {
            vec![s.advice()]
        } else {
            s.mobil.advice()
        };
        if let Some(bild) = bildhinweis::liste(&s.capture.files).next() {
            hints.insert(0, bild.text(crate::sprache::aktiv()));
        }
        let ix = scope
            .iter()
            .copied()
            .find(|&n| n == s.selected)
            .or_else(|| scope.first().copied());
        if let Some(ix) = ix {
            hints.splice(0..0, s.eckenhinweise(ix));
        }
        for &idx in scope {
            let i = &s.items[idx];
            for g in &i.proof.unresolved {
                if let Some(hint) = g["retake"]["action"].as_str() {
                    let mut text = meldung(hint);
                    if let Some(blick) = auftrag::Blick::aus(g) {
                        text.push_str(&format!(" {} {}", blick.grund(), blick.schritt()));
                    }
                    hints.insert(0, format!("{} · {text}", i.id));
                }
            }
            for (n, h) in i.holes.iter().enumerate() {
                if h.kind == "Fenster"
                    && (!h.confirmed
                        || h.control.measured[1].is_none()
                        || h.sill_check(i.proof.tolerance).is_err())
                {
                    let text = match i
                        .mobile_sill(n, &s.mobil, s.runs.get(&i.run), p)
                        .and_then(|task| task.pair(&s.mobil))
                    {
                        Ok(Some(pair)) => satz!(
                            "Messpaar {} und {} im Aufmaß prüfen.",
                            pair.value.source,
                            pair.control.source
                        ),
                        _ => {
                            let mass = t(
                                "Brüstung ab Fertigfußboden messen und unabhängig kontrollieren.",
                            );
                            if let Some(blick) = i.sicht(n, s.runs.get(&i.run)) {
                                format!("{} {} {mass}", blick.grund(), blick.schritt())
                            } else {
                                mass.into()
                            }
                        }
                    };
                    hints.insert(0, format!("{} · {} · {text}", i.level, h.id));
                }
            }
        }
        hints.splice(
            0..0,
            pruefstellen::liste(&s.fit, s.limit)
                .into_iter()
                .take(3)
                .map(|h| h.text()),
        );
        let text = if hints.is_empty() {
            "Überdeckung der Bilder sowie Passpunkte und unabhängige Kontrollpunkte im Messlauf prüfen.".into()
        } else {
            hints.into_iter().take(6).collect::<Vec<_>>().join("\n")
        };
        return Ok(apply(s, text));
    }
    if tool == "incline" {
        let nr = a["ordinal"].as_u64().unwrap_or_default() as usize;
        let label = s.vorschlag_dach(nr)?;
        return Ok(apply(s, label));
    }
    if tool == "component" {
        let label = s.part_advice(
            p,
            a["target"].as_str().unwrap_or_default(),
            a["ordinal"].as_u64().unwrap_or_default() as usize,
        )?;
        return Ok(apply(s, label));
    }
    if matches!(tool, "reconstruct" | "register") {
        if !s.consent || s.origin.trim().is_empty() {
            return Err("Bitte zuerst Herkunft und Einwilligung im räumlichen Aufmaß bestätigen. Soll ich danach die Auswahl rekonstruieren?".into());
        }
        let fit = tool == "register";
        if fit && (s.capture.groups.is_empty() || s.refs.is_empty()) {
            return Err("Welche Passpunkte und unabhängigen Kontrollpunkte gehören zu den Aufnahmegruppen? Bitte im Aufmaß zuordnen.".into());
        }
        let mut preview = apply(
            s,
            if fit {
                "Ausgewählte Gruppen einpassen, unabhängige Kontrollpunkte und Flächen prüfen."
                    .into()
            } else {
                "Aktive Aufnahmen lokal auswerten. Bisherige Punktzuordnungen und Einpassung werden ersetzt.".into()
            },
        );
        preview.launch = Some(if fit { "fit" } else { "capture" });
        return Ok(preview);
    }
    if tool == "model" {
        if !s.ready() {
            return Err(satz!(
                "{} Soll ich zuerst die Einpassung prüfen?",
                meldung(s.advice())
            ));
        }
        let info = meldung(s.advice());
        s.apply();
        return Ok(apply(s, satz!("{info} Als lokalen Entwurf übernehmen.")));
    }
    let kind = a["target"].as_str().ok_or("Welches Bauteil meinst du?")?;
    let num = a["ordinal"].as_u64().unwrap_or_default() as usize;
    if tool == "request" && matches!(kind, "window" | "selection") && num == 0 {
        if let Some(token) =
            plan_choice.filter(|t| p.teile.iter().any(|o| o.token == *t && o.art == "Fenster"))
        {
            if scope.iter().any(|&ix| {
                s.items[ix]
                    .holes
                    .iter()
                    .any(|o| o.kind == "Fenster" && o.target != token)
            }) && !scope
                .iter()
                .any(|&ix| s.items[ix].holes.iter().any(|o| o.target == token))
            {
                return Err("PLAN-Auswahl und Aufmaß nennen verschiedene Fenster. Welches Fenster meinst du?".into());
            }
            current(p)?;
            let (ticket, wand) = auftrag::Auftrag::planfenster(&s.mobil, p, token)?;
            let ticket = s.planblick(ticket, p, token);
            let label=satz!("{} · PLAN {} · {} · Wand {} · Brüstung und unabhängige Kontrolle am selben Fenster. Nur der Auftrag wird lokal gespeichert.",s.mobil.location(),p.bezug.revision,token,wand.token);
            let mut preview = apply(s, label);
            preview.ticket = Some(ticket);
            return Ok(preview);
        }
    }
    let walls = scope
        .iter()
        .copied()
        .filter(|ix| s.items[*ix].kind == "Wand")
        .collect::<Vec<_>>();
    let ix = if kind == "wall" && num > 0 {
        *walls
            .get(num - 1)
            .ok_or("Diese Wand ist nicht im gewählten Bereich. Welche Wand soll ich verwenden?")?
    } else if scope.len() == 1 {
        scope[0]
    } else if scope.contains(&s.selected) {
        s.selected
    } else if walls.len() == 1 {
        walls[0]
    } else {
        return Err(if s.items.is_empty() {
            "Es gibt noch keine eingepassten Bauteile. Möchtest du Aufnahmen auswerten?".into()
        } else {
            "Welche Wand ist gemeint? Wähle sie im Aufmaß oder nenne ihre Reihenfolge.".into()
        });
    };
    if kind == "selection" && num > 0 {
        return Err("Meinst du die Wand, ein Fenster oder eine Sichtlücke an der Wand?".into());
    }
    if kind == "wall" && s.items[ix].kind != "Wand" {
        return Err("Welche Wand im Aufmaß meinst du?".into());
    }
    if matches!(tool, "sill" | "associate" | "request") && kind != "window" {
        return Err("Welches Fenster an der ausgewählten Wand meinst du?".into());
    }
    let (hole, gap) = target(&s, ix, kind, num)?;
    if matches!(tool, "sill" | "associate" | "request") {
        let n = hole.ok_or("Bitte ein Fenster auswählen.")?;
        let (next, label) = if tool != "associate" {
            let item = &s.items[ix];
            let run = s.runs.get(&item.run);
            if let Some(r) = run {
                r.verify()?;
            }
            let mut probe = item.clone();
            if tool == "request" || !s.mobil.empty() {
                let ticket = item.mobile_sill(n, &s.mobil, run, p)?;
                let pair = ticket.pair(&s.mobil)?;
                if tool == "request"
                    || pair.is_none()
                        && item.holes[n]
                            .sill
                            .as_ref()
                            .is_none_or(|m| m == &feld::Pair::default())
                {
                    let label=satz!("{} · {} · {} · Unterkante ab Fertigfußboden und unabhängige Kontrolle am selben Fenster. Nur der Auftrag wird lokal gespeichert.",s.mobil.location(),item.id,item.holes[n].id);
                    s.selected = ix;
                    let mut v = apply(s, label);
                    v.ticket = Some(ticket);
                    return Ok(v);
                }
                if let Some(pair) = pair {
                    if probe.holes[n].sill.as_ref().is_some_and(|prev| {
                        prev != &pair && (prev.value.mm.is_some() || prev.control.mm.is_some())
                    }) {
                        return Err("Es liegen unterschiedliche Messungen vor. Bitte die Belege am Fenster vergleichen und die passende Messreihe wählen.".into());
                    }
                    probe.holes[n].sill = Some(pair);
                }
            }
            probe.sill_preview(n, &s.mobil, run, p)?
        } else {
            let token = plan_choice.ok_or(
                "Welches vorhandene PLAN-Fenster soll ich zuordnen? Bitte im Modell auswählen.",
            )?;
            current(p)?;
            s.items[ix].plan_window(n, p, token)?
        };
        s.selected = ix;
        s.items[ix] = next;
        return Ok(apply(s, label));
    }
    s.selected = ix;
    let i = &mut s.items[ix];
    let mut label = format!("{} · {} · {}", i.level, t(&i.kind), i.id);
    if let Some(k) = hole {
        label.push_str(&satz!(
            " · {} bei {:.3} m",
            t(&i.holes[k].kind),
            i.holes[k].rect[0]
        ));
    }
    match tool {
        "select" | "inspect" => {
            label.push_str(&satz!(
                " · {} ungeklärte Sichtstellen. {}",
                i.proof.unresolved.len(),
                meldung(
                    i.valid(p, false)
                        .and_then(|_| review::check_height(i, p))
                        .err()
                        .unwrap_or_else(|| "Maßprüfung im Entwurf vollständig.".into())
                )
            ));
            if i.geom[6] == 0. {
                label.push_str(t(
                    " Dicke offen. Gegenfläche und unabhängiges Kontrollmaß aufnehmen.",
                ));
            }
        }
        "resurvey" => {
            if i.kind != "Wand" {
                return Err("Für welche Wand brauchst du einen Fotostandpunkt?".into());
            }
            let [x, y, z, theta, w, h, _] = i.geom;
            let (sn, cs) = theta.to_radians().sin_cos();
            let mut aim = [w / 2., h / 2.];
            let mut why =
                "Öffnungsränder aus zwei seitlich versetzten Blickrichtungen mit Maßstab erfassen.";
            if let Some(k) = hole {
                let [u, b, a, r] = i.holes[k].rect;
                aim = [u + a / 2., b + r / 2.];
            } else if let Some(k) = gap {
                let g = &i.proof.unresolved[k];
                let [u, b, a, r] = serde_json::from_value::<[f64; 4]>(g["rect"].clone())
                    .map_err(|_| "Sichtbefund ohne Suchposition")?;
                aim = [u + a / 2., b + r / 2.];
                for (side, v) in g["support"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .take(4)
                    .enumerate()
                {
                    if v.as_f64().is_some_and(|v| v < 0.6) {
                        aim[side / 2] = [u, u + a, b, b + r][side];
                    }
                }
                why="Unklare Kante schräg von beiden Seiten aufnehmen. Versatz zur Fassade, Brüstung und freie Breite kontrollieren.";
            } else if kind == "foot" || kind == "top" {
                aim[1] = if kind == "foot" { 0. } else { h };
                why="Wandfuß und Abschluss an derselben Station mit Überstand erfassen und Höhe unabhängig prüfen.";
            } else if kind == "depth" || i.geom[6] == 0. {
                why="Wanddicke offen. Gegenfläche und Laibung mit Maßstab erfassen und eine zweite Kontrollmessung dokumentieren.";
            }
            let d = (w / 2.).clamp(1., 4.);
            let (tx, ty) = (x + aim[0] * cs, y + aim[0] * sn);
            let pos = [tx + d * sn, ty - d * cs, z + h.min(1.6)];
            i.proof.station = Some(pos);
            i.note = format!("Ziel XYZ ({tx:.3}, {ty:.3}, {:.3}) m. {why}", z + aim[1]);
            s.follow = i.id.clone();
            s.follow_face = usize::MAX;
            s.level = i.level.clone();
            let why = t(why);
            let ziel = satz!("Ziel XYZ ({tx:.3}, {ty:.3}, {:.3}) m. {why}", z + aim[1]);
            label.push_str(&satz!(" · Vorgeschlagene Kameraposition XYZ ({:.3}, {:.3}, {:.3}) m. {} Zugänglichkeit prüfen.",pos[0],pos[1],pos[2],ziel));
        }
        "turn" => {
            if !review::can_turn(i) {
                return Err(
                    "Wendung gesperrt. Sind Dicke und Sichtbefunde geklärt und die Kanten frei?"
                        .into(),
                );
            }
            review::turn(i);
            label.push_str(t(
                " · Achse wenden und Stationen spiegeln. Die Mittelachse bleibt erhalten.",
            ));
        }
        "lock" | "unlock" => {
            if gap.is_some() {
                return Err("Die Sichtlücke hat noch keine bestätigte Geometrie. Welche Öffnung möchtest du fixieren?".into());
            }
            let flag = tool == "lock";
            if let Some(k) = hole {
                if i.locked {
                    return Err(
                        "Die Wand ist fixiert. Möchtest du zuerst ihre Sperre lösen?".into(),
                    );
                }
                i.holes[k].locked = flag;
            } else {
                i.locked = flag;
            }
            i.changed();
            label.push_str(t(if flag {
                " · Geometrie fixieren"
            } else {
                " · Sperre aufheben"
            }));
        }
        "correct" => {
            if i.locked || gap.is_some() {
                return Err("Die Geometrie ist fixiert oder ungeklärt. Welche belegte Kante möchtest du bearbeiten?".into());
            }
            let field = a["field"]
                .as_str()
                .ok_or("Welches Maß möchtest du ändern?")?;
            let val = a["value"].as_f64().ok_or("Welcher Messwert gilt?")?;
            let adjust = |old: f64| match a["mode"].as_str() {
                Some("add") => old + val,
                Some("subtract") => old - val,
                _ => val,
            };
            let (old, new) = if let Some(k) = hole {
                let o = &mut i.holes[k];
                if o.locked {
                    return Err("Die Laibung ist fixiert. Soll ich die Sperre lösen?".into());
                }
                let axis =
                    match field {
                        "Links" | "X" => 0,
                        "Brüstung" | "Z" => 1,
                        "Breite" => 2,
                        "Höhe" => 3,
                        _ => return Err(
                            "Geht es um Breite, Höhe, Brüstung oder den Abstand vom Wandanfang?"
                                .into(),
                        ),
                    };
                if axis == 1 && o.sill.is_some() {
                    return Err("Verdeckte Brüstung zuerst am Fenster nachmessen. Welche Messreihe und welche Kontrolle gelten?".into());
                }
                let old = o.rect[axis];
                let new = adjust(old);
                o.rect[axis] = new;
                let [u, b, w, h] = o.rect;
                if u < 0.
                    || b < 0.
                    || w <= 0.
                    || h <= 0.
                    || u + w > i.geom[4] + 1e-8
                    || b + h > i.geom[5] + 1e-8
                    || o.kind == "Tür" && b != 0.
                {
                    return Err("Die Öffnung passt so nicht in die Wand. Welches Maß gilt?".into());
                }
                o.confirmed = false;
                if i.holes.iter().enumerate().any(|(other, q)| {
                    let [x, y, a, b] = q.rect;
                    other != k
                        && u < x + a
                        && x < u + w
                        && b + y > i.holes[k].rect[1]
                        && y < i.holes[k].rect[1] + h
                }) {
                    return Err("Die Öffnung würde sich mit einer anderen überschneiden. Welchen Abstand möchtest du?".into());
                }
                i.changed();
                (old, new)
            } else {
                let axis = LABELS
                    .iter()
                    .position(|v| *v == field)
                    .ok_or("Welche Öffnung soll ich anpassen?")?;
                if axis != 6 && i.holes.iter().any(|o| o.locked) {
                    return Err("Eine fixierte Laibung schützt die Wandlage. Welche Sperre soll gelöst werden?".into());
                }
                let old = i.geom[axis];
                let new = adjust(old);
                i.set(axis, new)?;
                if i.holes.iter().any(|o| {
                    o.rect[0] + o.rect[2] > i.geom[4] + 1e-8
                        || o.rect[1] + o.rect[3] > i.geom[5] + 1e-8
                }) {
                    return Err("Eine Öffnung läge außerhalb der Wand. Welche Maße gelten?".into());
                }
                if axis == 6 {
                    i.proof.opposite = None;
                    i.proof.depth_ref.clear();
                    i.proof.depth_control.clear();
                    i.proof.measured[2] = 0.;
                }
                if axis != 6 {
                    for h in &mut i.holes {
                        h.confirmed = false;
                    }
                }
                (old, new)
            };
            let unit = if field == "Winkel" { "°" } else { "m" };
            let field = t(match (hole, field) {
                (Some(_), "X" | "Links") => "Abstand vom Wandanfang",
                (Some(_), "Z" | "Brüstung") => "Brüstung",
                _ => field,
            });
            label.push_str(&satz!(
                " · {field} von {old:.4} auf {new:.4} {unit}. Maßkontrolle erneut erforderlich."
            ));
        }
        _ => return Err("Welche Änderung am Aufmaß meinst du?".into()),
    }
    Ok(apply(s, label))
}

impl Dialog {
    pub(crate) fn beschaeftigt(&self) -> bool {
        self.pending.is_some()
    }
    pub(crate) fn verbindungswechsel(&mut self) {
        self.turns.clear();
        self.prior = None;
        self.scope.clear();
        self.message.clear();
    }
    fn send(
        &mut self,
        ki: &Verbindung,
        stufe: Denkstufe,
        ui: &Ui,
        p: &Plan,
        f: &Fach,
        selection: Option<&str>,
        last: Option<&str>,
        zeichnung: Option<(&Modell, Option<&Ziel>)>,
    ) {
        let s = &f.survey;
        let mut prompt = std::mem::take(&mut self.input).trim().to_owned();
        self.preview = None;
        self.reference = match ort::benannt(&mut prompt, s, zeichnung.map(|t| t.0)) {
            Ok(benannt) => benannt,
            Err(e) => {
                self.message = e;
                self.prior = None;
                self.reference = None;
                return;
            }
        };
        let mut area = Vec::new();
        for (ix, i) in s.items.iter().enumerate() {
            if let Some(run) = s.runs.get(&i.run) {
                if !run.area.trim().is_empty()
                    && prompt.to_lowercase().contains(&run.area.to_lowercase())
                {
                    area.push(ix);
                }
            }
        }
        let explicit_area = !area.is_empty();
        if explicit_area {
            self.scope = area;
        } else if self.turns.is_empty()
            || self.scope.is_empty()
            || self.scope.iter().any(|k| *k >= s.items.len())
        {
            self.scope = (0..s.items.len()).collect();
        }
        if let Some(ort::Referenz::Aufnahme(ix, _)) = self.reference.as_ref() {
            if !explicit_area {
                self.scope = vec![*ix];
            }
        } else if let Some(token) = selection.filter(|_| !explicit_area) {
            if let Some(k) = self.scope.iter().copied().find(|k| {
                s.items[*k].target == token || s.items[*k].holes.iter().any(|h| h.target == token)
            }) {
                self.scope = vec![k];
            }
        }
        // Only generic categories and availability flags leave the editor.
        for name in std::iter::once(&p.name)
            .chain(std::iter::once(&p.bezug.projekt_id))
            .chain(s.runs.values().map(|r| &r.area))
            .chain(s.items.iter().map(|i| &i.id))
            .chain(s.items.iter().flat_map(|i| i.holes.iter().map(|h| &h.id)))
            .chain(p.teile.iter().map(|t| &t.token))
        {
            if name.chars().count() > 2 {
                ort::ersetzen(&mut prompt, name, "[Bereich]");
            }
        }
        let selected = self
            .scope
            .iter()
            .find(|k| **k == s.selected)
            .or_else(|| self.scope.first())
            .and_then(|k| s.items.get(*k));
        let state = json!({"selection":selected.map(|i|json!({"type":i.kind,"locked":i.locked,"depthMissing":i.geom[6]==0.,"gaps":i.proof.unresolved.len(),"windows":i.holes.iter().filter(|h|h.kind=="Fenster").count(),"doors":i.holes.iter().filter(|h|h.kind=="Tür").count()})),
 "storey":matches!(self.reference,Some(ort::Referenz::Geschoss(_))),
 "drawingWindow":matches!(self.reference,Some(ort::Referenz::Blatt(_)))||zeichnung.is_some_and(|(_,z)|matches!(z,Some(Ziel::Oeffnung(..)))),
 "inclines":s.fit.slopes.len(),"mobile":!s.mobil.empty(),"sources":!f.pilot.paths.is_empty(),"aligned":s.fit.passed,"walls":self.scope.iter().filter(|ix|s.items[**ix].kind=="Wand").count(),"previous":self.prior});
        let history = self
            .turns
            .iter()
            .rev()
            .take(4)
            .rev()
            .map(|x| json!({"user":x["user"],"reply":x["reply"],"pending":x["pending"]}))
            .collect::<Vec<_>>();
        let job = json!({"action":"ai","state":state,"prompt":prompt,"history":history});
        self.turns.push(json!({"user":prompt}));
        if self.turns.len() > 8 {
            self.turns.remove(0);
        }
        self.fingerprint = sha(&(f, selection, last, zeichnung));
        self.preview = None;
        self.message.clear();
        let output: Task = Default::default();
        let stop: Stop = Default::default();
        self.pending = Some(Pending {
            output: output.clone(),
            stop: stop.clone(),
        });
        let ctx = ui.ctx().clone();
        let ki = ki.clone();
        std::thread::spawn(move || {
            let result = client::dialog(&ki, stufe, job, &stop);
            *output.lock().unwrap() = Some(result);
            ctx.request_repaint();
        });
    }
    fn answer(&mut self, text: String, short: String, pending: bool) {
        if let Some(turn) = self.turns.last_mut() {
            turn["display"] = json!(text);
            turn["reply"] = json!(short);
            turn["pending"] = json!(pending);
        }
    }
    pub(crate) fn ui(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        f: &Fach,
        selection: Option<&str>,
        last: Option<&str>,
        ki: &Verbindung,
        stufe: Denkstufe,
        zeichnung: Option<(&Modell, Option<&Ziel>)>,
    ) -> Option<Action> {
        let root = Id::new(("spatial", &p.bezug.digest, &f.pilot.paths, f.aktiv));
        let busy = ui.data_mut(|d| d.get_temp::<Task>(root)).is_some();
        if (self.preview.is_some() || self.pending.is_some())
            && self.fingerprint != sha(&(f, selection, last, zeichnung))
        {
            self.pending = None;
            self.preview = None;
            self.scope.clear();
            self.prior = None;
            self.answer(
                "Die Auswahl hat sich geändert. Bitte den Auftrag aktualisieren.".into(),
                "context changed".into(),
                false,
            );
        }
        let result = self
            .pending
            .as_ref()
            .and_then(|pending| pending.output.lock().unwrap().take());
        if let Some(result) = result {
            self.pending = None;
            match result {
                Err(err) => self.answer(
                    format!("KI-Agent · {err} Manuelle Bearbeitung ist weiterhin möglich."),
                    "unavailable".into(),
                    false,
                ),
                Ok(v) => {
                    let short = json!({"tool":v["tool"],"target":v["args"]["target"],"ordinal":v["args"]["ordinal"],"field":v["args"]["field"]});
                    if v["tool"] != "ask" {
                        self.prior = Some(short.clone());
                    }
                    match ort::vorbereiten(
                        f,
                        p,
                        &self.scope,
                        &v,
                        last,
                        selection,
                        zeichnung,
                        self.reference.as_ref(),
                    ) {
                        Ok(preview) => {
                            self.answer(preview.label.clone(), short.to_string(), false);
                            self.preview = Some(preview);
                        }
                        Err(question) => {
                            self.answer(question.clone(),if v["tool"]=="ask"||!question.chars().any(|c|c.is_ascii_digit()){question}else{"Please specify the intended wall or opening, counting from the start.".into()},true);
                        }
                    }
                }
            }
        }
        ui.separator();
        ui.strong(crate::sprache::satz!("Gespräch · {}", ki.name()))
            .on_hover_text(ki.empfaenger());
        if ki.aktiv() {
            ui.label(crate::sprache::t("Mit „Fragen“ sendest du deine Eingabe, den Gesprächsbezug und Angaben zur Auswahl an das gewählte Modell."));
        } else if self.preview.is_none() {
            ui.label(crate::sprache::t("Lokale Prüfungen bleiben verfügbar."));
            return None;
        }
        if !self.turns.is_empty() {
            ScrollArea::vertical()
                .id_salt("agent-chat")
                .max_height(240.)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for t in &self.turns {
                        ui.strong(t["user"].as_str().unwrap_or_default());
                        if let Some(text) = t["display"].as_str() {
                            ui.label(crate::sprache::meldung(text));
                        }
                    }
                });
        }
        if !self.message.is_empty() {
            ui.label(crate::sprache::meldung(self.message.as_str()));
        }
        if self.pending.is_some() {
            ui.spinner();
            ui.label(crate::sprache::t("Das Modell antwortet …"));
            if ui
                .button(crate::sprache::t("KI-Anfrage abbrechen"))
                .clicked()
            {
                self.pending = None;
                self.answer(
                    "Abgebrochen. Keine Änderung übernommen.".into(),
                    "cancelled".into(),
                    false,
                );
            }
            return None;
        }
        let resp = ui.add(
            TextEdit::singleline(&mut self.input)
                .char_limit(1200)
                .hint_text(crate::sprache::t("Was möchtest du am Aufmaß ändern?"))
                .desired_width(f32::INFINITY),
        );
        let send = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if (ui
            .add_enabled(
                ki.aktiv() && !busy && !self.input.trim().is_empty(),
                Button::new(crate::sprache::t("Fragen")),
            )
            .clicked()
            || send)
            && !busy
            && ki.aktiv()
            && !self.input.trim().is_empty()
        {
            self.send(ki, stufe, ui, p, f, selection, last, zeichnung);
            return None;
        }
        if let Some(v) = &self.preview {
            ui.label(crate::sprache::t(
                "Vorschau · Änderungen kannst du im Gespräch korrigieren.",
            ));
            if self
                .prior
                .as_ref()
                .is_some_and(|intent| intent["tool"] == "resurvey")
            {
                if let Action::Apply(next) = &v.action {
                    if let Some(item) = next.items.get(next.selected) {
                        viewpoint(ui, item);
                    }
                }
            }
            if let Some(ticket) = &v.ticket {
                ui.add_enabled_ui(!busy && self.input.trim().is_empty(), |ui| {
                    ticket.save(ui, &f.survey)
                });
            }
            let aktion = match &v.action {
                Action::Storey(_) => "Geschoss zur Prüfung öffnen",
                Action::Book(_, true) => "Messpaar im Messbuch vorlegen",
                Action::Book(_, false) => "Im Messbuch anzeigen",
                _ if v.ticket.is_some() => "Im Aufmaß anzeigen",
                _ => "Vorschlag anwenden",
            };
            if ui
                .add_enabled(
                    !busy && self.input.trim().is_empty(),
                    Button::new(crate::sprache::t(aktion)),
                )
                .clicked()
            {
                if let Action::Apply(next) = &v.action {
                    if let Err(e) = next.agentenstand(
                        p,
                        self.prior
                            .as_ref()
                            .and_then(|q| q["tool"].as_str())
                            .unwrap_or_default(),
                    ) {
                        self.message = e;
                        self.preview = None;
                        return None;
                    }
                }
                let v = self.preview.take().unwrap();
                if let Some(action) = v.launch {
                    ui.data_mut(|d| {
                        d.insert_temp(root.with("ai-request"), json!({"action":action}))
                    });
                }
                self.message = if v.launch.is_some() {
                    "Auftrag vorbereitet. Ergebnis im Aufmaß prüfen."
                } else {
                    match &v.action {
                        Action::Import => "Dateiauswahl angefordert.",
                        Action::Undo => "Rücknahme angefordert.",
                        Action::Storey(_) => "Auswahl zur Prüfung angefordert.",
                        _ => "Vorschlag im lokalen Entwurf angewandt.",
                    }
                }
                .into();
                return Some(v.action);
            }
            if ui
                .button(crate::sprache::t("Vorschlag verwerfen"))
                .clicked()
            {
                self.preview = None;
                self.prior = None;
                self.message = "Verworfen.".into();
            }
        }
        if !self.turns.is_empty() && ui.button(crate::sprache::t("Neues Gespräch")).clicked() {
            *self = Default::default();
        }
        if busy {
            ui.label(crate::sprache::t(
                "Das Fachwerkzeug läuft. Ergebnis im Aufmaß abwarten.",
            ));
        }

        None
    }
}

pub(super) fn viewpoint(ui: &mut Ui, i: &Item) {
    let Some([a, b, _]) = i.proof.station else {
        return;
    };
    if i.kind != "Wand" {
        return;
    }
    let [x, y, _, angle, width, _, _] = i.geom;
    let (sn, cs) = angle.to_radians().sin_cos();
    let point = |u: f64| pos2((u * cs) as f32, (u * sn) as f32);
    let from = pos2((a - x) as f32, (b - y) as f32);
    let mut bounds = Rect::from_two_pos(point(0.), point(width));
    bounds.extend_with(from);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 132.), Sense::hover());
    let pen = ui.painter_at(r);
    pen.rect_filled(r, 5., crate::design::NAVY);
    let scale =
        ((r.width() - 28.).max(1.) / bounds.width().max(0.1)).min(102. / bounds.height().max(0.1));
    let project = |p: Pos2| r.center() + (p - bounds.center()) * scale;
    pen.line_segment(
        [project(point(0.)), project(point(width))],
        Stroke::new(4_f32, Color32::WHITE),
    );
    for h in &i.holes {
        let l = h.rect[0];
        pen.line_segment(
            [project(point(l)), project(point(l + h.rect[2]))],
            Stroke::new(6_f32, crate::design::TEAL),
        );
    }
    let camera = project(from);
    let aim = project(point(
        ((a - x) * cs + (b - y) * sn).clamp(0., width.max(0.)),
    ));
    pen.circle_filled(camera, 5., Color32::GOLD);
    if camera.distance(aim) > 1. {
        pen.arrow(camera, aim - camera, Stroke::new(1.7_f32, Color32::GOLD));
    }
    ui.label(crate::sprache::t("Grundriss · Gelb zeigt den möglichen Standpunkt und die Blickrichtung. Zugang und Sicht vor Ort prüfen."));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gespraech() {
        let mut f = Fach::default();
        f.lokal = true;
        let mut i = Item {
            geom: [0., 0., 0., 0., 8., 3., 0.],
            kind: "Wand".into(),
            id: "Test".into(),
            level: "EG".into(),
            ..Default::default()
        };
        for x in [4., 1.] {
            i.holes.push(Hole {
                kind: "Fenster".into(),
                rect: [x, 1., 1., 1.],
                ..Default::default()
            })
        }
        f.survey.items.push(i);
        let p = Plan::beispiel();
        let mut proposal = json!({"tool":"resurvey","args":{"target":"window","ordinal":2}});
        if std::env::var_os("SURVEY_TEST_GRAT").is_some() {
            let ki = Verbindung {
                anbieter: crate::ki::Anbieter::Lokal,
                ziel: Some(crate::ki::Ziel::lokal()),
            };
            proposal=client::dialog(&ki,Denkstufe::High,json!({"action":"ai","prompt":"An der Hofseite fehlt mir das zweite Fenster. Zeig mir, von wo ich noch ein Bild machen soll.","history":[],
 "state":{"selection":{"type":"Wand","locked":false,"depthMissing":true,"gaps":0,"windows":2,"doors":0},"sources":true,"aligned":true,"walls":1,"previous":null}}),&std::sync::atomic::AtomicBool::new(false)).unwrap();
            println!("Synthetische Modellantwort {proposal}");
            assert_eq!(proposal["tool"], "resurvey");
            assert_eq!(proposal["args"]["ordinal"], 2);
        }
        assert!(prepare(
            &f,
            &p,
            &[0],
            &json!({"tool":"sill","args":{"target":"window","ordinal":0}}),
            None,
            None
        )
        .is_err());
        let v = prepare(&f, &p, &[0], &proposal, None, None).unwrap();
        let Action::Apply(next) = v.action else {
            panic!()
        };
        assert_eq!(next.items[0].proof.station.unwrap()[0], 4.5);
        assert!(f.survey.items[0].proof.station.is_none());
        let mut q = json!({"tool":"correct","args":{"target":"window","ordinal":0,"field":"Links","mode":"add","value":0.02}});
        assert!(prepare(&f, &p, &[0], &q, None, None).is_err());
        q["args"]["ordinal"] = json!(2);
        for feld in ["Links", "X"] {
            q["args"]["field"] = json!(feld);
            let ergebnis = prepare(&f, &p, &[0], &q, None, None).unwrap();
            assert!(ergebnis.label.contains("Abstand vom Wandanfang"));
            let Action::Apply(after) = ergebnis.action else {
                panic!()
            };
            assert_eq!(after.items[0].holes[0].rect[0], 4.02);
            assert_eq!(after.items[0].holes[1], f.survey.items[0].holes[1]);
            assert_eq!(after.items[0].geom, f.survey.items[0].geom);
        }
        f.survey.items[0].holes[0].locked = true;
        assert!(prepare(&f, &p, &[0], &q, None, None).is_err());
    }
}
