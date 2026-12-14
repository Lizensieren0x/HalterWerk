//! Vom Wunsch zum geprüften Modell: fragen, bauen, prüfen, mit echtem Fehlerbericht korrigieren.

use crate::konstruktion::Konstruktion;
use crate::llm::{Klient, Nachricht, Rolle};
use crate::protokoll::{self, Aktion, Auswertung};
use crate::pruefung::{pruefe, Pruefling, Schritt, Status, Werkbank};
use crate::{Ergebnis, Fehler};
use serde::Serialize;

pub const MAX_KORREKTUREN: usize = 3;

#[derive(Debug, Clone, Serialize)]
pub struct Runde {
    pub nummer: usize,
    pub bestanden: bool,
    pub probleme: Vec<String>,
}

pub enum Resultat {
    Rueckfrage {
        nachricht: String,
        fragen: Vec<String>,
    },
    NichtMoeglich {
        nachricht: String,
    },
    Modell(Box<Modell>),
    /// Auch nach allen Korrekturen nicht gelöst.
    Gescheitert {
        probleme: Vec<String>,
        runden: Vec<Runde>,
        letzter: Option<Box<(Konstruktion, Pruefling)>>,
    },
}

pub struct Modell {
    pub nachricht: String,
    pub konstruktion: Konstruktion,
    pub pruefling: Pruefling,
    pub stueckzahl: u32,
    pub annahmen: Vec<String>,
    pub hinweise: Vec<String>,
    pub runden: Vec<Runde>,
}

pub struct Auftrag<'a> {
    pub klient: &'a Klient,
    pub system: &'a str,
    /// Bisheriges Gespräch, die letzte Nachricht stammt vom Nutzer.
    pub verlauf: &'a [Nachricht],
    /// Belegte Angaben außerhalb des Gesprächs: Gerät aus der Bibliothek, aktuelle Konstruktion.
    pub kontext: Option<&'a str>,
}

