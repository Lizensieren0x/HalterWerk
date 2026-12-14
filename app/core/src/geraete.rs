//! Gerätebibliothek: mitgelieferte, mit Quelle belegte Geräte und eigene Einträge.

use crate::speicher::{lies_json, schreibe_json};
use crate::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Geraet {
    #[serde(default)]
    pub id: String,
    pub hersteller: String,
    pub modell: String,
    pub breite_mm: f64,
    pub hoehe_mm: f64,
    pub tiefe_mm: f64,
    #[serde(default)]
    pub gewicht_g: Option<f64>,
    #[serde(default)]
    pub kabelaustritt: Option<String>,
    #[serde(default)]
    pub max_leistung_w: Option<f64>,
    #[serde(default)]
    pub max_umgebung_c: Option<f64>,
    /// Woher die Maße stammen, zum Beispiel eine Herstellerseite.
    #[serde(default)]
    pub quelle: Option<String>,
    /// Nur wahr, wenn die Maße belegt oder vom Nutzer selbst nachgemessen sind.
    #[serde(default)]
    pub bestaetigt: bool,
    /// Wird beim Laden gesetzt, nicht aus der Datei übernommen.
    #[serde(default, skip_deserializing)]
    pub eigenes: bool,
}

#[derive(Serialize, Deserialize)]
struct Datei {
    version: u32,
    geraete: Vec<Geraet>,
}

pub struct Geraetebibliothek {
    mitgeliefert: PathBuf,
    eigene: PathBuf,
}

impl Geraet {
    fn pruefe(&self) -> Ergebnis<()> {
        let f = |m: &str| Err(Fehler::neu("geraet_ungueltig", m));
        if self.modell.trim().is_empty() {
            return f("Bitte gib einen Namen für das Gerät ein.");
        }
        if [self.breite_mm, self.hoehe_mm, self.tiefe_mm]
            .iter()
            .any(|m| !m.is_finite() || *m < 1.0 || *m > 2000.0)
        {
            return f("Breite, Höhe und Tiefe müssen zwischen 1 und 2000 mm liegen.");
        }
        if self
            .gewicht_g
            .is_some_and(|g| !g.is_finite() || g <= 0.0 || g > 200_000.0)
        {
            return f("Das Gewicht muss zwischen 0 und 200 kg liegen.");
        }
        if self
            .max_leistung_w
            .is_some_and(|w| !w.is_finite() || w < 0.0)
        {
            return f("Die Leistung darf nicht negativ sein.");
        }
        Ok(())
    }

    /// Text für die KI. Fehlende Angaben werden ausdrücklich als unbekannt genannt.
    pub fn beschreibung(&self) -> String {
        let o = |w: Option<f64>, e: &str| w.map_or("unbekannt".into(), |w| format!("{w} {e}"));
        format!(
            "{} {}: Breite {} mm, Höhe {} mm, Tiefe {} mm, Gewicht {}, Kabelaustritt {}, maximale Leistung {}. Maße {}.",
            self.hersteller,
            self.modell,
            self.breite_mm,
            self.hoehe_mm,
            self.tiefe_mm,
            o(self.gewicht_g, "g"),
            self.kabelaustritt.as_deref().unwrap_or("unbekannt"),
            o(self.max_leistung_w, "W"),
            if self.bestaetigt { "bestätigt" } else { "UNBESTÄTIGT, weise die Person darauf hin, dass sie nachmessen soll" }
        )
    }
}

impl Geraetebibliothek {
    pub fn neu(mitgeliefert: PathBuf, datenordner: &Path) -> Self {
        Self {
            mitgeliefert,
            eigene: datenordner.join("eigene-geraete.json"),
        }
    }

    fn lies(pfad: &Path) -> Ergebnis<Vec<Geraet>> {
        Ok(lies_json::<Datei>(pfad)?
            .map(|d| d.geraete)
            .unwrap_or_default())
    }

    pub fn alle(&self) -> Ergebnis<Vec<Geraet>> {
        let mut liste = Self::lies(&self.eigene)?;
        liste.iter_mut().for_each(|g| g.eigenes = true);
        liste.extend(Self::lies(&self.mitgeliefert)?);
        Ok(liste)
    }

