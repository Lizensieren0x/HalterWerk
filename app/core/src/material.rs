//! Filamenteigenschaften. Die Werte sind übliche Richtwerte; maßgeblich ist das Datenblatt.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Filament {
    pub id: &'static str,
    pub name: &'static str,
    pub dichte_g_cm3: f64,
    /// Bis hierhin bleibt ein belastetes Teil üblicherweise formstabil.
    pub dauer_c: f64,
    /// Ab hier erweicht der Kunststoff (Glasübergang).
    pub weich_c: f64,
    pub duese_c: u32,
    pub bett_c: u32,
    pub hinweis: &'static str,
}

pub const FILAMENTE: [Filament; 3] = [
    Filament {
        id: "pla",
        name: "PLA",
        dichte_g_cm3: 1.24,
        dauer_c: 45.0,
        weich_c: 58.0,
        duese_c: 210,
        bett_c: 60,
        hinweis: "Leicht zu drucken und steif. Im normalen Wohnraum gut geeignet, gibt unter Dauerlast aber langsam nach.",
    },
    Filament {
        id: "petg",
        name: "PETG",
        dichte_g_cm3: 1.27,
        dauer_c: 65.0,
        weich_c: 78.0,
        duese_c: 240,
        bett_c: 80,
        hinweis: "Zäh und wärmebeständiger als PLA. Guter Allrounder für Halterungen.",
    },
    Filament {
        id: "asa",
        name: "ASA",
        dichte_g_cm3: 1.07,
        dauer_c: 85.0,
        weich_c: 98.0,
        duese_c: 255,
        bett_c: 100,
        hinweis: "Wärme- und UV-beständig, auch für draußen. Braucht einen geschlossenen, gut belüfteten Drucker.",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Eignung {
    Geeignet,
    Grenzwertig,
    Ungeeignet,
}

#[derive(Debug, Clone, Serialize)]
pub struct Bewertung {
    pub filament: Filament,
    pub eignung: Eignung,
}

pub fn filament(id: &str) -> Option<&'static Filament> {
    FILAMENTE.iter().find(|f| f.id == id)
}

/// Bewertet alle Materialien für die höchste Temperatur, die am Bauteil auftritt.
pub fn bewerte(temperatur_c: f64) -> Vec<Bewertung> {
    FILAMENTE
        .iter()
        .map(|f| Bewertung {
            filament: *f,
            eignung: if temperatur_c <= f.dauer_c {
                Eignung::Geeignet
            } else if temperatur_c < f.weich_c {
                Eignung::Grenzwertig
            } else {
                Eignung::Ungeeignet
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pla_wird_nach_temperatur_bewertet() {
        let e = |t| bewerte(t).iter().map(|b| b.eignung).collect::<Vec<_>>();
        use Eignung::*;
        assert_eq!(e(25.0), [Geeignet, Geeignet, Geeignet]);
        assert_eq!(e(50.0), [Grenzwertig, Geeignet, Geeignet]);
        assert_eq!(e(70.0), [Ungeeignet, Grenzwertig, Geeignet]);
        assert_eq!(e(120.0), [Ungeeignet, Ungeeignet, Ungeeignet]);
    }
}
