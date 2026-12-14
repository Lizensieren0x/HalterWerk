//! Findet und startet die OpenSCAD-Kommandozeile.

use crate::{Ergebnis, Fehler};
use serde::Serialize;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

pub const STANDARD_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_KONSOLE: usize = 256 * 1024;
const MAX_STL: u64 = 150 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OpenScad {
    pub pfad: PathBuf,
    pub version: String,
    /// Neuere Versionen haben den deutlich schnelleren Manifold-Kern.
    pub manifold: bool,
}

#[derive(Debug, Clone)]
pub struct RenderLauf {
    pub exit_code: Option<i32>,
    pub konsole: String,
    pub stl: Option<Vec<u8>>,
    pub dauer: Duration,
}

/// Ergebnis eines externen Prozesses.
pub struct ProzessLauf {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub dauer: Duration,
}

async fn lies_begrenzt(mut quelle: impl AsyncRead + Unpin) -> String {
    let mut puffer = [0u8; 8192];
    let mut aus = Vec::new();
    // Weiterlesen, auch wenn nichts mehr gespeichert wird: sonst blockiert der Prozess.
    while let Ok(n) = quelle.read(&mut puffer).await {
        if n == 0 {
            break;
        }
        let platz = MAX_KONSOLE.saturating_sub(aus.len());
        aus.extend_from_slice(&puffer[..n.min(platz)]);
    }
    String::from_utf8_lossy(&aus).into_owned()
}

/// Ein AppImage setzt Suchpfade auf seine eigenen Bibliotheken. Fremde Programme würden damit
/// abstürzen, deshalb bekommen sie die Umgebung ohne diese Einträge. `None` heißt: entfernen.
fn ohne_appdir(
    umgebung: impl Iterator<Item = (OsString, OsString)>,
    appdir: &str,
) -> Vec<(OsString, Option<String>)> {
    umgebung
        .filter_map(|(name, wert)| {
            let wert = wert.to_str()?;
            if !wert.contains(appdir) {
                return None;
            }
            let rest: Vec<&str> = wert
                .split(':')
                .filter(|t| !t.is_empty() && !t.starts_with(appdir))
                .collect();
            Some((name, (!rest.is_empty()).then(|| rest.join(":"))))
        })
        .collect()
}

/// Startet einen Prozess ohne Konsolenfenster, mit Zeitlimit und Abbruch.
pub async fn starte(
    mut befehl: Command,
    name: &str,
    timeout: Duration,
    abbruch: &CancellationToken,
) -> Ergebnis<ProzessLauf> {
    #[cfg(windows)]
    befehl.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    if cfg!(target_os = "linux") {
        if let Some(appdir) = std::env::var("APPDIR").ok().filter(|a| a.len() > 1) {
            for (name, wert) in ohne_appdir(std::env::vars_os(), &appdir) {
                match wert {
                    Some(w) => befehl.env(name, w),
                    None => befehl.env_remove(name),
                };
            }
        }
    }
    let beginn = Instant::now();
    let mut kind = befehl
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| {
            let m = match e.kind() {
                std::io::ErrorKind::PermissionDenied => {
                    format!("{name} darf nicht gestartet werden (fehlende Berechtigung).")
                }
                std::io::ErrorKind::NotFound => format!("{name} wurde nicht gefunden."),
                _ => format!("{name} konnte nicht gestartet werden."),
            };
            Fehler::neu("prozess_start", m).mit(e)
        })?;
    let (o, e) = (kind.stdout.take().unwrap(), kind.stderr.take().unwrap());
    let ausgang = tokio::select! {
        r = async { tokio::join!(lies_begrenzt(o), lies_begrenzt(e), kind.wait()) } => Ok(r),
        _ = tokio::time::sleep(timeout) => Err(Fehler::neu(
            "zeitlimit",
            format!(
                "{name} hat nach {} Sekunden kein Ergebnis geliefert und wurde beendet. Das Modell ist vermutlich zu komplex.",
                timeout.as_secs()
            ),
        )),
        _ = abbruch.cancelled() => Err(Fehler::abgebrochen()),
    };
    match ausgang {
        Ok((stdout, stderr, status)) => {
            let status = status.map_err(|e| {
                Fehler::neu("prozess", format!("{name} wurde unerwartet beendet.")).mit(e)
            })?;
            Ok(ProzessLauf {
                exit_code: status.code(),
                stdout,
                stderr,
                dauer: beginn.elapsed(),
            })
        }
        Err(f) => {
            let _ = kind.kill().await;
            Err(f)
        }
    }
}

