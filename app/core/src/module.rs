//! Geprüfte OpenSCAD-Modulbibliothek.

use crate::customizer::{self, Parameter, Wert, Werte};
use crate::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Testfall {
    pub name: String,
    pub werte: Werte,
    pub masse: [f64; 3],
    pub durchbrueche: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Modul {
    pub id: String,
    pub titel: String,
    pub kurz: String,
    pub eignung: String,
    pub druckhinweis: String,
    /// Maße, die niemals geraten werden dürfen.
    pub pflichtmasse: Vec<String>,
    pub testfaelle: Vec<Testfall>,
    /// Wird aus dem Kopf der SCAD-Datei gelesen.
    #[serde(skip_deserializing)]
    pub parameter: Vec<Parameter>,
}

#[derive(Debug, Clone)]
pub struct Bibliothek {
    /// Ordner, der BOSL2 und halterwerk enthält (OPENSCADPATH).
    pub wurzel: PathBuf,
    pub module: Vec<Modul>,
}

impl Bibliothek {
    pub fn lade(wurzel: &Path) -> Ergebnis<Self> {
        let fehler = |e: String| {
            Fehler::neu(
                "bibliothek",
                "Die mitgelieferte Modulbibliothek ist beschädigt.",
            )
            .mit(e)
        };
        let ordner = wurzel.join("halterwerk");
        let lies = |n: &str| {
            std::fs::read_to_string(ordner.join(n)).map_err(|e| fehler(format!("{n}: {e}")))
        };
        let mut module: Vec<Modul> = serde_json::from_str(&lies("module.json")?)
            .map_err(|e| fehler(format!("module.json: {e}")))?;
        for m in &mut module {
            m.parameter = customizer::lies(&lies(&format!("{}.scad", m.id))?);
            for p in &m.pflichtmasse {
                if !m.parameter.iter().any(|q| &q.name == p) {
                    return Err(fehler(format!("{}: Pflichtmaß {p} fehlt", m.id)));
                }
            }
        }
        if !wurzel.join("BOSL2").join("std.scad").is_file() {
            return Err(fehler("BOSL2 fehlt".into()));
        }
        Ok(Self {
            wurzel: wurzel.to_path_buf(),
            module,
        })
    }

    pub fn modul(&self, id: &str) -> Ergebnis<&Modul> {
        self.module.iter().find(|m| m.id == id).ok_or_else(|| {
            Fehler::neu(
                "modul_unbekannt",
                format!("Das Modul „{id}“ gibt es nicht."),
            )
        })
    }
}

impl Modul {
    /// Ergänzt Standardwerte und prüft alle Grenzen.
    pub fn vervollstaendige(&self, werte: &Werte) -> Ergebnis<Werte> {
        for name in werte.keys() {
            if !self.parameter.iter().any(|p| &p.name == name) {
                return Err(Fehler::neu(
                    "parameter_unbekannt",
                    format!("{} hat keinen Parameter „{name}“.", self.titel),
                ));
            }
        }
        self.parameter
            .iter()
            .map(|p| {
                let mut w = werte.get(&p.name).copied().unwrap_or(p.standard);
                // KI-Antworten liefern Schalter als 0/1
                if let (Wert::Schalter(_), Wert::Zahl(z)) = (p.standard, w) {
                    if z == 0.0 || z == 1.0 {
                        w = Wert::Schalter(z == 1.0);
                    }
                }
                customizer::pruefe_wert(p, &w).map(|_| (p.name.clone(), w))
            })
            .collect()
    }

    /// Erzeugt eine eigenständige, Customizer-fähige SCAD-Datei.
    pub fn scad(&self, werte: &Werte) -> Ergebnis<String> {
        let werte = self.vervollstaendige(werte)?;
        let mut s = format!(
            "// {} - erstellt mit Halterwerk. Alle Maße in mm.\n// BOSL2 muss hier stehen: Neue OpenSCAD-Versionen geben $-Variablen nicht durch „use“ weiter.\ninclude <BOSL2/std.scad>\nuse <halterwerk/{}.scad>\n",
            self.titel, self.id
        );
        let mut gruppe = "";
        for p in &self.parameter {
            if p.gruppe != gruppe {
                gruppe = &p.gruppe;
                s += &format!("\n/* [{gruppe}] */\n");
            }
            s += &format!(
                "// {}\n{} = {};",
                p.beschreibung,
                p.name,
                werte[&p.name].scad()
            );
            if let (Some(a), Some(b)) = (p.min, p.max) {
                s += &format!(" // [{a}:{}:{b}]", p.schritt.unwrap_or(1.0));
            }
            s.push('\n');
        }
        let argumente: Vec<String> = self
            .parameter
            .iter()
            .map(|p| format!("    {0} = {0}", p.name))
            .collect();
        s += &format!("\n{}(\n{}\n);\n", self.id, argumente.join(",\n"));
        Ok(s)
    }
}
