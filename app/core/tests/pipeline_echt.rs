//! Prüft HTTP-Anbindung und Korrekturschleife. Der KI-Dienst wird hier durch einen lokalen
//! HTTP-Server mit festen Antworten ersetzt; OpenSCAD und Geometrieprüfung laufen echt.

use halterwerk_core::konstruktion::Konstruktion;
use halterwerk_core::llm::{Anbieter, Klient, Nachricht, Rolle};
use halterwerk_core::module::Bibliothek;
use halterwerk_core::pipeline::{erzeuge, Auftrag, Resultat};
use halterwerk_core::pruefung::{Druckbett, Schritt, Werkbank};
use halterwerk_core::{openscad, protokoll};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

type Anfragen = Arc<Mutex<Vec<(String, Value)>>>;

/// Liefert der Reihe nach die vorgegebenen Antworten und merkt sich die Anfragen.
async fn server(antworten: Vec<(u16, Value)>) -> (String, Anfragen) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let anfragen: Anfragen = Default::default();
    let merken = anfragen.clone();
    tokio::spawn(async move {
        for (status, antwort) in antworten {
            let (mut s, _) = l.accept().await.unwrap();
            let mut daten = Vec::new();
            let (kopf, laenge) = loop {
                let mut p = [0u8; 4096];
                let n = s.read(&mut p).await.unwrap();
                daten.extend_from_slice(&p[..n]);
                if let Some(i) = daten.windows(4).position(|w| w == b"\r\n\r\n") {
                    let kopf = String::from_utf8_lossy(&daten[..i]).to_lowercase();
                    let l = kopf
                        .lines()
                        .find_map(|z| z.strip_prefix("content-length: ")?.parse::<usize>().ok())
                        .unwrap_or(0);
                    break (kopf, i + 4 + l);
                }
            };
            while daten.len() < laenge {
                let mut p = [0u8; 4096];
                let n = s.read(&mut p).await.unwrap();
                daten.extend_from_slice(&p[..n]);
            }
            let start = daten.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            merken.lock().unwrap().push((
                kopf,
                serde_json::from_slice(&daten[start..]).unwrap_or(Value::Null),
            ));
            let t = antwort.to_string();
            let r = format!("HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{t}", t.len());
            s.write_all(r.as_bytes()).await.unwrap();
            let _ = s.shutdown().await;
        }
    });
    (url, anfragen)
}

fn claude(inhalt: Value) -> (u16, Value) {
    (
        200,
        json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": inhalt.to_string() }] }),
    )
}

fn code(c: &str) -> Value {
    json!({ "aktion": "eigener_code", "nachricht": "Fertig.", "fragen": [], "modul": "", "parameter": [], "code": c, "stueckzahl": 1, "annahmen": [], "hinweise": [] })
}

fn leiste(laschen_dicke: f64) -> Value {
    json!({
        "aktion": "modul", "nachricht": "Zwei U-Halterungen.", "fragen": [], "modul": "u_halterung", "code": "", "stueckzahl": 2,
        "parameter": [
            { "name": "innen_breite", "wert": 60, "herkunft": "nutzer" },
            { "name": "innen_hoehe", "wert": 40, "herkunft": "nutzer" },
            { "name": "laschen_dicke", "wert": laschen_dicke, "herkunft": "annahme" },
            { "name": "senkung", "wert": 1, "herkunft": "annahme" }
        ],
        "annahmen": ["Schrauben mit 4 mm"], "hinweise": []
    })
}

const WUNSCH: &str = "Ich brauche eine Halterung für meine Steckdosenleiste unter meinem Schreibtisch. Sie ist 28 cm lang, 6 cm breit und 4 cm hoch. Die Halterung soll mit vier Schrauben befestigt werden.";