/// Entfernt das Windows-Präfix `\\?\`, mit dem viele Programme nicht umgehen können.
pub fn ohne_unc(pfad: &Path) -> PathBuf {
    match pfad.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => pfad.to_path_buf(),
    }
}

/// Sucht ein Programm im PATH.
pub fn im_path(namen: &[&str]) -> Vec<PathBuf> {
    let Some(path) = std::env::var_os("PATH") else {
        return vec![];
    };
    std::env::split_paths(&path)
        .flat_map(|d| namen.iter().map(move |n| d.join(n)))
        .filter(|p| p.is_file())
        .collect()
}

fn kandidaten() -> Vec<PathBuf> {
    let mut liste = Vec::new();
    if cfg!(windows) {
        // openscad.exe statt openscad.com: Der Wrapper ließe bei Abbruch einen Kindprozess zurück.
        for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(basis) = std::env::var_os(var).map(PathBuf::from) {
                for ordner in ["OpenSCAD (Nightly)", "OpenSCAD", r"Programs\OpenSCAD"] {
                    liste.push(basis.join(ordner).join("openscad.exe"));
                }
            }
        }
        liste.extend(im_path(&["openscad.exe"]));
    } else {
        liste.extend(im_path(&["openscad-nightly", "openscad"]));
        for p in ["/usr/bin/openscad", "/usr/local/bin/openscad"] {
            liste.push(p.into());
        }
    }
    liste.retain(|p| p.is_file());
    liste
}

fn jahr(version: &str) -> u32 {
    version
        .split('.')
        .next()
        .and_then(|j| j.parse().ok())
        .unwrap_or(0)
}

/// Prüft eine Programmdatei, indem sie tatsächlich ausgeführt wird.
pub async fn pruefe_programm(pfad: &Path) -> Ergebnis<OpenScad> {
    let mut pfad = pfad.to_path_buf();
    if pfad
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("com"))
    {
        pfad.set_extension("exe");
    }
    if pfad.starts_with("/snap") {
        return Err(Fehler::neu(
            "openscad_snap",
            "Die Snap-Version von OpenSCAD kann nicht auf die Arbeitsdateien von Halterwerk zugreifen. Bitte installiere OpenSCAD über die Paketverwaltung oder als AppImage.",
        ));
    }
    if !pfad.is_file() {
        return Err(Fehler::neu(
            "openscad_fehlt",
            "Unter dem angegebenen Pfad liegt keine OpenSCAD-Programmdatei.",
        )
        .mit(pfad.display()));
    }
    let mut b = Command::new(&pfad);
    b.arg("--version");
    let lauf = starte(
        b,
        "OpenSCAD",
        Duration::from_secs(30),
        &CancellationToken::new(),
    )
    .await?;
    let text = format!("{}\n{}", lauf.stderr, lauf.stdout);
    let version = text
        .lines()
        .find_map(|z| z.trim().strip_prefix("OpenSCAD version "))
        .map(|v| v.trim().to_string())
        .ok_or_else(|| {
            Fehler::neu(
                "openscad_ungueltig",
                "Die gewählte Datei ist kein funktionierendes OpenSCAD.",
            )
            .mit(text.trim())
        })?;
    if jahr(&version) < 2021 {
        return Err(Fehler::neu(
            "openscad_alt",
            format!("OpenSCAD {version} ist zu alt. Benötigt wird mindestens 2021.01."),
        ));
    }
    Ok(OpenScad {
        manifold: jahr(&version) >= 2025,
        version,
        pfad,
    })
}

/// Findet OpenSCAD: zuerst den eingestellten Pfad, sonst die neueste gefundene Installation.
pub async fn finde(eingestellt: Option<&Path>) -> Ergebnis<OpenScad> {
    if let Some(p) = eingestellt.filter(|p| !p.as_os_str().is_empty()) {
        return pruefe_programm(p).await;
    }
    let mut beste: Option<OpenScad> = None;
    let mut grund = None;
    for k in kandidaten() {
        match pruefe_programm(&k).await {
            Ok(o) if beste.as_ref().is_none_or(|b| o.version > b.version) => beste = Some(o),
            Ok(_) => {}
            // Gefunden, aber unbrauchbar: Der Grund hilft mehr als „nicht gefunden“.
            Err(f) => grund = Some(f),
        }
    }
    beste.ok_or_else(|| {
        grund.unwrap_or_else(|| Fehler::neu(
            "openscad_fehlt",
            "OpenSCAD wurde nicht gefunden. Bitte installiere es von openscad.org oder trage in den Einstellungen den Pfad ein.",
        ))
    })
}

