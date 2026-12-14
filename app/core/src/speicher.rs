//! Kleine Hilfen für JSON-Dateien im Datenordner.

use crate::{Ergebnis, Fehler};
use serde::{de::DeserializeOwned, Serialize};
use std::io::Write;
use std::path::Path;

fn fehler(e: impl ToString) -> Fehler {
    Fehler::neu("speichern", "Die Datei konnte nicht gespeichert werden. Ist der Speicherplatz voll oder der Ordner schreibgeschützt?").mit(e)
}

/// Schreibt erst in eine temporäre Datei: Ein Absturz hinterlässt nie eine halbe Datei.
pub fn schreibe_atomar(pfad: &Path, daten: &[u8]) -> Ergebnis<()> {
    let ordner = pfad
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| fehler("kein Ordner angegeben"))?;
    std::fs::create_dir_all(ordner).map_err(fehler)?;
    let mut t = tempfile::NamedTempFile::new_in(ordner).map_err(fehler)?;
    t.write_all(daten).map_err(fehler)?;
    t.as_file().sync_all().map_err(fehler)?;
    t.persist(pfad).map_err(fehler)?;
    Ok(())
}

pub fn schreibe_json(pfad: &Path, wert: &impl Serialize) -> Ergebnis<()> {
    schreibe_atomar(pfad, &serde_json::to_vec_pretty(wert).map_err(fehler)?)
}

/// `None`, wenn die Datei nicht existiert. Beschädigte Dateien sind ein Fehler, kein leerer Wert.
pub fn lies_json<T: DeserializeOwned>(pfad: &Path) -> Ergebnis<Option<T>> {
    let name = pfad
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    match std::fs::read(pfad) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Fehler::neu(
            "lesen",
            format!("Die Datei {name} kann nicht gelesen werden."),
        )
        .mit(e)),
        Ok(d) => serde_json::from_slice(&d)
            .map(Some)
            .map_err(|e| Fehler::neu("lesen", format!("Die Datei {name} ist beschädigt.")).mit(e)),
    }
}
