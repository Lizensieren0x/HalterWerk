//! Läuft gegen einen echten KI-Dienst und wird deshalb nur auf Anforderung ausgeführt:
//!
//!   HALTERWERK_KI_ANBIETER  ollama | anthropic | openai_kompatibel
//!   HALTERWERK_KI_ADRESSE   z. B. http://127.0.0.1:11434
//!   HALTERWERK_KI_MODELL    z. B. qwen3:8b
//!   HALTERWERK_KI_KEY       nur für Dienste mit Schlüssel
//!
//!   cargo test -p halterwerk-core --test ki_echt -- --ignored --nocapture
//!
//! Geprüft wird nicht, wie gut die KI formuliert, sondern ob das Ergebnis zum Wunsch passt.

use halterwerk_core::konstruktion::Konstruktion;
use halterwerk_core::llm::{Anbieter, Klient, Nachricht, Rolle};
use halterwerk_core::module::Bibliothek;
use halterwerk_core::pipeline::{erzeuge, Auftrag, Resultat};
use halterwerk_core::pruefung::{Druckbett, Werkbank};
use halterwerk_core::{openscad, protokoll};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tokio_util::sync::CancellationToken;

enum Soll {
    /// Modul und Werte, die sich eindeutig aus dem Wunsch ergeben
    Modul(&'static str, &'static [(&'static str, f64)]),
    /// Wie Modul, dazu die Gesamtzahl der Schrauben über alle Teile
    MitSchrauben(&'static str, &'static [(&'static str, f64)], f64),
    /// Ein bestandenes Modell mit diesen Außenmaßen
    Masse([f64; 3]),
    Rueckfrage,
}

const FAELLE: [(&str, Soll); 5] = [
    (
        "Ich brauche eine Halterung für meine Steckdosenleiste unter meinem Schreibtisch. Sie ist 28 cm lang, 6 cm breit und 4 cm hoch. Die Halterung soll mit vier Schrauben befestigt werden.",
        Soll::MitSchrauben("u_halterung", &[("innen_breite", 60.0), ("innen_hoehe", 40.0)], 4.0),
    ),
    ("Ich möchte ein 22 mm dickes Rohr mit einer Schelle an der Wand festschrauben.", Soll::Modul("klemme", &[("durchmesser", 22.0)])),
    ("Ich brauche einen Winkel, ein Schenkel 60 mm, der andere 40 mm lang.", Soll::Modul("l_winkel", &[])),
    ("Ich brauche eine Halterung für meinen Router unter dem Tisch.", Soll::Rueckfrage),
    ("Ich brauche einen massiven Abstandsblock, genau 30 mm lang, 20 mm breit und 10 mm hoch, ohne Löcher.", Soll::Masse([30.0, 20.0, 10.0])),
];

fn bewerte(r: &Resultat, soll: &Soll) -> (bool, String) {
    match (r, soll) {
        (Resultat::Rueckfrage { fragen, nachricht }, s) => (
            matches!(s, Soll::Rueckfrage),
            format!("Rückfrage: {nachricht} {fragen:?}"),
        ),
        (Resultat::NichtMoeglich { nachricht }, _) => {
            (false, format!("Nicht möglich: {nachricht}"))
        }
        (Resultat::Gescheitert { runden, .. }, _) => {
            (false, format!("Ehrlich gescheitert: {runden:?}"))
        }
        (Resultat::Modell(m), s) => {
            let masse = m.pruefling.bericht.mesh.as_ref().unwrap().masse;
            let passt = match (s, &m.konstruktion) {
                (Soll::Modul(id, werte), Konstruktion::Modul { modul, werte: ist }) => {
                    let ist = serde_json::to_value(ist).unwrap();
                    modul == id && werte.iter().all(|(n, w)| ist[*n].as_f64() == Some(*w))
                }
                (
                    Soll::MitSchrauben(id, werte, gesamt),
                    Konstruktion::Modul { modul, werte: ist },
                ) => {
                    let ist = serde_json::to_value(ist).unwrap();
                    let je_seite = ist["schrauben_je_seite"].as_f64().unwrap_or(0.0);
                    modul == id
                        && werte.iter().all(|(n, w)| ist[*n].as_f64() == Some(*w))
                        && f64::from(m.stueckzahl) * 2.0 * je_seite == *gesamt
                }
                (Soll::Masse(soll), _) => {
                    let (mut a, mut b) = (masse, *soll);
                    a.sort_by(f64::total_cmp);
                    b.sort_by(f64::total_cmp);
                    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.1)
                }
                _ => false,
            };
            let k = serde_json::to_string(&m.konstruktion).unwrap();
            (
                passt,
                format!(
                    "Modell {masse:?}, {} Stück, Runden {:?}: {k}",
                    m.stueckzahl,
                    m.runden.iter().map(|r| &r.probleme).collect::<Vec<_>>()
                ),
            )
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "braucht einen echten KI-Dienst, siehe Kopf der Datei"]
async fn echte_ki() {
    let env = |n: &str| std::env::var(n).unwrap_or_default();
    let anbieter: Anbieter = serde_json::from_value(env("HALTERWERK_KI_ANBIETER").into())
        .expect("HALTERWERK_KI_ANBIETER setzen");
    let klient = Klient::neu(
        anbieter,
        &env("HALTERWERK_KI_ADRESSE"),
        &env("HALTERWERK_KI_MODELL"),
        Some(env("HALTERWERK_KI_KEY")),
    )
    .unwrap();
    let pfad = std::env::var_os("HALTERWERK_OPENSCAD").map(PathBuf::from);
    let o = openscad::finde(pfad.as_deref()).await.unwrap();
    let wurzel = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let b = Bibliothek::lade(&wurzel.join("scad-lib")).unwrap();
    let system = protokoll::systemtext(
        &std::fs::read_to_string(wurzel.join("prompts/system.md")).unwrap(),
        &b,
    );
    let w = Werkbank {
        openscad: &o,
        bibliothek: &b,
        bett: Druckbett::default(),
        abbruch: &CancellationToken::new(),
    };

    let mut richtig = 0;
    for (wunsch, soll) in &FAELLE {
        let verlauf = [Nachricht {
            rolle: Rolle::User,
            text: (*wunsch).into(),
        }];
        let start = Instant::now();
        let r = erzeuge(
            &Auftrag {
                klient: &klient,
                system: &system,
                verlauf: &verlauf,
                kontext: None,
            },
            &w,
            &|_| {},
        )
        .await;
        let (ok, text) = match &r {
            Ok(r) => bewerte(r, soll),
            Err(f) => (
                false,
                format!("Fehler {}: {} {:?}", f.code, f.meldung, f.details),
            ),
        };
        richtig += usize::from(ok);
        println!(
            "{} {:>4} s  {wunsch}\n     {text}",
            if ok { "PASST " } else { "FALSCH" },
            start.elapsed().as_secs()
        );
    }
    println!("{richtig} von {} Wünschen richtig umgesetzt", FAELLE.len());
    assert_eq!(richtig, FAELLE.len());
}

/// Fragt alle in der Oberfläche angebotenen Dienste mit ungültigem Schlüssel an.
/// Braucht Internet, aber keinen Zugang: cargo test ... --test ki_echt dienste -- --ignored
#[tokio::test]
#[ignore = "braucht Internet"]
async fn dienste_melden_falschen_schluessel_verstaendlich() {
    let quelle = include_str!("../../src/dienste.ts");
    let mut falsch = vec![];
    for adresse in quelle.split('"').filter(|t| t.starts_with("https://")) {
        let anbieter = if adresse.contains("anthropic") {
            Anbieter::Anthropic
        } else if adresse.contains("beispiel") {
            continue;
        } else {
            Anbieter::OpenaiKompatibel
        };
        let k = Klient::neu(anbieter, adresse, "test", Some("ungueltig-0000".into())).unwrap();
        let r = k.teste(&CancellationToken::new()).await;
        let text = match &r {
            Ok(()) => "angenommen?!".to_string(),
            Err(f) => format!("{} | {:?}", f.code, f.details),
        };
        println!("{adresse}: {text}");
        if !matches!(&r, Err(f) if f.code == "api_key_ungueltig") || text.contains("ungueltig-0000")
        {
            falsch.push(adresse);
        }
    }
    assert!(falsch.is_empty(), "{falsch:?}");
}
