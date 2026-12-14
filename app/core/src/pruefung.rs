//! Rendert eine Konstruktion und prüft das Ergebnis in klar getrennten Stufen.

use crate::konstruktion::Konstruktion;
use crate::mesh::{self, DruckInfo, MeshInfo};
use crate::module::Bibliothek;
use crate::openscad::{OpenScad, STANDARD_TIMEOUT};
use crate::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    Warnung,
    Fehler,
    NichtGeprueft,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stufe {
    pub id: &'static str,
    pub titel: &'static str,
    pub status: Status,
    pub details: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Pruefbericht {
    pub stufen: Vec<Stufe>,
    /// Wahr, wenn Syntax, Rendering, Mesh und Plausibilität ohne Fehler sind.
    pub bestanden: bool,
    pub mesh: Option<MeshInfo>,
    pub druck: Option<DruckInfo>,
    pub konsole: String,
    pub render_ms: u64,
    pub code: String,
}

pub struct Pruefling {
    pub bericht: Pruefbericht,
    /// Nur vorhanden, wenn OpenSCAD ein lesbares Mesh erzeugt hat.
    pub stl: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Druckbett {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Default for Druckbett {
    fn default() -> Self {
        Self {
            x: 220.0,
            y: 220.0,
            z: 220.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Schritt {
    Analyse,
    Konstruktion,
    Openscad,
    Pruefung,
    Korrektur,
}

pub struct Werkbank<'a> {
    pub openscad: &'a OpenScad,
    pub bibliothek: &'a Bibliothek,
    pub bett: Druckbett,
    pub abbruch: &'a CancellationToken,
}

const TITEL: [(&str, &str); 6] = [
    ("syntax", "Syntaxprüfung"),
    ("rendering", "Rendering"),
    ("mesh", "Mesh-Prüfung"),
    ("plausibilitaet", "Geometrische Plausibilität"),
    ("druckbarkeit", "Druckbarkeit (FDM)"),
    ("belastbarkeit", "Mechanische Belastbarkeit"),
];

impl Pruefbericht {
    fn neu(code: String) -> Self {
        let mut stufen: Vec<Stufe> = TITEL
            .map(|(id, titel)| Stufe {
                id,
                titel,
                status: Status::NichtGeprueft,
                details: vec![],
            })
            .into();
        stufen[5].details.push(
            "Nicht geprüft. Halterwerk berechnet keine Festigkeit. Teste die Halterung vorsichtig, bevor du ihr etwas Schweres oder Wertvolles anvertraust.".into(),
        );
        Self {
            stufen,
            bestanden: false,
            mesh: None,
            druck: None,
            konsole: String::new(),
            render_ms: 0,
            code,
        }
    }

    fn setze(&mut self, id: &str, status: Status, details: Vec<String>) {
        let s = self
            .stufen
            .iter_mut()
            .find(|s| s.id == id)
            .expect("bekannte Stufe");
        s.status = status;
        s.details = details;
    }

    pub fn status(&self, id: &str) -> Status {
        self.stufen
            .iter()
            .find(|s| s.id == id)
            .expect("bekannte Stufe")
            .status
    }

    pub fn fehler(&self) -> impl Iterator<Item = &String> {
        self.stufen
            .iter()
            .filter(|s| s.status == Status::Fehler)
            .flat_map(|s| &s.details)
    }

    /// Technischer Bericht für die automatische Korrektur durch die KI.
    pub fn fuer_ki(&self) -> String {
        let mut s = String::from("Prüfbericht des tatsächlichen Laufs:\n");
        for st in &self.stufen {
            s += &format!(
                "- {}: {:?}. {}\n",
                st.titel,
                st.status,
                st.details.join(" ")
            );
        }
        let wichtig: Vec<&str> = meldungen(&self.konsole).take(40).collect();
        if !wichtig.is_empty() {
            s += &format!("OpenSCAD-Ausgabe:\n{}\n", wichtig.join("\n"));
        }
        s
    }
}

fn meldungen(konsole: &str) -> impl Iterator<Item = &str> {
    konsole.lines().map(str::trim).filter(|z| {
        ["ERROR:", "WARNING:", "TRACE:"]
            .iter()
            .any(|p| z.starts_with(p))
            || z.contains("Parser error")
            || z.contains("top level object")
    })
}

fn ist_syntaxfehler(konsole: &str) -> bool {
    konsole.contains("Parser error")
        || konsole.contains("syntax error")
        || konsole.contains("Can't parse file")
}

/// Holt den Klartext aus `ERROR: Assertion '...' failed: "Text" in file ...`.
fn klartext(zeile: &str) -> Option<String> {
    let (text, _) = zeile.split_once("failed: \"")?.1.split_once('"')?;
    // Deutsches Dezimalkomma
    let z: Vec<char> = text.chars().collect();
    let ziffer = |i: Option<usize>| i.and_then(|i| z.get(i)).is_some_and(char::is_ascii_digit);
    Some(
        (0..z.len())
            .map(|i| {
                if z[i] == '.' && ziffer(i.checked_sub(1)) && ziffer(Some(i + 1)) {
                    ','
                } else {
                    z[i]
                }
            })
            .collect(),
    )
}

/// Meldungen für den Nutzer. Gibt es eine verständliche Erklärung, zählt nur diese:
/// Alles Weitere sind Folgefehler.
fn nutzertexte(konsole: &str) -> Vec<String> {
    let mut texte: Vec<String> = meldungen(konsole).filter_map(klartext).collect();
    if texte.is_empty() {
        texte = meldungen(konsole)
            .filter(|z| !z.starts_with("TRACE:"))
            .map(|z| {
                if z.contains("top level object is empty") {
                    "Das Modell ist leer.".into()
                } else {
                    z.to_string()
                }
            })
            .filter(|z| !z.contains("Top level object is a"))
            .collect();
    }
    texte.dedup();
    texte
}

fn echo<'a>(konsole: &'a str, name: &str) -> Option<&'a str> {
    let anfang = format!("ECHO: {name} = ");
    konsole
        .lines()
        .rev()
        .find_map(|z| z.trim().strip_prefix(anfang.as_str()))
}

fn erwartete_masse(konsole: &str) -> Option<[f64; 3]> {
    let t = echo(konsole, "HW_ERWARTET")?;
    let z: Vec<f64> = t
        .trim_matches(['[', ']'])
        .split(',')
        .map(|s| s.trim().parse())
        .collect::<Result<_, _>>()
        .ok()?;
    z.try_into().ok()
}

fn zahl(z: f64) -> String {
    format!("{:.1}", z).replace('.', ",")
}

/// Führt alle Prüfstufen tatsächlich aus. Fehler im Modell stehen im Bericht;
/// `Err` bedeutet, dass gar nicht geprüft werden konnte.
pub async fn pruefe(
    k: &Konstruktion,
    w: &Werkbank<'_>,
    melde: &(dyn Fn(Schritt) + Sync),
) -> Ergebnis<Pruefling> {
    let code = k.code(w.bibliothek)?;
    melde(Schritt::Openscad);
    let lauf = w
        .openscad
        .rendere(&code, &w.bibliothek.wurzel, STANDARD_TIMEOUT, w.abbruch)
        .await?;
    melde(Schritt::Pruefung);
    let bett = w.bett;
    // Die Mesh-Analyse ist rechenintensiv und soll die Oberfläche nicht blockieren.
    tokio::task::spawn_blocking(move || {
        let mut b = Pruefbericht::neu(code);
        b.render_ms = lauf.dauer.as_millis() as u64;
        b.konsole = lauf.konsole;
        let stl = werte_aus(&mut b, lauf.exit_code, lauf.stl, bett);
        Pruefling { bericht: b, stl }
    })
    .await
    .map_err(|e| Fehler::neu("intern", "Die Geometrieprüfung ist unerwartet abgestürzt.").mit(e))
}

fn werte_aus(
    b: &mut Pruefbericht,
    exit: Option<i32>,
    stl: Option<Vec<u8>>,
    bett: Druckbett,
) -> Option<Vec<u8>> {
    let mut texte = nutzertexte(&b.konsole);
    if ist_syntaxfehler(&b.konsole) {
        b.setze("syntax", Status::Fehler, texte);
        return None;
    }
    b.setze(
        "syntax",
        Status::Ok,
        vec!["Der OpenSCAD-Code ist gültig.".into()],
    );

    let stl = match stl {
        Some(s) if exit == Some(0) && !s.is_empty() => s,
        _ => {
            if texte.is_empty() {
                texte.push(format!(
                    "OpenSCAD hat kein Modell erzeugt (Exit-Code {}).",
                    exit.map_or("unbekannt".into(), |c| c.to_string())
                ));
            }
            b.setze("rendering", Status::Fehler, texte);
            return None;
        }
    };
    // Warnungen heißen fast immer: Teile des Modells wurden ignoriert.
    if texte.is_empty() {
        b.setze(
            "rendering",
            Status::Ok,
            vec![format!(
                "OpenSCAD hat das Modell in {} s berechnet.",
                zahl(b.render_ms as f64 / 1000.0)
            )],
        );
    } else {
        b.setze("rendering", Status::Fehler, texte);
    }

    let mesh = match mesh::lies_stl(&stl) {
        Ok(m) => m,
        Err(f) => {
            b.setze("mesh", Status::Fehler, vec![f.meldung]);
            return None;
        }
    };
    let info = mesh.analysiere();
    pruefe_mesh(b, &info);
    pruefe_plausibilitaet(b, &info);
    let druck = mesh.druck_info();
    pruefe_druck(b, &info, &druck, bett);
    b.mesh = Some(info);
    b.druck = Some(druck);
    b.bestanden = ["syntax", "rendering", "mesh", "plausibilitaet"]
        .iter()
        .all(|s| matches!(b.status(s), Status::Ok | Status::Warnung));
    Some(stl)
}

fn pruefe_mesh(b: &mut Pruefbericht, i: &MeshInfo) {
    let mut f = Vec::new();
    if !i.geschlossen {
        f.push(format!(
            "Das Mesh ist nicht geschlossen ({} offene Kanten).",
            i.offene_kanten
        ));
    }
    if i.mehrfach_kanten + i.nicht_manifold_punkte > 0 {
        f.push(format!(
            "Das Mesh ist nicht manifold: Flächen berühren sich nur an {} Kanten und {} Punkten.",
            i.mehrfach_kanten, i.nicht_manifold_punkte
        ));
    }
    if i.falsch_orientierte_kanten > 0 {
        f.push(format!(
            "{} Kanten sind falsch orientiert.",
            i.falsch_orientierte_kanten
        ));
    }
    if i.volumen_mm3 <= 0.0 {
        f.push("Das Modell hat kein Volumen.".into());
    }
    if !f.is_empty() {
        return b.setze("mesh", Status::Fehler, f);
    }
    let mut ok = vec![format!(
        "Geschlossen und manifold, {} Dreiecke, {} cm³.",
        i.dreiecke,
        zahl(i.volumen_mm3 / 1000.0)
    )];
    if i.entartete_dreiecke > 0 {
        ok.push(format!(
            "{} entartete Dreiecke ohne Fläche wurden ignoriert.",
            i.entartete_dreiecke
        ));
    }
    b.setze("mesh", Status::Ok, ok);
}

fn pruefe_plausibilitaet(b: &mut Pruefbericht, i: &MeshInfo) {
    let [x, y, z] = i.masse;
    let mut f = Vec::new();
    let mut w = Vec::new();
    if i.masse.iter().any(|m| *m < 0.8 || *m > 1000.0) {
        f.push(format!(
            "Unplausible Abmessungen: {} × {} × {} mm.",
            zahl(x),
            zahl(y),
            zahl(z)
        ));
    }
    if i.koerper != 1 {
        f.push(format!(
            "Das Modell besteht aus {} getrennten Teilen statt aus einem Stück.",
            i.koerper
        ));
    }
    if i.hohlraeume > 0 {
        w.push(format!(
            "Das Modell enthält {} eingeschlossene Hohlräume.",
            i.hohlraeume
        ));
    }
    match erwartete_masse(&b.konsole) {
        Some(e) if e.iter().zip(i.masse).any(|(a, b)| (a - b).abs() > 0.1) => f.push(format!(
            "Die gemessenen Abmessungen {} × {} × {} mm weichen von den geplanten {} × {} × {} mm ab.",
            zahl(x), zahl(y), zahl(z), zahl(e[0]), zahl(e[1]), zahl(e[2])
        )),
        Some(_) => {}
        None => w.push("Das Modell nennt keine Sollmaße (HW_ERWARTET). Bitte prüfe die Abmessungen selbst.".into()),
    }
    let soll = echo(&b.konsole, "HW_DURCHBRUECHE").and_then(|t| t.parse::<i64>().ok());
    if let (Some(soll), Some(ist)) = (soll, i.durchbrueche) {
        if soll != ist {
            f.push(format!(
                "Geplant sind {soll} durchgehende Öffnungen, gemessen wurden {ist}."
            ));
        }
    }
    let status = if !f.is_empty() {
        Status::Fehler
    } else if !w.is_empty() {
        Status::Warnung
    } else {
        Status::Ok
    };
    f.extend(w);
    f.push(format!(
        "Außenmaße: {} × {} × {} mm.",
        zahl(x),
        zahl(y),
        zahl(z)
    ));
    b.setze("plausibilitaet", status, f);
}

fn pruefe_druck(b: &mut Pruefbericht, i: &MeshInfo, d: &DruckInfo, bett: Druckbett) {
    let mut w = Vec::new();
    let [x, y, z] = i.masse;
    let passt = |a: f64, c: f64| a <= bett.x && c <= bett.y;
    if !(passt(x, y) || passt(y, x)) || z > bett.z {
        w.push(format!(
            "Das Teil ({} × {} × {} mm) passt so nicht in den eingestellten Bauraum von {} × {} × {} mm.",
            zahl(x), zahl(y), zahl(z), bett.x, bett.y, bett.z
        ));
    }
    if d.anteil_duenn > 0.005 {
        w.push(format!(
            "Stellenweise dünner als 1,2 mm (gemessen ab {} mm).",
            zahl(d.min_wand_mm.unwrap_or(0.0))
        ));
    }
    if d.groesster_ueberhang_mm2 > 60.0 {
        w.push(format!(
            "Überhang von {} mm² mit mehr als 45°: Hier sind vermutlich Stützstrukturen nötig.",
            zahl(d.groesster_ueberhang_mm2)
        ));
    }
    if d.auflageflaeche_mm2 < 50.0 {
        w.push(format!(
            "Nur {} mm² Auflage auf dem Druckbett. Ein Brim verbessert die Haftung.",
            zahl(d.auflageflaeche_mm2)
        ));
    }
    let status = if w.is_empty() {
        Status::Ok
    } else {
        Status::Warnung
    };
    if w.is_empty() {
        w.push(format!(
            "Passt auf das Druckbett, keine kritischen Überhänge, dünnste gemessene Wand {} mm.",
            zahl(d.min_wand_mm.unwrap_or(0.0))
        ));
    }
    w.push("Wandstärken sind Stichproben, keine vollständige Vermessung.".into());
    b.setze("druckbarkeit", status, w);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liest_echo_und_assert() {
        let k = "ECHO: HW_ERWARTET = [109, 44.5, 30]\nECHO: HW_DURCHBRUECHE = 2\n";
        assert_eq!(erwartete_masse(k), Some([109.0, 44.5, 30.0]));
        assert_eq!(echo(k, "HW_DURCHBRUECHE"), Some("2"));
        let k = "ERROR: Assertion '(a >= b)' failed: \"Nur 2.5 mm. Zu schmal.\" in file x.scad, line 3\nERROR: Current top level object is empty.";
        assert_eq!(nutzertexte(k), ["Nur 2,5 mm. Zu schmal."]);
        assert_eq!(
            nutzertexte("Current top level object is empty."),
            ["Das Modell ist leer."]
        );
        assert!(nutzertexte("   Top level object is a 3D object:").is_empty());
    }

    #[test]
    fn leere_stl_und_exitcode_fallen_durch() {
        for (exit, stl) in [
            (Some(0), None),
            (Some(0), Some(vec![])),
            (Some(1), Some(vec![1])),
            (None, None),
        ] {
            let mut b = Pruefbericht::neu("x".into());
            assert!(werte_aus(&mut b, exit, stl, Druckbett::default()).is_none());
            assert!(!b.bestanden);
            assert_eq!(b.status("rendering"), Status::Fehler);
        }
    }
}
