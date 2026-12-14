//! Startfehler sichtbar machen: Ohne Konsole würde die App sonst kommentarlos verschwinden.

use halterwerk_core::Fehler;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

pub fn zeige(app: &AppHandle, f: &Fehler) {
    eprintln!("Startfehler: {f}");
    let beenden = app.clone();
    app.dialog()
        .message(format!(
            "{f}\n\nBitte installiere Halterwerk neu. Deine Projekte bleiben dabei erhalten."
        ))
        .title("Halterwerk kann nicht starten")
        .kind(MessageDialogKind::Error)
        .show(move |_| beenden.exit(1));
}
