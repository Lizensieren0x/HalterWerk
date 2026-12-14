//! Antwortformat der KI und die Regeln, mit denen es überprüft wird.

use crate::customizer::{Wert, Werte};
use crate::konstruktion::Konstruktion;
use crate::module::Bibliothek;
use crate::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aktion {
    Rueckfrage,
    Modul,
    EigenerCode,
    NichtMoeglich,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Herkunft {
    Nutzer,
    Geraet,
    Annahme,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KiParameter {
    pub name: String,
    pub wert: f64,
    pub herkunft: Herkunft,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KiAntwort {
    pub aktion: Aktion,
    pub nachricht: String,
    #[serde(default)]
    pub fragen: Vec<String>,
    #[serde(default)]
    pub modul: String,
    #[serde(default)]
    pub parameter: Vec<KiParameter>,
    #[serde(default)]
    pub code: String,
    #[serde(default = "eins")]
    pub stueckzahl: u32,
    #[serde(default)]
    pub annahmen: Vec<String>,
    #[serde(default)]
    pub hinweise: Vec<String>,
}

fn eins() -> u32 {
    1
}

/// JSON-Schema ohne numerische Grenzen, weil strukturierte Ausgaben diese nicht unterstützen.
pub fn schema() -> Value {
    let texte = json!({ "type": "array", "items": { "type": "string" } });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["aktion", "nachricht", "fragen", "modul", "parameter", "code", "stueckzahl", "annahmen", "hinweise"],
        "properties": {
            "aktion": { "type": "string", "enum": ["rueckfrage", "modul", "eigener_code", "nicht_moeglich"] },
            "nachricht": { "type": "string", "description": "Kurze Erklärung für den Nutzer, ohne Fachbegriffe" },
            "fragen": texte,
            "modul": { "type": "string", "description": "Modul-ID, sonst leer" },
            "parameter": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["name", "wert", "herkunft"],
                    "properties": {
                        "name": { "type": "string" },
                        "wert": { "type": "number", "description": "Millimeter oder Anzahl; Schalter als 0 oder 1" },
                        "herkunft": { "type": "string", "enum": ["nutzer", "geraet", "annahme"] }
                    }
                }
            },
            "code": { "type": "string", "description": "Vollständiger OpenSCAD-Code bei eigener_code, sonst leer" },
            "stueckzahl": { "type": "integer" },
            "annahmen": texte,
            "hinweise": texte
        }
    })
}

/// Liest die Antwort, auch wenn lokale Modelle sie in einen Markdown-Block verpacken.
pub fn lies(text: &str) -> Ergebnis<KiAntwort> {
    let t = text.trim();
    let fehler = |e: String| {
        Fehler::neu(
            "ki_antwort",
            "Die KI hat nicht im vereinbarten Format geantwortet.",
        )
        .mit(e)
    };
    let (a, b) = match (t.find('{'), t.rfind('}')) {
        (Some(a), Some(b)) if a < b => (a, b),
        _ => return Err(fehler("kein JSON-Objekt gefunden".into())),
    };
    let mut antwort: KiAntwort =
        serde_json::from_str(&t[a..=b]).map_err(|e| fehler(e.to_string()))?;
    antwort.stueckzahl = antwort.stueckzahl.clamp(1, 50);
    Ok(antwort)
}

/// Alle Zahlen eines Textes, deutsch oder englisch geschrieben.
fn zahlen(text: &str) -> Vec<f64> {
    let mut liste = Vec::new();
    let mut akt = String::new();
    let mut z = text.chars().peekable();
    while let Some(c) = z.next() {
        if c.is_ascii_digit() {
            akt.push(c);
        } else if (c == ',' || c == '.')
            && !akt.is_empty()
            && z.peek().is_some_and(|n| n.is_ascii_digit())
        {
            akt.push('.');
        } else {
            liste.extend(akt.parse::<f64>().ok());
            akt.clear();
        }
    }
    liste.extend(akt.parse::<f64>().ok());
    liste
}

/// Steht der Wert (in mm) so oder in cm, m oder Zoll im Text?
pub fn kommt_vor(wert: f64, text: &str) -> bool {
    zahlen(text).iter().any(|z| {
        [1.0, 10.0, 1000.0, 25.4]
            .iter()
            .any(|f| (z * f - wert).abs() < 0.051)
    })
}

/// Was aus einer KI-Antwort folgt, nachdem sie überprüft wurde.
#[derive(Debug)]
pub enum Auswertung {
    Fragen(Vec<String>),
    Bauen(Konstruktion),
    NichtMoeglich,
}

