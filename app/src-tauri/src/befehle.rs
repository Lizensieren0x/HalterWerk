//! Brücke zwischen Oberfläche und Kern. Hier steht keine Fachlogik.

use crate::zustand::{Einstellungen, GeprueftesModell, Zustand};
use halterwerk_core::customizer::{Parameter, Werte};
use halterwerk_core::geraete::Geraet;
use halterwerk_core::konstruktion::Konstruktion;
use halterwerk_core::llm::{self, Anbieter, Klient, Nachricht, Rolle};
use halterwerk_core::material::{self, Bewertung};
use halterwerk_core::module::Modul;
use halterwerk_core::openscad::{self, OpenScad};
use halterwerk_core::pipeline::{self, Auftrag, Resultat, Runde};
use halterwerk_core::projekte::{Beitrag, Projekt};
use halterwerk_core::protokoll;
use halterwerk_core::pruefung::{self, Pruefbericht, Pruefling, Schritt, Werkbank};
use halterwerk_core::schrauben::{self, Eingabe, Empfehlung};
use halterwerk_core::slicer::{self, Slicer, Verbrauch};
use halterwerk_core::{export, Ergebnis, Fehler};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, State};

type Z<'a> = State<'a, Zustand>;

/// Ergebnis der Programmsuche, so dass die Oberfläche Fehler direkt anzeigen kann.
#[derive(Serialize)]
pub struct Systemstatus {
    openscad: Result<OpenScad, Fehler>,
    slicer: Result<Slicer, Fehler>,
    api_key_vorhanden: Result<bool, Fehler>,
    /// Kann eine KI-Anfrage losgeschickt werden?
    ki_bereit: bool,
}

/// Ein geprüftes Modell. `nummer` gehört zum Mesh, das im Zustand liegt.
#[derive(Serialize)]
pub struct ModellAntwort {
    konstruktion: Konstruktion,
    parameter: Vec<Parameter>,
    bericht: Pruefbericht,
    /// Nummer des ladbaren Meshs, falls OpenSCAD eines erzeugt hat
    nummer: Option<u64>,
}

#[derive(Serialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum KiErgebnis {
    Rueckfrage {
        nachricht: String,
        fragen: Vec<String>,
    },
    NichtMoeglich {
        nachricht: String,
    },
    Modell {
        nachricht: String,
        stueckzahl: u32,
        annahmen: Vec<String>,
        hinweise: Vec<String>,
        runden: Vec<Runde>,
        modell: Box<ModellAntwort>,
    },
    Gescheitert {
        probleme: Vec<String>,
        runden: Vec<Runde>,
        modell: Option<Box<ModellAntwort>>,
    },
}

fn pfad(s: &str) -> Option<&Path> {
    Some(Path::new(s.trim())).filter(|p| !p.as_os_str().is_empty())
}

fn antwort(z: &Zustand, k: Konstruktion, p: Pruefling) -> Ergebnis<ModellAntwort> {
    let parameter = k.parameter(&z.bibliothek)?;
    let nummer = p.stl.map(|stl| {
        z.merke_modell(GeprueftesModell {
            nummer: 0,
            stl,
            bestanden: p.bericht.bestanden,
            mesh: p.bericht.mesh.clone(),
        })
    });
    Ok(ModellAntwort {
        konstruktion: k,
        parameter,
        bericht: p.bericht,
        nummer,
    })
}

#[tauri::command]
pub async fn system_status(z: Z<'_>) -> Ergebnis<Systemstatus> {
    let e = z.einstellungen();
    let schluessel = if e.anbieter == Anbieter::Ollama {
        Ok(false)
    } else {
        z.schluessel(e.anbieter, &e.ki_adresse).map(|s| s.is_some())
    };
    let ohne_schluessel = e.anbieter == Anbieter::Ollama
        || (e.anbieter == Anbieter::OpenaiKompatibel && llm::adresse_ist_lokal(&e.ki_adresse));
    Ok(Systemstatus {
        ki_bereit: !e.modell.trim().is_empty()
            && (ohne_schluessel || matches!(schluessel, Ok(true))),
        openscad: openscad::finde(pfad(&e.openscad_pfad)).await,
        slicer: slicer::finde(pfad(&e.slicer_pfad)).await,
        api_key_vorhanden: schluessel,
    })
}

#[tauri::command]
pub fn einstellungen_lesen(z: Z<'_>) -> Einstellungen {
    z.einstellungen()
}

#[tauri::command]
pub fn einstellungen_speichern(z: Z<'_>, neu: Einstellungen) -> Ergebnis<Einstellungen> {
    z.setze_einstellungen(neu)
}