async fn lauf(
    antworten: Vec<(u16, Value)>,
) -> (
    halterwerk_core::Ergebnis<Resultat>,
    Vec<(String, Value)>,
    Vec<Schritt>,
) {
    let (url, anfragen) = server(antworten).await;
    let pfad = std::env::var_os("HALTERWERK_OPENSCAD").map(PathBuf::from);
    let o = openscad::finde(pfad.as_deref()).await.unwrap();
    let wurzel = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let b = Bibliothek::lade(&wurzel.join("scad-lib")).unwrap();
    let system = protokoll::systemtext(
        &std::fs::read_to_string(wurzel.join("prompts/system.md")).unwrap(),
        &b,
    );
    let klient = Klient::neu(
        Anbieter::Anthropic,
        &url,
        "claude-opus-5-5",
        Some("test-schluessel".into()),
    )
    .unwrap();
    let w = Werkbank {
        openscad: &o,
        bibliothek: &b,
        bett: Druckbett::default(),
        abbruch: &CancellationToken::new(),
    };
    let verlauf = [Nachricht {
        rolle: Rolle::User,
        text: WUNSCH.into(),
    }];
    let schritte = Mutex::new(vec![]);
    let r = erzeuge(
        &Auftrag {
            klient: &klient,
            system: &system,
            verlauf: &verlauf,
            kontext: None,
        },
        &w,
        &|s| schritte.lock().unwrap().push(s),
    )
    .await;
    let a = anfragen.lock().unwrap().clone();
    (r, a, schritte.into_inner().unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn steckdosenleiste_gelingt_im_ersten_versuch() {
    let (r, a, s) = lauf(vec![claude(leiste(5.0))]).await;
    let Resultat::Modell(m) = r.unwrap() else {
        panic!("kein Modell")
    };
    assert!(m.pruefling.bericht.bestanden && m.pruefling.stl.is_some());
    assert_eq!((m.stueckzahl, m.runden.len()), (2, 1));
    assert!(matches!(m.konstruktion, Konstruktion::Modul { .. }));
    assert_eq!(
        s,
        [
            Schritt::Analyse,
            Schritt::Konstruktion,
            Schritt::Openscad,
            Schritt::Pruefung
        ]
    );
    let (kopf, body) = &a[0];
    assert!(
        kopf.starts_with("post /v1/messages")
            && kopf.contains("x-api-key: test-schluessel")
            && kopf.contains("anthropic-version: 2026-10-21")
    );
    assert_eq!(body["output_config"]["format"]["type"], "json_schema");
    assert!(body["system"][0]["text"]
        .as_str()
        .unwrap()
        .contains("### u_halterung"));
}

#[tokio::test(flavor = "multi_thread")]
async fn korrigiert_mit_echtem_fehlerbericht() {
    // 2 mm Lasche ist zu dünn für den Senkkopf: Das meldet OpenSCAD tatsächlich per assert.
    let (r, a, s) = lauf(vec![claude(leiste(2.0)), claude(leiste(5.0))]).await;
    let Resultat::Modell(m) = r.unwrap() else {
        panic!("kein Modell")
    };
    assert_eq!(
        m.runden.iter().map(|r| r.bestanden).collect::<Vec<_>>(),
        [false, true]
    );
    assert!(s.contains(&Schritt::Korrektur));
    let n = a[1].1["messages"].as_array().unwrap();
    assert_eq!(n.len(), 3);
    assert!(
        n[2]["content"]
            .as_str()
            .unwrap()
            .contains("zu dünn für den Senkkopf"),
        "{}",
        n[2]["content"]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn gibt_nach_drei_korrekturen_ehrlich_auf() {
    let (r, a, _) = lauf(vec![
        claude(code("cube([1,2,3)")),
        claude(code("include <C:/geheim.scad>\ncube(5);")),
        (200, json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": "Hier ist dein Modell!" }] })),
        claude(code("cube(5);")),
        claude(leiste(5.0)), // darf nicht mehr abgeholt werden
    ])
    .await;
    let Resultat::Gescheitert {
        runden,
        probleme,
        letzter,
    } = r.unwrap()
    else {
        panic!("sollte scheitern")
    };
    assert_eq!((a.len(), runden.len()), (4, 4));
    assert!(runden
        .iter()
        .all(|r| !r.bestanden && !r.probleme.is_empty()));
    assert!(probleme[0].contains("geplanten Maße"));
    assert!(letzter.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn geratene_masse_werden_nachgefragt() {
    let mut l = leiste(5.0);
    l["parameter"][1]["wert"] = json!(45); // nie genannt, aber als „nutzer“ ausgegeben
    let (r, _, s) = lauf(vec![claude(l)]).await;
    assert!(
        matches!(r.unwrap(), Resultat::Rueckfrage { fragen, .. } if fragen.len() == 1 && fragen[0].contains("Höhe"))
    );
    assert!(!s.contains(&Schritt::Openscad));
}

#[tokio::test(flavor = "multi_thread")]
async fn dienstfehler_werden_verstaendlich() {
    for (status, code) in [
        (401, "api_key_ungueltig"),
        (404, "modell_unbekannt"),
        (429, "limit"),
        (529, "dienst_gestoert"),
        (302, "ki_anfrage"),
    ] {
        let (r, a, _) = lauf(vec![(status, json!({ "error": { "message": "grund" } }))]).await;
        let f = r.err().unwrap();
        assert_eq!((f.code.as_str(), a.len()), (code, 1));
        assert!(f.details.unwrap().contains("grund"));
    }
}

#[tokio::test]
async fn andere_anbieter() {
    let n = [Nachricht {
        rolle: Rolle::User,
        text: "Hallo".into(),
    }];
    let ab = CancellationToken::new();
    let (url, a) = server(vec![
        (
            200,
            json!({ "choices": [{ "finish_reason": "stop", "message": { "content": "{}" } }] }),
        ),
        (
            200,
            json!({ "data": [{ "id": "modell-a" }, { "id": "modell-b" }] }),
        ),
    ])
    .await;
    let k = Klient::neu(
        Anbieter::OpenaiKompatibel,
        &format!("{url}/v1/"),
        "m",
        Some("k".into()),
    )
    .unwrap();
    assert_eq!(
        k.frage("sys", &n, &protokoll::schema(), &ab).await.unwrap(),
        "{}"
    );
    assert_eq!(k.modelle().await.unwrap(), ["modell-a", "modell-b"]);
    {
        let a = a.lock().unwrap();
        assert!(
            a[0].0.starts_with("post /v1/chat/completions")
                && a[0].0.contains("authorization: bearer k")
        );
        assert_eq!(a[0].1["messages"][0]["role"], "system");
        assert!(a[1].0.starts_with("get /v1/models"));
    }

    let (url, a) = server(vec![(
        200,
        json!({ "done_reason": "stop", "message": { "content": "{}" } }),
    )])
    .await;
    let k = Klient::neu(Anbieter::Ollama, &url, "m", None).unwrap();
    assert_eq!(
        k.frage("sys", &n, &protokoll::schema(), &ab).await.unwrap(),
        "{}"
    );
    assert!(a.lock().unwrap()[0].0.starts_with("post /api/chat"));

    // Niemand hört zu
    let k = Klient::neu(Anbieter::Ollama, "http://127.0.0.1:9", "m", None).unwrap();
    assert_eq!(k.modelle().await.unwrap_err().code, "netzwerk");
}

#[tokio::test(flavor = "multi_thread")]
async fn modulwechsel_in_der_korrektur_wird_keine_rueckfrage() {
    // So geschehen mit einem echten kleinen Modell: Nach einem Fehler springt es zu einem
    // anderen Modul und rät dessen Maße.
    let mut falsch = leiste(5.0);
    falsch["modul"] = "lasche_mit_senkbohrung".into();
    falsch["parameter"] = json!([{ "name": "laenge", "wert": 24, "herkunft": "annahme" }]);
    let (r, a, _) = lauf(vec![
        claude(leiste(2.0)),
        claude(falsch),
        claude(leiste(5.0)),
    ])
    .await;
    let Resultat::Modell(m) = r.unwrap() else {
        panic!("kein Modell")
    };
    assert_eq!(m.runden.len(), 3);
    assert!(a[2].1["messages"]
        .to_string()
        .contains("Bleib bei dem Modul"));
}

#[tokio::test]
async fn dienste_ohne_json_schema_werden_unterstuetzt() {
    let nein = || {
        (
            400,
            json!({ "error": { "message": "response_format is not supported" } }),
        )
    };
    let ja = |t: &str| {
        (
            200,
            json!({ "choices": [{ "finish_reason": "stop", "message": { "content": t } }] }),
        )
    };
    let n = [Nachricht {
        rolle: Rolle::User,
        text: "Hallo".into(),
    }];
    let ab = CancellationToken::new();
    let (url, a) = server(vec![
        nein(),
        nein(),
        ja("<think>{kaputt</think>{\"bereit\":true}"),
        ja("{}"),
    ])
    .await;
    let k = Klient::neu(Anbieter::OpenaiKompatibel, &url, "m", Some("k".into())).unwrap();
    k.teste(&ab).await.unwrap();
    // Die zweite Anfrage beginnt gleich mit dem Format, das funktioniert hat.
    k.frage("sys", &n, &protokoll::schema(), &ab).await.unwrap();
    {
        let a = a.lock().unwrap();
        let formate: Vec<_> = a
            .iter()
            .map(|a| {
                a.1["response_format"]["type"]
                    .as_str()
                    .unwrap_or("-")
                    .to_string()
            })
            .collect();
        assert_eq!(formate, ["json_schema", "json_object", "-", "-"]);
        assert!(a[3].1["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("\"aktion\""));
    }
    // Liegt es nicht am Format, bleibt die erste Meldung sichtbar.
    let (url, _) = server(vec![
        (400, json!({ "error": "Modell gesperrt" })),
        nein(),
        nein(),
    ])
    .await;
    let k = Klient::neu(Anbieter::OpenaiKompatibel, &url, "m", Some("k".into())).unwrap();
    assert!(k
        .teste(&ab)
        .await
        .unwrap_err()
        .details
        .unwrap()
        .contains("Modell gesperrt"));
    // Ein falscher Schlüssel löst keine weiteren Versuche aus.
    let (url, a) = server(vec![(401, json!({})), ja("{}")]).await;
    let k = Klient::neu(Anbieter::OpenaiKompatibel, &url, "m", Some("k".into())).unwrap();
    assert_eq!(k.teste(&ab).await.unwrap_err().code, "api_key_ungueltig");
    assert_eq!(a.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn zu_grosse_teile_werden_einmal_nachgebessert() {
    // So geschehen mit einem echten kleinen Modell: eine 250 mm hohe Halterung für 220 mm Bauraum.
    let riesig = || {
        let mut r = leiste(5.0);
        r["parameter"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "name": "tiefe", "wert": 250, "herkunft": "annahme" }));
        claude(r)
    };
    let hoehe = |r: halterwerk_core::Ergebnis<Resultat>| {
        let Resultat::Modell(m) = r.unwrap() else {
            panic!("kein Modell")
        };
        (
            m.pruefling.bericht.mesh.as_ref().unwrap().masse[2],
            m.runden.len(),
        )
    };
    let (r, a, _) = lauf(vec![riesig(), claude(leiste(5.0))]).await;
    assert_eq!(hoehe(r), (30.0, 2));
    assert!(a[0].1["system"].to_string().contains("220 × 220 × 220 mm"));
    assert!(a[1].1["messages"].to_string().contains("passt so nicht"));
    // Bringt die Nachbesserung nichts, bleibt das gültige Modell mit seinem Hinweis.
    let (r, _, _) = lauf(vec![riesig(), riesig()]).await;
    assert_eq!(hoehe(r), (250.0, 2));
    let (r, _, _) = lauf(vec![riesig(), claude(leiste(2.0))]).await;
    assert_eq!(hoehe(r).0, 250.0);
}
