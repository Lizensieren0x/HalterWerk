#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod befehle;
mod fehlerfenster;
mod zustand;

use halterwerk_core::openscad::ohne_unc;
use halterwerk_core::{Ergebnis, Fehler};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, WebviewWindowBuilder};

fn lade(app: &AppHandle) -> Ergebnis<zustand::Zustand> {
    let fehler =
        |e: tauri::Error| Fehler::neu("ordner", "Ein Programmordner wurde nicht gefunden.").mit(e);
    let ressourcen = ohne_unc(&app.path().resource_dir().map_err(fehler)?);
    // Eigener Datenordner, zum Beispiel für den Betrieb vom USB-Stick oder für Tests
    let daten = match std::env::var_os("HALTERWERK_DATENORDNER") {
        Some(d) => PathBuf::from(d),
        None => app.path().app_data_dir().map_err(fehler)?,
    };
    zustand::Zustand::lade(&ressourcen, &daten)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            match lade(app.handle()) {
                Ok(z) => {
                    app.manage(z);
                    // Das Fenster entsteht erst, wenn alles geladen ist, auf das es zugreift.
                    let fenster = app.config().app.windows.first().expect("Fenster ist konfiguriert").clone();
                    let bau = WebviewWindowBuilder::from_config(app.handle(), &fenster)?;
                    // Fernsteuerung für tests/e2e. Nur in Debug-Builds, nie im ausgelieferten Programm.
                    #[cfg(all(windows, debug_assertions))]
                    let bau = match std::env::var("HALTERWERK_TESTPORT").ok().and_then(|p| p.parse::<u16>().ok()) {
                        Some(p) => bau.additional_browser_args(&format!(
                            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={p}"
                        )),
                        None => bau,
                    };
                    bau.build()?;
                }
                Err(f) => fehlerfenster::zeige(app.handle(), &f),
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            befehle::system_status,
            befehle::einstellungen_lesen,
            befehle::einstellungen_speichern,
            befehle::api_key_speichern,
            befehle::ki_modelle,
            befehle::ki_testen,
            befehle::module_liste,
            befehle::modell_pruefen,
            befehle::ki_erzeugen,
            befehle::abbrechen,
            befehle::modell_stl,
            befehle::stl_exportieren,
            befehle::verbrauch_berechnen,
            befehle::material_bewerten,
            befehle::schrauben_empfehlen,
            befehle::geraete_liste,
            befehle::geraet_speichern,
            befehle::geraet_loeschen,
            befehle::projekte_liste,
            befehle::projekt_speichern,
            befehle::projekt_loeschen,
        ])
        .run(tauri::generate_context!())
        .expect("Halterwerk konnte nicht gestartet werden");
}