/// Legt den Schlüssel im Schlüsselbund ab; leer löscht ihn. Er wird nie zurückgegeben.
#[tauri::command]
pub async fn api_key_speichern(
    z: Z<'_>,
    anbieter: Anbieter,
    adresse: String,
    schluessel: String,
) -> Ergebnis<()> {
    z.setze_schluessel(anbieter, &adresse, schluessel.trim())
}

fn klient(z: &Zustand) -> Ergebnis<Klient> {
    let e = z.einstellungen();
    let s = if e.anbieter == Anbieter::Ollama {
        None
    } else {
        z.schluessel(e.anbieter, &e.ki_adresse)?
    };
    Klient::neu(e.anbieter, &e.ki_adresse, &e.modell, s)
}

#[tauri::command]
pub async fn ki_modelle(z: Z<'_>) -> Ergebnis<Vec<String>> {
    klient(&z)?.modelle().await
}

/// Echte Testanfrage an das eingestellte Modell.
#[tauri::command]
pub async fn ki_testen(z: Z<'_>) -> Ergebnis<()> {
    klient(&z)?.teste(&z.neuer_vorgang()).await
}

#[tauri::command]
pub fn module_liste(z: Z<'_>) -> Vec<Modul> {
    z.bibliothek.module.clone()
}

fn melder(app: &AppHandle) -> impl Fn(Schritt) + Sync + '_ {
    // Nur Anzeige: Ein verlorenes Ereignis darf die Berechnung nicht abbrechen.
    move |s| drop(app.emit("schritt", s))
}

/// Ändert optional Werte, rendert und prüft.
#[tauri::command]
pub async fn modell_pruefen(
    app: AppHandle,
    z: Z<'_>,
    konstruktion: Konstruktion,
    werte: Werte,
) -> Ergebnis<ModellAntwort> {
    let e = z.einstellungen();
    let abbruch = z.neuer_vorgang();
    let k = konstruktion.mit_werten(&z.bibliothek, &werte)?;
    let o = openscad::finde(pfad(&e.openscad_pfad)).await?;
    let w = Werkbank {
        openscad: &o,
        bibliothek: &z.bibliothek,
        bett: e.druckbett,
        abbruch: &abbruch,
    };
    let p = pruefung::pruefe(&k, &w, &melder(&app)).await?;
    antwort(&z, k, p)
}

#[tauri::command]
pub async fn ki_erzeugen(
    app: AppHandle,
    z: Z<'_>,
    gespraech: Vec<Beitrag>,
    geraet_id: Option<String>,
    konstruktion: Option<Konstruktion>,
) -> Ergebnis<KiErgebnis> {
    let e = z.einstellungen();
    let abbruch = z.neuer_vorgang();
    let klient = klient(&z)?;
    // Vor der kostenpflichtigen Anfrage klären, ob überhaupt gerendert werden kann.
    let o = openscad::finde(pfad(&e.openscad_pfad)).await?;
    let mut kontext = Vec::new();
    if let Some(id) = geraet_id {
        kontext.push(format!(
            "Gerät aus der Bibliothek:\n{}",
            z.geraete.finde(&id)?.beschreibung()
        ));
    }
    if let Some(k) = &konstruktion {
        // Damit „mach sie breiter“ auch Änderungen kennt, die mit den Reglern gemacht wurden.
        kontext.push(format!(
            "Aktuelle Konstruktion, auf die sich Änderungswünsche beziehen:\n{}",
            serde_json::json!(k)
        ));
    }
    let kontext = (!kontext.is_empty()).then(|| kontext.join("\n\n"));
    let verlauf: Vec<Nachricht> = gespraech
        .into_iter()
        .map(|b| Nachricht {
            rolle: if b.von == "nutzer" {
                Rolle::User
            } else {
                Rolle::Assistant
            },
            text: b.text,
        })
        .collect();
    let w = Werkbank {
        openscad: &o,
        bibliothek: &z.bibliothek,
        bett: e.druckbett,
        abbruch: &abbruch,
    };
    let a = Auftrag {
        klient: &klient,
        system: &z.systemtext,
        verlauf: &verlauf,
        kontext: kontext.as_deref(),
    };
    Ok(match pipeline::erzeuge(&a, &w, &melder(&app)).await? {
        Resultat::Rueckfrage { nachricht, fragen } => KiErgebnis::Rueckfrage { nachricht, fragen },
        Resultat::NichtMoeglich { nachricht } => KiErgebnis::NichtMoeglich { nachricht },
        Resultat::Modell(m) => KiErgebnis::Modell {
            nachricht: m.nachricht,
            stueckzahl: m.stueckzahl,
            annahmen: m.annahmen,
            hinweise: m.hinweise,
            runden: m.runden,
            modell: Box::new(antwort(&z, m.konstruktion, m.pruefling)?),
        },
        Resultat::Gescheitert {
            probleme,
            runden,
            letzter,
        } => KiErgebnis::Gescheitert {
            probleme,
            runden,
            modell: letzter
                .map(|l| antwort(&z, l.0, l.1).map(Box::new))
                .transpose()?,
        },
    })
}

