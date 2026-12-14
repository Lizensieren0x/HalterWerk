//! Liest und schreibt die Parameter eines OpenSCAD-Dateikopfs im Customizer-Format.
//! Der SCAD-Kopf ist damit die einzige Quelle für Standardwerte und Grenzen.

use crate::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Wert {
    Schalter(bool),
    Zahl(f64),
}

impl Wert {
    pub fn scad(&self) -> String {
        match self {
            Wert::Schalter(b) => b.to_string(),
            Wert::Zahl(z) => format!("{z}"),
        }
    }
}

pub type Werte = BTreeMap<String, Wert>;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Parameter {
    pub name: String,
    pub beschreibung: String,
    pub gruppe: String,
    pub standard: Wert,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub schritt: Option<f64>,
    pub einheit: Option<String>,
    pub ganzzahl: bool,
}

struct Zeile<'a> {
    name: &'a str,
    wert: Wert,
    /// Byte-Bereich des Literals innerhalb der Zeile.
    bereich: (usize, usize),
    kommentar: &'a str,
}

fn zerlege(zeile: &str) -> Option<Zeile<'_>> {
    let gleich = zeile.find('=')?;
    let name = zeile[..gleich].trim();
    let gueltig = !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !name.starts_with(|c: char| c.is_ascii_digit());
    if !gueltig {
        return None;
    }
    let semikolon = gleich + zeile[gleich..].find(';')?;
    let roh = &zeile[gleich + 1..semikolon];
    let literal = roh.trim();
    let start = gleich + 1 + (roh.len() - roh.trim_start().len());
    let wert = match literal {
        "true" => Wert::Schalter(true),
        "false" => Wert::Schalter(false),
        _ => Wert::Zahl(literal.parse::<f64>().ok().filter(|z| z.is_finite())?),
    };
    let rest = zeile[semikolon + 1..].trim();
    Some(Zeile {
        name,
        wert,
        bereich: (start, start + literal.len()),
        kommentar: rest.strip_prefix("//").unwrap_or("").trim(),
    })
}

/// Customizer-Parameter gibt es nur vor der ersten Modul- oder Funktionsdefinition.
fn kopf_ende(zeile: &str) -> bool {
    let z = zeile.trim_start();
    !z.starts_with("//")
        && (z.starts_with("module ") || z.starts_with("function ") || z.contains('{'))
}

pub fn lies(code: &str) -> Vec<Parameter> {
    let mut gruppe = String::from("Allgemein");
    let mut beschreibung = String::new();
    let mut liste = Vec::new();
    for zeile in code.lines() {
        if kopf_ende(zeile) {
            break;
        }
        let z = zeile.trim();
        if let Some(g) = z.strip_prefix("/* [").and_then(|r| r.strip_suffix("] */")) {
            gruppe = g.trim().to_string();
            beschreibung.clear();
        } else if let Some(k) = z.strip_prefix("//") {
            beschreibung = k.trim().to_string();
        } else if let Some(t) = zerlege(zeile) {
            if gruppe != "Hidden" {
                liste.push(baue(&t, &gruppe, &beschreibung));
            }
            beschreibung.clear();
        } else {
            beschreibung.clear();
        }
    }
    liste
}

fn baue(t: &Zeile<'_>, gruppe: &str, beschreibung: &str) -> Parameter {
    let (mut min, mut max, mut schritt) = (None, None, None);
    if let Some(inhalt) = t
        .kommentar
        .strip_prefix('[')
        .and_then(|r| r.split(']').next())
    {
        let zahlen: Vec<f64> = inhalt
            .split(':')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        match zahlen[..] {
            [a, b] => (min, max) = (Some(a), Some(b)),
            [a, s, b] => (min, schritt, max) = (Some(a), Some(s), Some(b)),
            _ => {}
        }
    }
    let mm = beschreibung.contains("in mm");
    Parameter {
        name: t.name.to_string(),
        beschreibung: if beschreibung.is_empty() {
            t.name.replace('_', " ")
        } else {
            beschreibung.to_string()
        },
        gruppe: gruppe.to_string(),
        standard: t.wert,
        min,
        max,
        schritt,
        einheit: mm.then(|| "mm".to_string()),
        ganzzahl: !mm
            && schritt.is_some_and(|s| s.fract() == 0.0)
            && min.is_some_and(|m| m.fract() == 0.0),
    }
}