/// `belegt` ist alles, was Nutzer und Gerätebibliothek tatsächlich angegeben haben.
/// Maße, die dort nicht vorkommen, gelten als geraten, egal was die KI behauptet.
pub fn werte_aus(a: &KiAntwort, b: &Bibliothek, belegt: &str) -> Ergebnis<Auswertung> {
    match a.aktion {
        Aktion::NichtMoeglich => Ok(Auswertung::NichtMoeglich),
        Aktion::Rueckfrage => {
            let f: Vec<String> = a
                .fragen
                .iter()
                .filter(|f| !f.trim().is_empty())
                .cloned()
                .collect();
            if f.is_empty() {
                return Err(
                    Fehler::neu("ki_antwort", "Die Rückfrage enthält keine Fragen.")
                        .mit("aktion=rueckfrage braucht mindestens einen Eintrag in fragen"),
                );
            }
            Ok(Auswertung::Fragen(f))
        }
        Aktion::EigenerCode => {
            let k = Konstruktion::Code {
                code: a.code.clone(),
            };
            k.code(b)?;
            Ok(Auswertung::Bauen(k))
        }
        Aktion::Modul => {
            let m = b.modul(&a.modul)?;
            let mut fragen = Vec::new();
            for name in &m.pflichtmasse {
                let p = m
                    .parameter
                    .iter()
                    .find(|p| &p.name == name)
                    .expect("beim Laden geprüft");
                match a.parameter.iter().find(|k| &k.name == name) {
                    None => fragen.push(format!("{}: Welches Maß hast du gemessen?", p.beschreibung)),
                    Some(k) if k.herkunft == Herkunft::Annahme || !kommt_vor(k.wert, belegt) => fragen.push(format!(
                        "{}: Ich habe keine sichere Angabe gefunden (meine Vermutung wäre {} mm). Welches Maß hast du gemessen?",
                        p.beschreibung, k.wert
                    )),
                    Some(_) => {}
                }
            }
            if !fragen.is_empty() {
                return Ok(Auswertung::Fragen(fragen));
            }
            let werte: Werte = a
                .parameter
                .iter()
                .map(|k| (k.name.clone(), Wert::Zahl(k.wert)))
                .collect();
            Ok(Auswertung::Bauen(Konstruktion::Modul {
                modul: m.id.clone(),
                werte: m.vervollstaendige(&werte)?,
            }))
        }
    }
}

/// Setzt die Modulbeschreibungen in die Systemanweisung ein.
pub fn systemtext(vorlage: &str, b: &Bibliothek) -> String {
    let mut s = String::new();
    for m in &b.module {
        s += &format!(
            "### {} ({})\n{} {}\nPflichtmaße: {}\n",
            m.id,
            m.titel,
            m.kurz,
            m.eignung,
            m.pflichtmasse.join(", ")
        );
        for p in &m.parameter {
            let g = match (p.min, p.max) {
                (Some(a), Some(b)) => format!("{a} bis {b}"),
                _ => "0 oder 1".into(),
            };
            s += &format!(
                "- {}: {}; {g}; Standard {}\n",
                p.name,
                p.beschreibung,
                p.standard.scad()
            );
        }
        s.push('\n');
    }
    vorlage.replace("{{MODULE}}", s.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn bib() -> Bibliothek {
        Bibliothek::lade(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scad-lib")).unwrap()
    }

    fn antwort(b: f64, h: f64, herkunft: &str) -> KiAntwort {
        lies(
            &json!({
                "aktion": "modul", "nachricht": "", "modul": "u_halterung",
                "parameter": [
                    { "name": "innen_breite", "wert": b, "herkunft": herkunft },
                    { "name": "innen_hoehe", "wert": h, "herkunft": herkunft }
                ]
            })
            .to_string(),
        )
        .unwrap()
    }

    #[test]
    fn erkennt_masse_in_verschiedenen_einheiten() {
        let t = "Sie ist 28 cm lang, 6,5 cm breit und 40mm hoch. Platte 1.2 m.";
        for (w, e) in [
            (280.0, true),
            (65.0, true),
            (40.0, true),
            (1200.0, true),
            (41.0, false),
            (6.0, false),
        ] {
            assert_eq!(kommt_vor(w, t), e, "{w}");
        }
    }

    #[test]
    fn geratene_masse_fuehren_zu_fragen() {
        let b = bib();
        let text = "Steckdosenleiste, 6 cm breit und 4 cm hoch";
        assert!(matches!(
            werte_aus(&antwort(60.0, 40.0, "nutzer"), &b, text),
            Ok(Auswertung::Bauen(_))
        ));
        assert!(
            matches!(werte_aus(&antwort(60.0, 40.0, "annahme"), &b, text), Ok(Auswertung::Fragen(f)) if f.len() == 2)
        );
        // Die KI behauptet „nutzer“, aber die Höhe wurde nie genannt.
        assert!(
            matches!(werte_aus(&antwort(60.0, 45.0, "nutzer"), &b, text), Ok(Auswertung::Fragen(f)) if f.len() == 1)
        );
    }

    #[test]
    fn ungueltige_antworten_sind_fehler() {
        let b = bib();
        assert!(lies("Gerne! Hier ist deine Halterung.").is_err());
        assert!(lies("{\"aktion\":\"tanzen\",\"nachricht\":\"\"}").is_err());
        assert!(lies("```json\n{\"aktion\":\"nicht_moeglich\",\"nachricht\":\"x\"}\n```").is_ok());
        assert!(werte_aus(
            &lies("{\"aktion\":\"rueckfrage\",\"nachricht\":\"\"}").unwrap(),
            &b,
            ""
        )
        .is_err());
        assert!(werte_aus(&antwort(900.0, 40.0, "nutzer"), &b, "900 x 40").is_err());
        let mut a = antwort(60.0, 40.0, "nutzer");
        a.parameter.push(KiParameter {
            name: "erfunden".into(),
            wert: 1.0,
            herkunft: Herkunft::Annahme,
        });
        assert_eq!(
            werte_aus(&a, &b, "60 x 40").unwrap_err().code,
            "parameter_unbekannt"
        );
        a.modul = "raumschiff".into();
        assert_eq!(werte_aus(&a, &b, "").unwrap_err().code, "modul_unbekannt");
    }

    #[test]
    fn systemtext_enthaelt_alle_module() {
        let b = bib();
        let s = systemtext(include_str!("../../../prompts/system.md"), &b);
        assert!(!s.contains("{{"));
        for m in &b.module {
            assert!(s.contains(&format!("### {}", m.id)));
        }
    }
}
