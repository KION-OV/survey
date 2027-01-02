//! Anzeigesprache des Fensters. Persistierte Fachwerte, Dateiverträge,
//! Objektkennungen und Benutzereingaben behalten ihre Originalschreibweise.
use std::collections::BTreeMap;
#[cfg(not(test))]
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::LazyLock;

pub(crate) use survey_sprache::satz;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sprache {
    De,
    It,
    En,
}
#[cfg(test)]
thread_local! {static PROBE:std::cell::Cell<Sprache>=const{std::cell::Cell::new(Sprache::De)};}
#[cfg(not(test))]
static AKTIV: AtomicU8 = AtomicU8::new(0);
const DATEN: &str = include_str!("../module/sprache/Katalog.tsv");
static TEXTE: LazyLock<BTreeMap<String, [String; 2]>> = LazyLock::new(|| {
    DATEN
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with("# "))
        .filter_map(|s| {
            let mut f = s
                .split('\t')
                .map(|s| s.replace("\\n", "\n").replace("\\x20", " "));
            Some((f.next()?, [f.next()?, f.next()?]))
        })
        .collect()
});

impl Sprache {
    pub fn code(self) -> &'static str {
        match self {
            Self::De => "de",
            Self::It => "it",
            Self::En => "en",
        }
    }
    pub fn aktivieren(self) {
        #[cfg(test)]
        PROBE.set(self);
        #[cfg(not(test))]
        AKTIV.store(self as u8, Ordering::Relaxed)
    }
    pub fn lesen(wert: &str) -> Result<Self, String> {
        match wert.trim().to_ascii_lowercase().as_str() {
            "de" => Ok(Self::De),
            "it" => Ok(Self::It),
            "en" => Ok(Self::En),
            _ => Err("Sprache wählen · de | it | en".into()),
        }
    }
}
pub fn aktiv() -> Sprache {
    #[cfg(test)]
    {
        PROBE.get()
    }
    #[cfg(not(test))]
    match AKTIV.load(Ordering::Relaxed) {
        1 => Sprache::It,
        2 => Sprache::En,
        _ => Sprache::De,
    }
}
pub fn start() {
    if let Some(s) = crate::app::einstellung()
        .and_then(|p| std::fs::read(p.with_file_name("sprache.json")).ok())
        .and_then(|b| serde_json::from_slice::<String>(&b).ok())
        .and_then(|s| Sprache::lesen(&s).ok())
    {
        s.aktivieren();
    }
}
pub(crate) fn durch(text: &str, s: Sprache) -> &str {
    if s == Sprache::De {
        return text;
    }
    TEXTE
        .get(text)
        .map_or(text, |row| row[usize::from(s == Sprache::En)].as_str())
}
pub fn dezimal() -> &'static str {
    if aktiv() == Sprache::En {
        "."
    } else {
        ","
    }
}
pub fn t(text: &str) -> &str {
    durch(text, aktiv())
}