    pub fn finde(&self, id: &str) -> Ergebnis<Geraet> {
        self.alle()?
            .into_iter()
            .find(|g| g.id == id)
            .ok_or_else(|| Fehler::neu("geraet_fehlt", "Das gewählte Gerät gibt es nicht mehr."))
    }

    /// Legt ein eigenes Gerät an (leere ID) oder ändert ein bestehendes eigenes.
    pub fn speichere(&self, mut g: Geraet) -> Ergebnis<Geraet> {
        g.pruefe()?;
        let mut liste = Self::lies(&self.eigene)?;
        if g.id.is_empty() {
            g.id = format!("eigen-{}", crate::projekte::neue_id());
            liste.push(g.clone());
        } else {
            let platz = liste.iter_mut().find(|x| x.id == g.id).ok_or_else(|| {
                Fehler::neu(
                    "geraet_fest",
                    "Mitgelieferte Geräte können nicht geändert werden.",
                )
            })?;
            *platz = g.clone();
        }
        schreibe_json(
            &self.eigene,
            &Datei {
                version: 1,
                geraete: liste,
            },
        )?;
        g.eigenes = true;
        Ok(g)
    }

    pub fn loesche(&self, id: &str) -> Ergebnis<()> {
        let mut liste = Self::lies(&self.eigene)?;
        let vorher = liste.len();
        liste.retain(|g| g.id != id);
        if liste.len() == vorher {
            return Err(Fehler::neu(
                "geraet_fest",
                "Nur eigene Geräte können gelöscht werden.",
            ));
        }
        schreibe_json(
            &self.eigene,
            &Datei {
                version: 1,
                geraete: liste,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bib(d: &Path) -> Geraetebibliothek {
        Geraetebibliothek::neu(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../devices/geraete.json"),
            d,
        )
    }

    fn test_geraet() -> Geraet {
        serde_json::from_str(
            r#"{"hersteller":"","modell":"Netzteil","breite_mm":60,"hoehe_mm":30,"tiefe_mm":120}"#,
        )
        .unwrap()
    }

    #[test]
    fn mitgelieferte_geraete_haben_quellen() {
        let d = tempfile::tempdir().unwrap();
        let alle = bib(d.path()).alle().unwrap();
        assert!(!alle.is_empty());
        for g in alle {
            g.pruefe().unwrap();
            assert!(
                g.bestaetigt && !g.eigenes && g.quelle.unwrap().starts_with("https://"),
                "{}",
                g.modell
            );
        }
    }

    #[test]
    fn eigene_anlegen_aendern_loeschen() {
        let d = tempfile::tempdir().unwrap();
        let b = bib(d.path());
        let mut g = b.speichere(test_geraet()).unwrap();
        assert!(g.eigenes && !g.bestaetigt);
        assert!(
            g.beschreibung().contains("UNBESTÄTIGT")
                && g.beschreibung().contains("Gewicht unbekannt")
        );
        g.breite_mm = 65.0;
        b.speichere(g.clone()).unwrap();
        assert_eq!(b.finde(&g.id).unwrap().breite_mm, 65.0);
        b.loesche(&g.id).unwrap();
        assert!(b.finde(&g.id).is_err());
        let fest = b.alle().unwrap().remove(0);
        assert!(b.loesche(&fest.id).is_err() && b.speichere(fest).is_err());
    }

    #[test]
    fn weist_unsinn_und_beschaedigte_datei_ab() {
        let d = tempfile::tempdir().unwrap();
        let b = bib(d.path());
        assert!(b
            .speichere(Geraet {
                breite_mm: -1.0,
                ..test_geraet()
            })
            .is_err());
        assert!(b
            .speichere(Geraet {
                modell: " ".into(),
                ..test_geraet()
            })
            .is_err());
        std::fs::write(d.path().join("eigene-geraete.json"), "{kaputt").unwrap();
        assert_eq!(b.alle().unwrap_err().code, "lesen");
        assert!(
            b.speichere(test_geraet()).is_err(),
            "darf beschädigte Daten nicht überschreiben"
        );
    }
}
