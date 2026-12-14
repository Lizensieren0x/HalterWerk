//! STL-Export: schreibt ausschließlich ein tatsächlich geprüftes Mesh und kontrolliert die Datei.

use crate::speicher::schreibe_atomar;
use crate::{mesh, Ergebnis, Fehler};
use std::path::{Path, PathBuf};

/// Schreibt die STL und liest sie zur Kontrolle zurück. Liefert den endgültigen Pfad.
pub fn exportiere_stl(ziel: &Path, stl: &[u8]) -> Ergebnis<PathBuf> {
    if !mesh::lies_stl(stl)?.analysiere().manifold {
        return Err(Fehler::neu(
            "export",
            "Das Modell ist fehlerhaft und wird nicht exportiert.",
        ));
    }
    let mut ziel = ziel.to_path_buf();
    if !ziel
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("stl"))
    {
        ziel.as_mut_os_string().push(".stl");
    }
    schreibe_atomar(&ziel, stl)?;
    let zurueck = std::fs::read(&ziel).map_err(|e| {
        Fehler::neu("export", "Die exportierte Datei kann nicht gelesen werden.").mit(e)
    })?;
    if zurueck != stl {
        return Err(Fehler::neu(
            "export",
            "Die exportierte Datei stimmt nicht mit dem Modell überein.",
        ));
    }
    Ok(ziel)
}
