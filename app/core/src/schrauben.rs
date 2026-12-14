//! Empfehlung für Holzschrauben mit Senkkopf.
//!
//! Vorgehen und Richtwerte sind in docs/schraubenrechner.md beschrieben. Das Ergebnis ist
//! eine vorsichtige Orientierung und kein statischer Nachweis.

use crate::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Werkstoff {
    Spanplatte,
    Mdf,
    Sperrholz,
    Weichholz,
    Hartholz,
}

impl Werkstoff {
    /// (Ausziehfestigkeit in N/mm², Bohrfaktor bezogen auf den Nenndurchmesser)
    fn werte(self) -> (f64, f64) {
        match self {
            Self::Spanplatte => (5.0, 0.65),
            Self::Mdf => (6.0, 0.7),
            Self::Sperrholz => (8.0, 0.65),
            Self::Weichholz => (9.0, 0.6),
            Self::Hartholz => (12.0, 0.75),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Eingabe {
    pub plattendicke_mm: f64,
    pub werkstoff: Werkstoff,
    pub gewicht_kg: f64,
    /// Schrauben insgesamt
    pub anzahl: u32,
    /// Materialdicke der gedruckten Lasche
    pub laschendicke_mm: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Empfehlung {
    pub typ: String,
    pub durchmesser_mm: f64,
    pub laenge_mm: f64,
    pub anzahl: u32,
    pub bohrung_mm: f64,
    pub bohrtiefe_mm: f64,
    pub durchgangsloch_mm: f64,
    pub mindestabstand_mm: f64,
    pub randabstand_mm: f64,
    /// Wie weit die Schraube im Holz steckt
    pub einschraubtiefe_mm: f64,
    /// Was zwischen Schraubenspitze und Plattenoberseite übrig bleibt
    pub restdicke_mm: f64,
    /// Anteil der vorsichtig angesetzten Ausziehkraft
    pub auslastung: f64,
    pub hinweise: Vec<String>,
}

const DURCHMESSER: [f64; 6] = [3.0, 3.5, 4.0, 4.5, 5.0, 6.0];
const LAENGEN: [f64; 14] = [
    12.0, 13.0, 15.0, 16.0, 17.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 60.0, 70.0,
];
const SICHERHEIT: f64 = 10.0;

/// Längster handelsüblicher Schaft zu einem Durchmesser
fn max_laenge(d: f64) -> f64 {
    match d {
        d if d <= 3.0 => 40.0,
        d if d <= 3.5 => 50.0,
        _ => 70.0,
    }
}

fn min_laenge(d: f64) -> f64 {
    match d {
        d if d <= 3.5 => 12.0,
        d if d <= 4.5 => 15.0,
        d if d <= 5.0 => 20.0,
        _ => 30.0,
    }
}

pub fn empfehle(e: &Eingabe) -> Ergebnis<Empfehlung> {
    let f = |m: &str| Err(Fehler::neu("schrauben_eingabe", m));
    let in_bereich = |w: f64, a: f64, b: f64| w.is_finite() && (a..=b).contains(&w);
    if !in_bereich(e.plattendicke_mm, 5.0, 200.0) {
        return f("Die Plattendicke muss zwischen 5 und 200 mm liegen.");
    }
    if !in_bereich(e.laschendicke_mm, 1.5, 20.0) {
        return f("Die Dicke der Lasche muss zwischen 1,5 und 20 mm liegen.");
    }
    if !in_bereich(e.gewicht_kg, 0.01, 25.0) {
        return f("Der Rechner ist nur für Gewichte bis 25 kg gedacht. Schwerere Lasten gehören in fachkundige Hände.");
    }
    if !(1..=24).contains(&e.anzahl) {
        return f("Die Anzahl der Schrauben muss zwischen 1 und 24 liegen.");
    }
    let (festigkeit, bohrfaktor) = e.werkstoff.werte();
    // Abstand zur Plattenoberseite: verhindert Durchdringen und Beulen
    let reserve = (0.15 * e.plattendicke_mm).max(3.0);
    let max_gesamt = e.laschendicke_mm + e.plattendicke_mm - reserve;
    // Ungünstig angenommen: nur die Hälfte der Schrauben trägt
    let tragend = (f64::from(e.anzahl) / 2.0).max(1.0);
    let last = e.gewicht_kg * 9.81 / tragend;

    let mut beste: Option<Empfehlung> = None;
    for d in DURCHMESSER {
        // Ein Senkkopf von 2 x d braucht etwa d/2 Tiefe plus 1 mm Material darunter
        if d / 2.0 + 1.0 > e.laschendicke_mm {
            continue;
        }
        let passend = LAENGEN
            .iter()
            .rev()
            .find(|l| **l <= max_gesamt && **l >= min_laenge(d) && **l <= max_laenge(d));
        let Some(&laenge) = passend else { continue };
        let tiefe = laenge - e.laschendicke_mm;
        if tiefe < 2.5 * d {
            continue;
        }
        // Die Spitze (etwa 1 x d) trägt nicht mit
        let zulaessig = festigkeit * d * (tiefe - d) / SICHERHEIT;
        let k = Empfehlung {
            typ: "Holzschraube mit Senkkopf (90°), Vollgewinde".into(),
            durchmesser_mm: d,
            laenge_mm: laenge,
            anzahl: e.anzahl,
            bohrung_mm: (d * bohrfaktor * 2.0).round() / 2.0,
            bohrtiefe_mm: tiefe.floor(),
            durchgangsloch_mm: d + 0.5,
            mindestabstand_mm: (5.0 * d).ceil(),
            randabstand_mm: (5.0 * d).ceil(),
            einschraubtiefe_mm: tiefe,
            restdicke_mm: e.plattendicke_mm - tiefe,
            auslastung: last / zulaessig,
            hinweise: vec![],
        };
        // 4 mm ist die Standardgröße der Module; kleinere nur, wenn 4 mm nicht passt
        let reicht = k.auslastung <= 1.0;
        let besser = match &beste {
            None => true,
            Some(b) if b.auslastung > 1.0 => k.auslastung < b.auslastung,
            Some(b) => b.durchmesser_mm < 4.0 && d <= 4.0 && reicht,
        };
        if besser {
            beste = Some(k);
        }
    }
    let mut k = beste.ok_or_else(|| {
        Fehler::neu(
            "schrauben_keine",
            format!(
                "Keine Standardschraube passt: Sie darf höchstens {max_gesamt:.0} mm lang sein, sonst durchdringt sie die Platte, und hält dann nicht genug. Klebe die Halterung oder verwende Durchgangsschrauben mit Mutter."
            ),
        )
    })?;
    if k.restdicke_mm < reserve - 1e-9 {
        return Err(Fehler::neu(
            "intern",
            "Interne Prüfung fehlgeschlagen: Die Schraube würde die Platte durchdringen.",
        ));
    }
    if k.auslastung > 1.0 {
        k.hinweise.push("Die Schrauben reichen rechnerisch nicht aus. Verwende mehr Befestigungspunkte oder verringere das Gewicht.".into());
    }
    if k.einschraubtiefe_mm < 4.0 * k.durchmesser_mm {
        k.hinweise.push("Die Schraube steckt nur flach im Holz. Ziehe sie von Hand an, damit das Gewinde nicht ausreißt.".into());
    }
    if e.anzahl < 2 {
        k.hinweise
            .push("Eine einzelne Schraube sichert nicht gegen Verdrehen.".into());
    }
    if matches!(e.werkstoff, Werkstoff::Spanplatte | Werkstoff::Mdf) {
        k.hinweise.push("Span- und MDF-Platten halten Schrauben schlechter als Vollholz. Nicht wiederholt heraus- und hineindrehen.".into());
    }
    k.hinweise.push(format!(
        "Miss die Platte nach und markiere die Bohrtiefe von {:.0} mm am Bohrer.",
        k.bohrtiefe_mm
    ));
    k.hinweise.push("Eine passende Schraubenlänge allein garantiert keine sichere Befestigung. Auch Plattenzustand, Hebelwirkung und die gedruckte Halterung müssen halten.".into());
    Ok(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(platte: f64, w: Werkstoff, kg: f64, n: u32, lasche: f64) -> Eingabe {
        Eingabe {
            plattendicke_mm: platte,
            werkstoff: w,
            gewicht_kg: kg,
            anzahl: n,
            laschendicke_mm: lasche,
        }
    }

    #[test]
    fn typische_tischplatte() {
        let k = empfehle(&e(18.0, Werkstoff::Spanplatte, 1.0, 4, 5.0)).unwrap();
        assert_eq!((k.durchmesser_mm, k.laenge_mm), (4.0, 20.0));
        assert_eq!((k.einschraubtiefe_mm, k.restdicke_mm), (15.0, 3.0));
        assert!(k.auslastung < 1.0);
    }

    #[test]
    fn durchdringt_nie_die_platte() {
        let mut gefunden = 0;
        for w in [
            Werkstoff::Spanplatte,
            Werkstoff::Mdf,
            Werkstoff::Sperrholz,
            Werkstoff::Weichholz,
            Werkstoff::Hartholz,
        ] {
            for platte in 5..=80 {
                for lasche in [1.5, 2.0, 3.0, 4.0, 5.0, 8.0, 12.0, 20.0] {
                    for kg in [0.1, 2.0, 25.0] {
                        if let Ok(k) = empfehle(&e(platte as f64, w, kg, 4, lasche)) {
                            gefunden += 1;
                            assert!(k.laenge_mm <= lasche + platte as f64 - 3.0);
                            assert!(k.restdicke_mm >= 3.0 && k.bohrtiefe_mm <= platte as f64 - 3.0);
                            assert!(k.bohrung_mm < k.durchmesser_mm);
                        }
                    }
                }
            }
        }
        assert!(gefunden > 1000);
    }

    #[test]
    fn mehr_last_wird_ehrlich_gemeldet() {
        let k = empfehle(&e(16.0, Werkstoff::Spanplatte, 25.0, 2, 5.0)).unwrap();
        assert!(k.auslastung > 1.0 && k.hinweise[0].contains("reichen rechnerisch nicht"));
        assert_eq!(
            empfehle(&e(5.0, Werkstoff::Mdf, 1.0, 4, 5.0))
                .unwrap_err()
                .code,
            "schrauben_keine"
        );
        for x in [
            e(0.0, Werkstoff::Mdf, 1.0, 4, 5.0),
            e(18.0, Werkstoff::Mdf, 100.0, 4, 5.0),
            e(18.0, Werkstoff::Mdf, 1.0, 0, 5.0),
            e(f64::NAN, Werkstoff::Mdf, 1.0, 4, 5.0),
        ] {
            assert_eq!(empfehle(&x).unwrap_err().code, "schrauben_eingabe");
        }
    }
}