pub async fn erzeuge(
    a: &Auftrag<'_>,
    w: &Werkbank<'_>,
    melde: &(dyn Fn(Schritt) + Sync),
) -> Ergebnis<Resultat> {
    let mut verlauf = a.verlauf.to_vec();
    let letzte = verlauf
        .last_mut()
        .filter(|n| n.rolle == Rolle::User && !n.text.trim().is_empty())
        .ok_or_else(|| Fehler::neu("eingabe", "Bitte beschreibe zuerst, was du brauchst."))?;
    if let Some(k) = a.kontext {
        letzte.text = format!("{k}\n\n{}", letzte.text);
    }
    // Nur was Nutzer und Bibliothek gesagt haben, gilt als belegt, nicht die Fragen der KI.
    let belegt: String = verlauf
        .iter()
        .filter(|n| n.rolle == Rolle::User)
        .map(|n| n.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let system = format!(
        "{}\n\n## Drucker\n\nEin Teil darf in Druckposition höchstens {} × {} × {} mm groß sein.",
        a.system, w.bett.x, w.bett.y, w.bett.z
    );
    let schema = protokoll::schema();
    // Bestandenes Modell mit Druckproblemen. Es bekommt genau eine Chance auf Besserung.
    let mut brauchbar: Option<Box<Modell>> = None;
    let mut runden = Vec::new();
    let mut letzter = None;

    for nummer in 0..=MAX_KORREKTUREN {
        melde(if nummer == 0 {
            Schritt::Analyse
        } else {
            Schritt::Korrektur
        });
        let text = a
            .klient
            .frage(&system, &verlauf, &schema, w.abbruch)
            .await?;
        if nummer == 0 {
            melde(Schritt::Konstruktion);
        }
        let (probleme, bericht) = match protokoll::lies(&text)
            .and_then(|k| Ok((protokoll::werte_aus(&k, w.bibliothek, &belegt)?, k)))
        {
            // Mitten in der Korrektur auf ein Modul zu wechseln, dessen Maße niemand genannt hat,
            // ist ein Fehler der KI. Die Person kann solche Fragen nicht sinnvoll beantworten.
            Ok((Auswertung::Fragen(_) | Auswertung::NichtMoeglich, _)) if brauchbar.is_some() => break,
            Ok((Auswertung::Fragen(fragen), k)) if nummer > 0 && k.aktion == Aktion::Modul => (
                vec![format!("Für das Modul {} fehlen belegte Maße.", k.modul)],
                format!(
                    "Für das Modul {} fehlen Angaben der Person: {}\nBleib bei dem Modul, das zum Wunsch passt, und ändere nur die Werte, die das Problem verursachen.",
                    k.modul,
                    fragen.join(" ")
                ),
            ),
            Ok((Auswertung::Fragen(fragen), k)) => {
                return Ok(Resultat::Rueckfrage {
                    // Bei geratenen Maßen beschreibt der KI-Text ein Modell, das gar nicht gebaut wurde.
                    nachricht: if k.aktion == Aktion::Rueckfrage {
                        k.nachricht
                    } else {
                        "Damit es passt, fehlen mir noch Maße.".into()
                    },
                    fragen,
                })
            }
            Ok((Auswertung::NichtMoeglich, k)) => {
                return Ok(Resultat::NichtMoeglich {
                    nachricht: k.nachricht,
                })
            }
            Ok((Auswertung::Bauen(konstruktion), k)) => {
                let p = pruefe(&konstruktion, w, melde).await?;
                let mut probleme: Vec<String> = p.bericht.fehler().cloned().collect();
                let mut bericht = p.bericht.fuer_ki();
                // Von der KI verlangen wir Sollmaße, sonst bliebe ihre Geometrie unkontrolliert.
                if p.bericht.bestanden && !p.bericht.konsole.contains("HW_ERWARTET") {
                    probleme.push("Das Modell gibt seine geplanten Maße nicht an.".into());
                    bericht += "Es fehlt echo(HW_ERWARTET = [x, y, z]) mit den aus den Parametern berechneten Außenmaßen.\n";
                }
                if probleme.is_empty() {
                    let druck: Vec<String> = p
                        .bericht
                        .stufen
                        .iter()
                        .filter(|s| s.id == "druckbarkeit" && s.status == Status::Warnung)
                        .flat_map(|s| s.details.clone())
                        .collect();
                    let nachbessern = !druck.is_empty() && brauchbar.is_none() && nummer < MAX_KORREKTUREN;
                    runden.push(Runde {
                        nummer,
                        bestanden: !nachbessern,
                        probleme: if nachbessern { druck.clone() } else { vec![] },
                    });
                    let m = Box::new(Modell {
                        nachricht: k.nachricht,
                        konstruktion,
                        pruefling: p,
                        stueckzahl: k.stueckzahl,
                        annahmen: k.annahmen,
                        hinweise: k.hinweise,
                        runden: runden.clone(),
                    });
                    if !nachbessern {
                        return Ok(Resultat::Modell(m));
                    }
                    brauchbar = Some(m);
                    verlauf.push(Nachricht {
                        rolle: Rolle::Assistant,
                        text,
                    });
                    verlauf.push(Nachricht {
                        rolle: Rolle::User,
                        text: format!("Das Modell ist gültig, lässt sich so aber schlecht drucken:\n- {}\nBitte verbessere das, ohne Maße der Person zu ändern, und antworte vollständig im vereinbarten Format.", druck.join("\n- ")),
                    });
                    continue;
                }
                if brauchbar.is_some() {
                    break;
                }
                letzter = Some(Box::new((konstruktion, p)));
                (probleme, bericht)
            }
            Err(_) if brauchbar.is_some() => break,
            Err(f) => (
                vec![f.meldung.clone()],
                format!("Deine Antwort konnte nicht verwendet werden: {f}"),
            ),
        };
        runden.push(Runde {
            nummer,
            bestanden: false,
            probleme,
        });
        verlauf.push(Nachricht {
            rolle: Rolle::Assistant,
            text,
        });
        verlauf.push(Nachricht { rolle: Rolle::User, text: format!("{bericht}\nBitte korrigiere die Ursache und antworte vollständig im vereinbarten Format.") });
    }
    if let Some(m) = brauchbar {
        return Ok(Resultat::Modell(m));
    }
    let probleme = runden
        .last()
        .map(|r| r.probleme.clone())
        .unwrap_or_default();
    Ok(Resultat::Gescheitert {
        probleme,
        runden,
        letzter,
    })
}