fn kopiere_ordner(von: &Path, nach: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(nach)?;
    for e in std::fs::read_dir(von)? {
        let e = e?;
        let ziel = nach.join(e.file_name());
        if e.file_type()?.is_dir() {
            kopiere_ordner(&e.path(), &ziel)?;
        } else {
            std::fs::copy(e.path(), ziel)?;
        }
    }
    Ok(())
}

impl OpenScad {
    /// Rendert Quelltext in einem eigenen temporären Ordner zu einer STL-Datei.
    pub async fn rendere(
        &self,
        code: &str,
        bibliotheken: &Path,
        timeout: Duration,
        abbruch: &CancellationToken,
    ) -> Ergebnis<RenderLauf> {
        let io = |e: std::io::Error| {
            Fehler::neu(
                "arbeitsordner",
                "Der temporäre Arbeitsordner kann nicht benutzt werden.",
            )
            .mit(e)
        };
        let ordner = tempfile::Builder::new()
            .prefix("halterwerk-")
            .tempdir()
            .map_err(io)?;
        tokio::fs::write(ordner.path().join("modell.scad"), code)
            .await
            .map_err(io)?;
        let mut bibliotheken = ohne_unc(bibliotheken);
        if cfg!(windows) && !bibliotheken.to_string_lossy().is_ascii() {
            // Aktuelle OpenSCAD-Snapshots stürzen bei Umlauten in OPENSCADPATH ab.
            // Eine Kopie im Arbeitsordner lässt sich ohne Umlaute relativ ansprechen.
            let (von, nach) = (bibliotheken, ordner.path().join("lib"));
            tokio::task::spawn_blocking(move || kopiere_ordner(&von, &nach))
                .await
                .map_err(std::io::Error::other)
                .and_then(|r| r)
                .map_err(io)?;
            bibliotheken = PathBuf::from("lib");
        }
        let mut b = Command::new(&self.pfad);
        // Relative Namen: So spielen Leerzeichen und Umlaute im Pfad keine Rolle.
        b.current_dir(ordner.path())
            .env("OPENSCADPATH", &bibliotheken);
        if self.manifold {
            b.arg("--backend=manifold");
        }
        b.args(["-o", "modell.stl", "modell.scad"]);
        let lauf = starte(b, "OpenSCAD", timeout, abbruch).await?;
        let ziel = ordner.path().join("modell.stl");
        let stl = match tokio::fs::metadata(&ziel).await {
            Ok(m) if m.len() > MAX_STL => {
                return Err(Fehler::neu(
                    "stl_zu_gross",
                    "Das erzeugte Modell ist zu groß (über 150 MB).",
                ));
            }
            Ok(_) => Some(tokio::fs::read(&ziel).await.map_err(io)?),
            Err(_) => None,
        };
        let konsole = format!("{}{}", lauf.stderr, lauf.stdout);
        Ok(RenderLauf {
            exit_code: lauf.exit_code,
            konsole,
            stl,
            dauer: lauf.dauer,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unc_praefix() {
        assert_eq!(ohne_unc(Path::new(r"\\?\C:\a b")), PathBuf::from(r"C:\a b"));
        assert_eq!(ohne_unc(Path::new("/usr/lib")), PathBuf::from("/usr/lib"));
    }

    #[test]
    fn appimage_umgebung_wird_nicht_vererbt() {
        let v = [
            ("LD_LIBRARY_PATH", "/tmp/.mount_x/usr/lib:/opt/eigene"),
            ("GTK_PATH", "/tmp/.mount_x/usr/lib/gtk-3.0"),
            ("PATH", "/usr/bin:/bin"),
        ];
        let r = ohne_appdir(v.iter().map(|(n, w)| (n.into(), w.into())), "/tmp/.mount_x");
        assert_eq!(
            r,
            [
                ("LD_LIBRARY_PATH".into(), Some("/opt/eigene".to_string())),
                ("GTK_PATH".into(), None)
            ]
        );
    }

    #[tokio::test]
    async fn snap_wird_erklaert() {
        let f = pruefe_programm(Path::new("/snap/bin/openscad"))
            .await
            .unwrap_err();
        assert_eq!(f.code, "openscad_snap");
    }

    #[test]
    fn versionsjahr() {
        assert_eq!(jahr("2021.01"), 2021);
        assert_eq!(jahr("2026.12.12"), 2026);
        assert_eq!(jahr("x"), 0);
    }

    #[tokio::test]
    async fn falscher_pfad_ist_fehler() {
        assert_eq!(
            finde(Some(Path::new("/gibt/es/nicht")))
                .await
                .unwrap_err()
                .code,
            "openscad_fehlt"
        );
    }
}
