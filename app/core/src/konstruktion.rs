//! Eine Konstruktion ist entweder ein geprüftes Modul mit Werten oder eigener SCAD-Code.

use crate::customizer::{self, Parameter, Werte};
use crate::module::Bibliothek;
use crate::{filter, Ergebnis};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Konstruktion {
    Modul { modul: String, werte: Werte },
    Code { code: String },
}

impl Konstruktion {
    /// Vollständiger, gefilterter SCAD-Quelltext.
    pub fn code(&self, b: &Bibliothek) -> Ergebnis<String> {
        let code = match self {
            Self::Modul { modul, werte } => b.modul(modul)?.scad(werte)?,
            Self::Code { code } => code.clone(),
        };
        filter::pruefe(&code)?;
        Ok(code)
    }

    /// Veränderbare Parameter; `standard` enthält den aktuellen Wert.
    pub fn parameter(&self, b: &Bibliothek) -> Ergebnis<Vec<Parameter>> {
        match self {
            Self::Modul { modul, werte } => {
                let m = b.modul(modul)?;
                let werte = m.vervollstaendige(werte)?;
                Ok(m.parameter
                    .iter()
                    .cloned()
                    .map(|p| Parameter {
                        standard: werte[&p.name],
                        ..p
                    })
                    .collect())
            }
            Self::Code { code } => Ok(customizer::lies(code)),
        }
    }

    /// Neue Konstruktion mit geänderten Werten.
    pub fn mit_werten(&self, b: &Bibliothek, neu: &Werte) -> Ergebnis<Self> {
        match self {
            Self::Modul { modul, werte } => {
                let mut alle = werte.clone();
                alle.extend(neu.clone());
                Ok(Self::Modul {
                    modul: modul.clone(),
                    werte: b.modul(modul)?.vervollstaendige(&alle)?,
                })
            }
            Self::Code { code } => Ok(Self::Code {
                code: customizer::setze(code, neu)?,
            }),
        }
    }
}
