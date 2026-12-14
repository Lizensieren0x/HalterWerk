//! Erzeugt den Ordner /examples neu: cargo run -p halterwerk-core --example beispiele
//! Jede Datei durchläuft dieselbe Prüfung wie in der App; ein Fehlschlag bricht ab.

use halterwerk_core::konstruktion::Konstruktion;
use halterwerk_core::module::Bibliothek;
use halterwerk_core::pruefung::{pruefe, Druckbett, Werkbank};
use halterwerk_core::{export, openscad};
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() {
    let wurzel = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let b = Bibliothek::lade(&wurzel.join("scad-lib")).expect("Modulbibliothek");
    let pfad = std::env::var_os("HALTERWERK_OPENSCAD").map(PathBuf::from);
    let o = openscad::finde(pfad.as_deref()).await.expect("OpenSCAD");
    let w = Werkbank {
        openscad: &o,
        bibliothek: &b,
        bett: Druckbett::default(),
        abbruch: &CancellationToken::new(),
    };
    for m in &b.module {
        let t = &m.testfaelle[0];
        let p = pruefe(
            &Konstruktion::Modul {
                modul: m.id.clone(),
                werte: t.werte.clone(),
            },
            &w,
            &|_| {},
        )
        .await
        .expect("Prüfung");
        assert!(p.bericht.bestanden, "{}: {:?}", m.id, p.bericht.stufen);
        let ziel = wurzel.join("examples").join(&m.id);
        std::fs::write(ziel.with_extension("scad"), &p.bericht.code).expect("Code schreiben");
        export::exportiere_stl(&ziel.with_extension("stl"), p.stl.as_deref().expect("STL"))
            .expect("STL schreiben");
        println!("{}: {:?} mm", m.id, p.bericht.mesh.expect("Mesh").masse);
    }
}
