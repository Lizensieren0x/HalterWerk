//! Eigene Projekte, je eine JSON-Datei.

use crate::konstruktion::Konstruktion;
use crate::speicher::{lies_json, schreibe_json};
use crate::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Ein Beitrag im Gespräch, wie ihn die Oberfläche anzeigt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Beitrag {
    /// "nutzer" oder "ki"
    pub von: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Projekt {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub konstruktion: Option<Konstruktion>,
    #[serde(default = "eins")]
    pub stueckzahl: u32,
    #[serde(default)]
    pub gespraech: Vec<Beitrag>,
    #[serde(default)]
    pub geraet_id: Option<String>,
    /// Unix-Zeit in Sekunden
    #[serde(default)]
    pub geaendert: u64,
}

fn eins() -> u32 {
    1
}

fn jetzt() -> std::time::Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

pub fn neue_id() -> String {
    static ZAEHLER: AtomicU32 = AtomicU32::new(0);
    format!(
        "{:x}-{:x}",
        jetzt().as_micros(),
        ZAEHLER.fetch_add(1, Ordering::Relaxed)
    )
}

pub struct Projekte {
    ordner: PathBuf,
}

impl Projekte {
    pub fn neu(datenordner: &Path) -> Self {
        Self {
            ordner: datenordner.join("projekte"),
        }
    }

    fn pfad(&self, id: &str) -> Ergebnis<PathBuf> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(Fehler::neu("projekt_id", "Ungültige Projektkennung."));
        }
        Ok(self.ordner.join(format!("{id}.json")))
    }

    /// Alle lesbaren Projekte, neueste zuerst, dazu die Namen beschädigter Dateien.
    pub fn liste(&self) -> Ergebnis<(Vec<Projekt>, Vec<String>)> {
        let (mut gut, mut defekt) = (vec![], vec![]);
        if self.ordner.is_dir() {
            let e = std::fs::read_dir(&self.ordner).map_err(|e| {
                Fehler::neu("lesen", "Der Projektordner kann nicht gelesen werden.").mit(e)
            })?;
            for pfad in e
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "json"))
            {
                match lies_json::<Projekt>(&pfad) {
                    Ok(Some(p)) => gut.push(p),
                    _ => defekt.push(
                        pfad.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                    ),
                }
            }
        }
        gut.sort_by(|a, b| b.geaendert.cmp(&a.geaendert).then(b.id.cmp(&a.id)));
        Ok((gut, defekt))
    }

    pub fn speichere(&self, mut p: Projekt) -> Ergebnis<Projekt> {
        p.name = p.name.trim().chars().take(120).collect();
        if p.name.is_empty() {
            return Err(Fehler::neu(
                "projekt_name",
                "Bitte gib dem Projekt einen Namen.",
            ));
        }
        if p.id.is_empty() {
            p.id = neue_id();
        }
        p.geaendert = jetzt().as_secs();
        schreibe_json(&self.pfad(&p.id)?, &p)?;
        Ok(p)
    }

    pub fn loesche(&self, id: &str) -> Ergebnis<()> {
        std::fs::remove_file(self.pfad(id)?).map_err(|e| {
            Fehler::neu("loeschen", "Das Projekt konnte nicht gelöscht werden.").mit(e)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::customizer::{Wert, Werte};

    fn projekt(name: &str) -> Projekt {
        Projekt {
            id: String::new(),
            name: name.into(),
            konstruktion: Some(Konstruktion::Modul {
                modul: "klemme".into(),
                werte: Werte::from([
                    ("durchmesser".into(), Wert::Zahl(12.5)),
                    ("senkung".into(), Wert::Schalter(false)),
                ]),
            }),
            stueckzahl: 2,
            gespraech: vec![Beitrag {
                von: "nutzer".into(),
                text: "Größe „ß“".into(),
            }],
            geraet_id: None,
            geaendert: 0,
        }
    }

    #[test]
    fn speichert_und_laedt_unveraendert() {
        let d = tempfile::tempdir().unwrap();
        let s = Projekte::neu(d.path());
        assert!(s.liste().unwrap().0.is_empty());
        let a = s.speichere(projekt("Küche")).unwrap();
        assert_eq!(s.liste().unwrap().0, vec![a.clone()]);
        std::fs::write(d.path().join("projekte/kaputt.json"), "{").unwrap();
        let (gut, defekt) = s.liste().unwrap();
        assert_eq!((gut.len(), defekt), (1, vec!["kaputt.json".to_string()]));
        s.loesche(&a.id).unwrap();
        assert!(s.liste().unwrap().0.is_empty() && s.loesche(&a.id).is_err());
    }

    #[test]
    fn weist_gefaehrliche_ids_ab() {
        let d = tempfile::tempdir().unwrap();
        let s = Projekte::neu(d.path());
        assert!(s.loesche("../einstellungen").is_err());
        assert!(s
            .speichere(Projekt {
                id: "..\\x".into(),
                ..projekt("a")
            })
            .is_err());
        assert!(s.speichere(projekt("  ")).is_err());
    }
}
