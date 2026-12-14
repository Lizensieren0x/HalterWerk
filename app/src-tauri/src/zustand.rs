//! Laufzeitzustand, Einstellungen und Schlüsselbund.

use halterwerk_core::geraete::Geraetebibliothek;
use halterwerk_core::llm::{schluessel_name, Anbieter};
use halterwerk_core::mesh::MeshInfo;
use halterwerk_core::module::Bibliothek;
use halterwerk_core::projekte::Projekte;
use halterwerk_core::pruefung::Druckbett;
use halterwerk_core::slicer::Druckprofil;
use halterwerk_core::speicher::{lies_json, schreibe_json};
use halterwerk_core::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Einstellungen {
    pub openscad_pfad: String,
    pub slicer_pfad: String,
    pub anbieter: Anbieter,
    pub ki_adresse: String,
    pub modell: String,
    pub druckbett: Druckbett,
    pub druckprofil: Druckprofil,
}

impl Default for Einstellungen {
    fn default() -> Self {
        Self {
            openscad_pfad: String::new(),
            slicer_pfad: String::new(),
            anbieter: Anbieter::Anthropic,
            ki_adresse: "https://api.anthropic.com".into(),
            modell: "claude-opus-5-5".into(),
            druckbett: Druckbett::default(),
            druckprofil: Druckprofil::default(),
        }
    }
}

pub struct GeprueftesModell {
    pub nummer: u64,
    pub stl: Vec<u8>,
    pub bestanden: bool,
    pub mesh: Option<MeshInfo>,
}

pub struct Zustand {
    pub bibliothek: Bibliothek,
    pub systemtext: String,
    pub geraete: Geraetebibliothek,
    pub projekte: Projekte,
    einstellungen: Mutex<Einstellungen>,
    einstellungen_pfad: PathBuf,
    modell: Mutex<Option<Arc<GeprueftesModell>>>,
    vorgang: Mutex<CancellationToken>,
}

/// Unlesbare Einstellungen dürfen den Start nicht verhindern. Die Datei bleibt zur Ansicht erhalten.
fn lade_einstellungen(pfad: &Path) -> Einstellungen {
    lies_json(pfad)
        .unwrap_or_else(|f| {
            eprintln!("{f}");
            let _ = std::fs::rename(pfad, pfad.with_extension("defekt.json"));
            None
        })
        .unwrap_or_default()
}

fn sperre<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Zustand {
    pub fn lade(ressourcen: &Path, daten: &Path) -> Ergebnis<Self> {
        let bibliothek = Bibliothek::lade(&ressourcen.join("scad-lib"))?;
        let einstellungen_pfad = daten.join("einstellungen.json");
        Ok(Self {
            systemtext: crate::befehle::systemtext(&ressourcen.join("prompts"), &bibliothek)?,
            bibliothek,
            geraete: Geraetebibliothek::neu(ressourcen.join("devices").join("geraete.json"), daten),
            projekte: Projekte::neu(daten),
            einstellungen: Mutex::new(lade_einstellungen(&einstellungen_pfad)),
            einstellungen_pfad,
            modell: Mutex::default(),
            vorgang: Mutex::default(),
        })
    }

    pub fn einstellungen(&self) -> Einstellungen {
        sperre(&self.einstellungen).clone()
    }

    pub fn setze_einstellungen(&self, neu: Einstellungen) -> Ergebnis<Einstellungen> {
        let b = neu.druckbett;
        if [b.x, b.y, b.z].iter().any(|m| !(50.0..=1000.0).contains(m)) {
            return Err(Fehler::neu(
                "einstellungen",
                "Der Bauraum muss je Richtung zwischen 50 und 1000 mm liegen.",
            ));
        }
        schreibe_json(&self.einstellungen_pfad, &neu)?;
        *sperre(&self.einstellungen) = neu.clone();
        Ok(neu)
    }

    /// Beendet einen noch laufenden Vorgang und beginnt einen neuen.
    pub fn neuer_vorgang(&self) -> CancellationToken {
        let mut v = sperre(&self.vorgang);
        v.cancel();
        *v = CancellationToken::new();
        v.clone()
    }

    pub fn brich_ab(&self) {
        sperre(&self.vorgang).cancel();
    }

    /// Merkt sich das zuletzt erzeugte Mesh. Vorschau und Export benutzen genau diese Daten.
    pub fn merke_modell(&self, mut m: GeprueftesModell) -> u64 {
        let mut platz = sperre(&self.modell);
        m.nummer = platz.as_ref().map_or(1, |a| a.nummer + 1);
        let n = m.nummer;
        *platz = Some(Arc::new(m));
        n
    }

    pub fn modell(&self, nummer: u64) -> Ergebnis<Arc<GeprueftesModell>> {
        sperre(&self.modell)
            .clone()
            .filter(|m| m.nummer == nummer)
            .ok_or_else(|| {
                Fehler::neu(
                    "modell_veraltet",
                    "Dieses Modell ist nicht mehr aktuell. Bitte berechne es neu.",
                )
            })
    }

    pub fn schluessel(&self, a: Anbieter, adresse: &str) -> Ergebnis<Option<String>> {
        match eintrag(a, adresse)?.get_password() {
            Ok(s) => Ok(Some(s)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(bundfehler(e)),
        }
    }

    pub fn setze_schluessel(&self, a: Anbieter, adresse: &str, s: &str) -> Ergebnis<()> {
        let e = eintrag(a, adresse)?;
        if !s.is_empty() {
            return e.set_password(s).map_err(bundfehler);
        }
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(f) => Err(bundfehler(f)),
        }
    }
}

fn eintrag(a: Anbieter, adresse: &str) -> Ergebnis<keyring::Entry> {
    keyring::Entry::new("Halterwerk", &schluessel_name(a, adresse)?).map_err(bundfehler)
}

fn bundfehler(e: keyring::Error) -> Fehler {
    Fehler::neu("schluesselbund", "Der Schlüsselbund des Betriebssystems ist nicht verfügbar. Der API-Schlüssel wird aus Sicherheitsgründen nirgendwo sonst gespeichert.").mit(e)
}