// Fachprüfungen, Bericht und Protokoll verwenden ihre einheitliche Quellsprache.
// Für deren Anzeige muss der ganze Wortlaut passen. Platzhalterinhalte
// (Kennungen, Belegnamen, Zahlen) bleiben bytegenau erhalten.
struct Muster {
    teile: Vec<&'static str>,
    ausgabe: [Vec<&'static str>; 2],
}
fn teile(mut text: &'static str) -> Option<(Vec<&'static str>, Vec<&'static str>)> {
    let mut bausteine = Vec::new();
    let mut namen = Vec::new();
    while let Some((fest, rest)) = text.split_once('{') {
        let (feld, nach) = rest.split_once('}')?;
        if feld.contains('{') || fest.contains('}') || (!namen.is_empty() && fest.is_empty()) {
            return None;
        }
        bausteine.push(fest);
        namen.push(feld);
        text = nach;
    }
    if text.contains('}') {
        return None;
    }
    bausteine.push(text);
    Some((bausteine, namen))
}
static MUSTER: LazyLock<Vec<Muster>> = LazyLock::new(|| {
    let mut alle: Vec<_> = TEXTE
        .iter()
        .filter_map(|(de, [it, en])| {
            if !de.contains('{') {
                return None;
            }
            let (basis, namen) = teile(de)?;
            if basis
                .iter()
                .flat_map(|s| s.chars())
                .filter(|c| c.is_alphabetic())
                .count()
                < 5
            {
                return None;
            }
            let (italienisch, a) = teile(it)?;
            let (englisch, b) = teile(en)?;
            if a != namen || b != namen {
                return None;
            }
            Some(Muster {
                teile: basis,
                ausgabe: [italienisch, englisch],
            })
        })
        .collect();
    alle.sort_by_key(|m| std::cmp::Reverse(m.teile.iter().map(|s| s.len()).sum::<usize>()));
    alle
});
impl Muster {
    fn anwenden(&self, s: &str, sprache: Sprache) -> Option<String> {
        let mut rest = s.strip_prefix(self.teile[0])?;
        let n = self.teile.len() - 1;
        if !rest.ends_with(self.teile[n]) {
            return None;
        }
        let ausgabe = &self.ausgabe[usize::from(sprache == Sprache::En)];
        let mut werte = Vec::with_capacity(n);
        for (i, &fest) in self.teile.iter().enumerate().skip(1) {
            let (wert, nach) = if i == n {
                (rest.strip_suffix(fest)?, "")
            } else {
                rest.split_once(fest)?
            };
            if wert.contains('\n') {
                return None;
            }
            werte.push(wert);
            rest = nach;
        }
        let mut ergebnis = String::from(ausgabe[0]);
        for (wert, fest) in werte.into_iter().zip(&ausgabe[1..]) {
            ergebnis.push_str(wert);
            ergebnis.push_str(fest);
        }
        Some(ergebnis)
    }
}
/// Ausschließlich für lokale Meldungen, nie für Eingabefelder oder Quelltexte.
pub fn meldung(input: impl Into<String>) -> String {
    let s = input.into();
    let sprache = aktiv();
    if sprache == Sprache::De {
        return s;
    }
    let v = durch(&s, sprache);
    if v != s {
        return v.into();
    }
    if s.len() > 8192 {
        return s;
    }
    if let Some(neu) = MUSTER.iter().find_map(|m| m.anwenden(&s, sprache)) {
        return neu;
    }
    // Ein Hinweis pro Zeile. Platzhalter eines Messbefunds dürfen
    // niemals die Werte des nächsten Befunds mit aufnehmen.
    if s.contains('\n') {
        return s.split('\n').map(meldung).collect::<Vec<_>>().join("\n");
    }
    s.split(" · ").map(t).collect::<Vec<_>>().join(" · ")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn katalog_ist_eindeutig_und_behaelt_kennungen() {
        let mut n = 0;
        for l in DATEN
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with("# "))
        {
            let teilstuecke = l.split('\t').collect::<Vec<_>>();
            assert_eq!(teilstuecke.len(), 3, "{l}");
            assert!(teilstuecke.iter().all(|s| !s.trim().is_empty()), "{l}");
            for sprache in &teilstuecke[1..] {
                let felder = |s: &str| {
                    s.split('{')
                        .skip(1)
                        .filter_map(|t| t.split_once('}').map(|(feld, _)| feld.to_owned()))
                        .collect::<Vec<_>>()
                };
                assert_eq!(felder(teilstuecke[0]), felder(sprache), "{l}");
            }
            n += 1;
        }
        assert_eq!(n, TEXTE.len());
        assert_eq!(durch("Speichern", Sprache::It), "Salva");
        assert_eq!(durch("Speichern", Sprache::En), "Save");
        assert_eq!(durch("W12 · F120", Sprache::En), "W12 · F120");
        Sprache::En.aktivieren();
        assert_eq!(meldung("Punkt F120"), "Point F120");
        assert_eq!(
            meldung("Punkt F120\nPunkt W12 · Kontrolle A weicht um 2.0 mm ab."),
            "Point F120\nPoint W12 · Kontrolle A differs by 2.0 mm."
        );
        assert_eq!(meldung("W12 · F120"), "W12 · F120");
        assert_eq!(
            meldung("Brüstung · 900 ± 1 mm · 902 ± 1 mm"),
            "Sill · 900 ± 1 mm · 902 ± 1 mm"
        );
        Sprache::De.aktivieren();
    }
}