#[tauri::command]
pub fn abbrechen(z: Z<'_>) {
    z.brich_ab();
}

/// Rohdaten des tatsächlich erzeugten Meshs für die 3D-Vorschau.
#[tauri::command]
pub fn modell_stl(z: Z<'_>, nummer: u64) -> Ergebnis<tauri::ipc::Response> {
    z.modell(nummer)
        .map(|m| tauri::ipc::Response::new(m.stl.clone()))
}

#[tauri::command]
pub async fn stl_exportieren(z: Z<'_>, nummer: u64, ziel: PathBuf) -> Ergebnis<PathBuf> {
    let m = z.modell(nummer)?;
    if !m.bestanden {
        return Err(Fehler::neu(
            "export",
            "Dieses Modell hat die Prüfung nicht bestanden und kann nicht exportiert werden.",
        ));
    }
    export::exportiere_stl(&ziel, &m.stl)
}

#[tauri::command]
pub async fn verbrauch_berechnen(z: Z<'_>, nummer: u64, filament: String) -> Ergebnis<Verbrauch> {
    let e = z.einstellungen();
    let m = z.modell(nummer)?;
    if !m.bestanden {
        return Err(Fehler::neu(
            "slicer",
            "Das Modell hat die Prüfung nicht bestanden.",
        ));
    }
    let f = material::filament(&filament)
        .ok_or_else(|| Fehler::neu("filament", "Dieses Material ist nicht bekannt."))?;
    match slicer::finde(pfad(&e.slicer_pfad)).await {
        Ok(s) => {
            s.berechne(&m.stl, &e.druckprofil, f, e.druckbett, &Default::default())
                .await
        }
        // Ohne Slicer bleibt nur die gekennzeichnete Schätzung. Ein falsch eingestellter Pfad ist dagegen ein Fehler.
        Err(_) if e.slicer_pfad.trim().is_empty() => {
            let mesh = m
                .mesh
                .as_ref()
                .ok_or_else(|| Fehler::neu("slicer", "Zu diesem Modell fehlen die Messdaten."))?;
            slicer::schaetze(mesh, &e.druckprofil, f)
        }
        Err(f) => Err(f),
    }
}

#[tauri::command]
pub fn material_bewerten(temperatur_c: f64) -> Vec<Bewertung> {
    material::bewerte(temperatur_c)
}

#[tauri::command]
pub fn schrauben_empfehlen(eingabe: Eingabe) -> Ergebnis<Empfehlung> {
    schrauben::empfehle(&eingabe)
}

#[tauri::command]
pub fn geraete_liste(z: Z<'_>) -> Ergebnis<Vec<Geraet>> {
    z.geraete.alle()
}

#[tauri::command]
pub fn geraet_speichern(z: Z<'_>, geraet: Geraet) -> Ergebnis<Geraet> {
    z.geraete.speichere(geraet)
}

#[tauri::command]
pub fn geraet_loeschen(z: Z<'_>, id: String) -> Ergebnis<()> {
    z.geraete.loesche(&id)
}

#[derive(Serialize)]
pub struct Projektliste {
    projekte: Vec<Projekt>,
    beschaedigt: Vec<String>,
}

#[tauri::command]
pub fn projekte_liste(z: Z<'_>) -> Ergebnis<Projektliste> {
    z.projekte
        .liste()
        .map(|(projekte, beschaedigt)| Projektliste {
            projekte,
            beschaedigt,
        })
}

#[tauri::command]
pub fn projekt_speichern(z: Z<'_>, projekt: Projekt) -> Ergebnis<Projekt> {
    z.projekte.speichere(projekt)
}

#[tauri::command]
pub fn projekt_loeschen(z: Z<'_>, id: String) -> Ergebnis<()> {
    z.projekte.loesche(&id)
}

/// Systemanweisung einmal beim Start aus der mitgelieferten Vorlage bauen.
pub fn systemtext(ordner: &Path, b: &halterwerk_core::module::Bibliothek) -> Ergebnis<String> {
    let vorlage = std::fs::read_to_string(ordner.join("system.md")).map_err(|e| {
        Fehler::neu("vorlage", "Die KI-Anweisung fehlt in der Installation.").mit(e)
    })?;
    Ok(protokoll::systemtext(&vorlage, b))
}
