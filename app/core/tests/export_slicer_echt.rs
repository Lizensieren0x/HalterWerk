//! Export und Slicer mit echten Programmen. PrusaSlicer wird über HALTERWERK_PRUSASLICER
//! oder die üblichen Installationsorte gefunden. Er ist optional: Fehlt er, wird nur dieser eine
//! Test übersprungen. Ist die Variable gesetzt, muss er funktionieren.

use halterwerk_core::konstruktion::Konstruktion;
use halterwerk_core::material::filament;
use halterwerk_core::module::Bibliothek;
use halterwerk_core::pruefung::{pruefe, Druckbett, Pruefling, Werkbank};
use halterwerk_core::{export, mesh, openscad, slicer};
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;

async fn klemme() -> Pruefling {
    let pfad = std::env::var_os("HALTERWERK_OPENSCAD").map(PathBuf::from);
    let o = openscad::finde(pfad.as_deref()).await.unwrap();
    let b =
        Bibliothek::lade(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scad-lib")).unwrap();
    let w = Werkbank {
        openscad: &o,
        bibliothek: &b,
        bett: Druckbett::default(),
        abbruch: &CancellationToken::new(),
    };
    pruefe(
        &Konstruktion::Modul {
            modul: "klemme".into(),
            werte: Default::default(),
        },
        &w,
        &|_| {},
    )
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn export_schreibt_lesbare_stl() {
    let p = klemme().await;
    let d = tempfile::tempdir().unwrap();
    let ziel =
        export::exportiere_stl(&d.path().join("Größe 1.5"), p.stl.as_ref().unwrap()).unwrap();
    assert_eq!(ziel.file_name().unwrap(), "Größe 1.5.stl");
    let i = mesh::lies_stl(&std::fs::read(&ziel).unwrap())
        .unwrap()
        .analysiere();
    assert!(i.manifold && (i.volumen_mm3 - p.bericht.mesh.unwrap().volumen_mm3).abs() < 1e-6);
    // Überschreiben ist erlaubt, unbrauchbare Daten nicht
    export::exportiere_stl(&ziel, p.stl.as_ref().unwrap()).unwrap();
    assert!(export::exportiere_stl(&d.path().join("x.stl"), b"solid x\nendsolid x").is_err());
    assert!(!d.path().join("x.stl").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn prusaslicer_liefert_echte_werte() {
    let pfad = std::env::var_os("HALTERWERK_PRUSASLICER").map(PathBuf::from);
    let s = match slicer::finde(pfad.as_deref()).await {
        Ok(s) => s,
        Err(f) if pfad.is_none() && f.code == "slicer_fehlt" => {
            eprintln!("ÜBERSPRUNGEN: PrusaSlicer ist nicht installiert.");
            return;
        }
        Err(f) => panic!("{f}"),
    };
    let p = klemme().await;
    let (profil, petg, ab) = (
        slicer::Druckprofil::default(),
        filament("petg").unwrap(),
        CancellationToken::new(),
    );
    let stl = p.stl.as_ref().unwrap();
    let v = s
        .berechne(stl, &profil, petg, Druckbett::default(), &ab)
        .await
        .unwrap();
    println!("Slicer: {v:?}");
    assert!(v.aus_slicer && v.druckzeit_s > 60);
    // Plausibel gegenüber dem massiven Volumen
    let massiv = p.bericht.mesh.as_ref().unwrap().volumen_mm3 / 1000.0 * petg.dichte_g_cm3;
    assert!(
        v.gramm > 0.4 * massiv && v.gramm < 1.5 * massiv,
        "{} g gegen {massiv} g",
        v.gramm
    );
    assert!((v.kosten - v.gramm / 1000.0 * profil.preis_je_kg).abs() < 0.02);

    let grob = slicer::schaetze(p.bericht.mesh.as_ref().unwrap(), &profil, petg).unwrap();
    println!("Schätzung: {grob:?}");
    assert!(!grob.aus_slicer && grob.gramm / v.gramm > 0.5 && grob.gramm / v.gramm < 2.0);

    let winzig = Druckbett {
        x: 20.0,
        y: 20.0,
        z: 20.0,
    };
    assert_eq!(
        s.berechne(stl, &profil, petg, winzig, &ab)
            .await
            .unwrap_err()
            .code,
        "slicer"
    );
    let voll = slicer::Druckprofil {
        fuellung_prozent: 100,
        ..profil
    };
    assert!(
        s.berechne(stl, &voll, petg, Druckbett::default(), &ab)
            .await
            .unwrap()
            .gramm
            >= v.gramm
    );
}
