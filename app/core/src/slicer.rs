//! Druckzeit und Material: echter PrusaSlicer-Lauf oder klar gekennzeichnete Grobschätzung.

use crate::material::Filament;
use crate::mesh::MeshInfo;
use crate::openscad::{im_path, starte};
use crate::pruefung::Druckbett;
use crate::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize)]
pub struct Slicer {
    pub pfad: PathBuf,
    pub version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Druckprofil {
    pub schichthoehe_mm: f64,
    pub fuellung_prozent: u32,
    pub waende: u32,
    pub preis_je_kg: f64,
}

impl Default for Druckprofil {
    fn default() -> Self {
        Self {
            schichthoehe_mm: 0.2,
            fuellung_prozent: 30,
            waende: 4,
            preis_je_kg: 25.0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Verbrauch {
    /// Falsch heißt: grobe Schätzung aus dem Mesh, kein Slicer-Lauf.
    pub aus_slicer: bool,
    pub quelle: String,
    pub druckzeit_s: u64,
    pub gramm: f64,
    pub meter: f64,
    pub kosten: f64,
}

fn kandidaten() -> Vec<PathBuf> {
    let mut liste = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(b) = std::env::var_os(var).map(PathBuf::from) {
                liste.push(b.join(r"Prusa3D\PrusaSlicer\prusa-slicer-console.exe"));
                liste.push(b.join(r"PrusaSlicer\prusa-slicer-console.exe"));
            }
        }
        liste.extend(im_path(&["prusa-slicer-console.exe"]));
    } else {
        liste.extend(im_path(&["prusa-slicer", "PrusaSlicer"]));
        liste.push("/usr/bin/prusa-slicer".into());
    }
    liste.retain(|p| p.is_file());
    liste
}

async fn pruefe_programm(pfad: &Path) -> Ergebnis<Slicer> {
    let mut pfad = pfad.to_path_buf();
    // Die GUI-Variante schreibt unter Windows nichts auf die Konsole.
    if pfad
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("prusa-slicer.exe"))
    {
        pfad.set_file_name("prusa-slicer-console.exe");
    }
    if !pfad.is_file() {
        return Err(Fehler::neu(
            "slicer_fehlt",
            "Unter dem angegebenen Pfad liegt kein PrusaSlicer.",
        )
        .mit(pfad.display()));
    }
    let mut b = Command::new(&pfad);
    b.arg("--help");
    let l = starte(
        b,
        "PrusaSlicer",
        Duration::from_secs(30),
        &CancellationToken::new(),
    )
    .await?;
    let text = format!("{}\n{}", l.stdout, l.stderr);
    let version = text
        .lines()
        .find_map(|z| z.trim().strip_prefix("PrusaSlicer-"))
        .map(|v| v.split([' ', '+']).next().unwrap_or(v).to_string())
        .ok_or_else(|| {
            Fehler::neu(
                "slicer_ungueltig",
                "Die gewählte Datei ist kein funktionierender PrusaSlicer.",
            )
        })?;
    Ok(Slicer { pfad, version })
}

pub async fn finde(eingestellt: Option<&Path>) -> Ergebnis<Slicer> {
    if let Some(p) = eingestellt.filter(|p| !p.as_os_str().is_empty()) {
        return pruefe_programm(p).await;
    }
    for k in kandidaten() {
        if let Ok(s) = pruefe_programm(&k).await {
            return Ok(s);
        }
    }
    Err(Fehler::neu(
        "slicer_fehlt",
        "PrusaSlicer wurde nicht gefunden.",
    ))
}

fn pruefe_profil(p: &Druckprofil) -> Ergebnis<()> {
    let ok = (0.05..=0.3).contains(&p.schichthoehe_mm)
        && p.fuellung_prozent <= 100
        && (1..=20).contains(&p.waende)
        && (0.0..=10_000.0).contains(&p.preis_je_kg);
    if ok {
        Ok(())
    } else {
        Err(Fehler::neu("druckprofil", "Die Druckeinstellungen sind ungültig. Erlaubt sind Schichthöhen von 0,05 bis 0,3 mm, 0 bis 100 % Füllung und 1 bis 20 Wände."))
    }
}

fn konfiguration(p: &Druckprofil, f: &Filament, bett: Druckbett) -> String {
    [
        format!("bed_shape = 0x0,{0}x0,{0}x{1},0x{1}", bett.x, bett.y),
        format!("max_print_height = {}", bett.z),
        "nozzle_diameter = 0.4".into(),
        "filament_diameter = 1.75".into(),
        format!("layer_height = {}", p.schichthoehe_mm),
        "first_layer_height = 0.2".into(),
        format!("perimeters = {}", p.waende),
        format!("fill_density = {}%", p.fuellung_prozent),
        // Gitter ist auch bei 100 % Füllung nicht erlaubt, deshalb geradlinig
        format!(
            "fill_pattern = {}",
            if p.fuellung_prozent == 100 {
                "rectilinear"
            } else {
                "grid"
            }
        ),
        "top_solid_layers = 5".into(),
        "bottom_solid_layers = 4".into(),
        format!("filament_density = {}", f.dichte_g_cm3),
        format!("filament_cost = {}", p.preis_je_kg),
        format!("temperature = {}", f.duese_c),
        format!("first_layer_temperature = {}", f.duese_c),
        format!("bed_temperature = {}", f.bett_c),
        format!("first_layer_bed_temperature = {}", f.bett_c),
    ]
    .join("\n")
}

/// "1d 2h 3m 4s" in Sekunden
fn dauer(t: &str) -> Option<u64> {
    let mut s = 0;
    for teil in t.split_whitespace() {
        let (z, e) = teil.split_at(teil.len() - 1);
        s += z.parse::<u64>().ok()?
            * match e {
                "d" => 86400,
                "h" => 3600,
                "m" => 60,
                "s" => 1,
                _ => return None,
            };
    }
    (s > 0).then_some(s)
}

fn aus_gcode(gcode: &str, version: &str) -> Option<Verbrauch> {
    let wert = |name: &str| {
        gcode.lines().find_map(|z| {
            z.strip_prefix("; ")?
                .strip_prefix(name)?
                .trim_start()
                .strip_prefix('=')
                .map(str::trim)
        })
    };
    let zahl = |name: &str| wert(name)?.parse::<f64>().ok();
    Some(Verbrauch {
        aus_slicer: true,
        quelle: format!("PrusaSlicer {version}"),
        druckzeit_s: dauer(wert("estimated printing time (normal mode)")?)?,
        gramm: zahl("filament used [g]").filter(|g| *g > 0.0)?,
        meter: zahl("filament used [mm]").filter(|m| *m > 0.0)? / 1000.0,
        kosten: zahl("total filament cost").or(zahl("filament cost"))?,
    })
}

impl Slicer {
    pub async fn berechne(
        &self,
        stl: &[u8],
        p: &Druckprofil,
        f: &Filament,
        bett: Druckbett,
        abbruch: &CancellationToken,
    ) -> Ergebnis<Verbrauch> {
        pruefe_profil(p)?;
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
        std::fs::write(ordner.path().join("modell.stl"), stl).map_err(io)?;
        std::fs::write(ordner.path().join("profil.ini"), konfiguration(p, f, bett)).map_err(io)?;
        let mut b = Command::new(&self.pfad);
        b.current_dir(ordner.path())
            // Eigener Datenordner: fremde Profile des Nutzers bleiben unberührt.
            .args([
                "--datadir",
                "daten",
                "--load",
                "profil.ini",
                "--export-gcode",
                "--output",
                "modell.gcode",
                "modell.stl",
            ]);
        let l = starte(b, "PrusaSlicer", Duration::from_secs(300), abbruch).await?;
        let gcode = std::fs::read(ordner.path().join("modell.gcode")).unwrap_or_default();
        let details = || {
            format!(
                "{}\n{}",
                l.stderr.trim(),
                l.stdout
                    .lines()
                    .rev()
                    .take(5)
                    .collect::<Vec<_>>()
                    .join(" | ")
            )
        };
        if l.exit_code != Some(0) || gcode.is_empty() {
            return Err(Fehler::neu("slicer", "PrusaSlicer konnte das Modell nicht verarbeiten. Passt es auf das eingestellte Druckbett?").mit(details()));
        }
        aus_gcode(&String::from_utf8_lossy(&gcode), &self.version).ok_or_else(|| {
            Fehler::neu(
                "slicer",
                "PrusaSlicer hat keine Angaben zu Druckzeit und Material geliefert.",
            )
            .mit(details())
        })
    }
}

/// Grobe Schätzung aus tatsächlichem Volumen und tatsächlicher Oberfläche des Meshs.
pub fn schaetze(m: &MeshInfo, p: &Druckprofil, f: &Filament) -> Ergebnis<Verbrauch> {
    pruefe_profil(p)?;
    let huelle = (m.oberflaeche_mm2 * 0.45 * f64::from(p.waende)).min(m.volumen_mm3);
    let mm3 = huelle + (m.volumen_mm3 - huelle) * f64::from(p.fuellung_prozent) / 100.0;
    let gramm = mm3 / 1000.0 * f.dichte_g_cm3;
    Ok(Verbrauch {
        aus_slicer: false,
        quelle: "Grobschätzung aus dem Modellvolumen".into(),
        // Mittlerer Materialfluss üblicher Drucker, etwa 25 mm/s je 0,1 mm Schichthöhe und 0,45 mm Breite
        druckzeit_s: (mm3 / (p.schichthoehe_mm * 0.45 * 45.0)) as u64 + 300,
        gramm,
        meter: mm3 / (std::f64::consts::PI * 0.875 * 0.875) / 1000.0,
        kosten: gramm / 1000.0 * p.preis_je_kg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liest_gcode_angaben() {
        let g = "G1 X1\n; filament used [mm] = 5230.15\n; filament used [cm3] = 12.58\n; filament used [g] = 15.98\n; filament cost = 0.40\n; total filament used [g] = 15.98\n; total filament cost = 0.40\n; estimated printing time (normal mode) = 1h 2m 3s\n";
        let v = aus_gcode(g, "2.9.8").unwrap();
        assert_eq!((v.druckzeit_s, v.gramm, v.kosten), (3723, 15.98, 0.4));
        assert!((v.meter - 5.23015).abs() < 1e-9 && v.aus_slicer);
        assert!(aus_gcode("G1 X1\n", "x").is_none());
        assert_eq!(dauer("1d 1h"), Some(90000));
        assert_eq!(dauer("bald"), None);
    }
}
