//! Eine Auswahl gilt für sämtliche Teilaufrufe eines Auftrags, einschließlich Korrekturen.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Denkstufe {
    #[default]
    #[serde(rename = "high", alias = "High")]
    High,
    #[serde(rename = "xhigh", alias = "very high", alias = "Very High")]
    SehrHoch,
    #[serde(rename = "max", alias = "Max")]
    Max,
}
impl Denkstufe {
    pub const ALLE: [Self; 3] = [Self::High, Self::SehrHoch, Self::Max];
    pub fn titel(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::SehrHoch => "Very High",
            Self::Max => "Max",
        }
    }
    pub(super) fn konfiguration(self) -> &'static str {
        match self {
            Self::High => r#"model_reasoning_effort="high""#,
            Self::SehrHoch => r#"model_reasoning_effort="xhigh""#,
            Self::Max => r#"model_reasoning_effort="max""#,
        }
    }
}

/// Nur vom Client gemeldete Zähler übernehmen. Ein nicht gemeldeter Wert bleibt offen.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Aufruf {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stufe: Option<Denkstufe>,
    pub schritt: String,
    pub dauer_ms: u64,
    pub eingabe: Option<u64>,
    pub ausgabe: Option<u64>,
    pub denken: Option<u64>,
}
impl Aufruf {
    pub fn anzeige(&self) -> String {
        if let Some(stufe) = self.stufe {
            return stufe.titel().into();
        }
        crate::ki::anzeigen(
            self.id
                .rsplit_once(" · ")
                .map_or("Modellserver", |(s, _)| s),
        )
    }
    pub(super) fn neu(
        id: &str,
        stufe: Option<Denkstufe>,
        schritt: &str,
        zeit: Duration,
        nutzung: &Value,
    ) -> Self {
        Self {
            id: id.to_string(),
            stufe,
            schritt: schritt.to_string(),
            dauer_ms: zeit.as_millis() as u64,
            eingabe: nutzung["input_tokens"].as_u64(),
            ausgabe: nutzung["output_tokens"].as_u64(),
            denken: nutzung["reasoning_output_tokens"]
                .as_u64()
                .or_else(|| nutzung["output_tokens_details"]["reasoning_tokens"].as_u64()),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stufen_bleiben_im_auftrag_und_werden_exakt_uebergeben() {
        let alt: Auftrag = serde_json::from_str("{}").unwrap();
        assert_eq!(alt.denkstufe, Denkstufe::High);
        for (i, key) in ["high", "xhigh", "max"].into_iter().enumerate() {
            let a: Auftrag = serde_json::from_value(json!({"denkstufe":key})).unwrap();
            assert_eq!(a.denkstufe, Denkstufe::ALLE[i]);
            assert_eq!(
                a.denkstufe.konfiguration(),
                format!("model_reasoning_effort=\"{key}\"")
            );
            assert_eq!(serde_json::to_value(a).unwrap()["denkstufe"], key);
        }
        assert!(serde_json::from_value::<Auftrag>(json!({"denkstufe":"irgendwas"})).is_err());
    }
}