/// Prüft einen Wert gegen Typ und Grenzen.
pub fn pruefe_wert(p: &Parameter, wert: &Wert) -> Ergebnis<()> {
    let fehler = |m: String| {
        Err(Fehler::neu("parameter_ungueltig", format!("{}: {m}", p.beschreibung)).mit(&p.name))
    };
    match (p.standard, wert) {
        (Wert::Schalter(_), Wert::Schalter(_)) => Ok(()),
        (Wert::Zahl(_), Wert::Zahl(z)) => {
            let e = p
                .einheit
                .as_deref()
                .map(|e| format!(" {e}"))
                .unwrap_or_default();
            if !z.is_finite() {
                return fehler("ist keine gültige Zahl.".into());
            }
            if p.ganzzahl && z.fract() != 0.0 {
                return fehler(format!("{z} muss eine ganze Zahl sein."));
            }
            if let Some(m) = p.min.filter(|m| z < m) {
                return fehler(format!("{z}{e} ist zu klein, mindestens {m}{e}."));
            }
            if let Some(m) = p.max.filter(|m| z > m) {
                return fehler(format!("{z}{e} ist zu groß, höchstens {m}{e}."));
            }
            Ok(())
        }
        _ => fehler("hat den falschen Typ.".into()),
    }
}

/// Ersetzt Parameterwerte im Kopf eines SCAD-Quelltexts.
pub fn setze(code: &str, werte: &Werte) -> Ergebnis<String> {
    let parameter = lies(code);
    for (name, wert) in werte {
        let p = parameter.iter().find(|p| &p.name == name).ok_or_else(|| {
            Fehler::neu(
                "parameter_unbekannt",
                format!("Den Parameter „{name}“ gibt es nicht."),
            )
        })?;
        pruefe_wert(p, wert)?;
    }
    let mut kopf = true;
    let mut aus = String::with_capacity(code.len());
    for zeile in code.split_inclusive('\n') {
        kopf = kopf && !kopf_ende(zeile);
        let treffer = if kopf { zerlege(zeile) } else { None }
            .and_then(|t| werte.get(t.name).map(|w| (t.bereich, w)));
        match treffer {
            Some(((a, b), w)) => {
                aus.push_str(&zeile[..a]);
                aus.push_str(&w.scad());
                aus.push_str(&zeile[b..]);
            }
            None => aus.push_str(zeile),
        }
    }
    Ok(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEISPIEL: &str = "/* [Form] */\n// Breite in mm\nbreite = 20; // [5:0.5:100]\n// Anzahl Löcher\nn = 2; // [1:1:6]\nsenkung = true;\nmodule x() { breite = 5; }\n";

    #[test]
    fn liest_kopf() {
        let p = lies(BEISPIEL);
        assert_eq!(p.len(), 3);
        assert_eq!(
            (p[0].min, p[0].schritt, p[0].max),
            (Some(5.0), Some(0.5), Some(100.0))
        );
        assert_eq!(p[0].einheit.as_deref(), Some("mm"));
        assert!(!p[0].ganzzahl && p[1].ganzzahl);
        assert_eq!(p[2].standard, Wert::Schalter(true));
        assert_eq!(p[2].beschreibung, "senkung");
    }

    #[test]
    fn setzt_nur_im_kopf() {
        let w = Werte::from([
            ("breite".into(), Wert::Zahl(33.5)),
            ("senkung".into(), Wert::Schalter(false)),
        ]);
        let neu = setze(BEISPIEL, &w).unwrap();
        assert!(neu.contains("breite = 33.5; // [5:0.5:100]"));
        assert!(neu.contains("senkung = false;"));
        assert!(neu.contains("{ breite = 5; }"));
    }

    #[test]
    fn weist_ungueltiges_ab() {
        for (n, w) in [
            ("breite", Wert::Zahl(4.9)),
            ("breite", Wert::Zahl(101.0)),
            ("breite", Wert::Zahl(f64::NAN)),
            ("breite", Wert::Schalter(true)),
            ("n", Wert::Zahl(1.5)),
            ("gibtsnicht", Wert::Zahl(1.0)),
        ] {
            assert!(
                setze(BEISPIEL, &Werte::from([(n.into(), w)])).is_err(),
                "{n} {w:?}"
            );
        }
    }
}
