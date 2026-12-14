//! Integrationstests mit einem echten OpenSCAD. Ohne Installation schlagen sie fehl,
//! statt stillschweigend übersprungen zu werden.
//! Anderes OpenSCAD testen: Umgebungsvariable HALTERWERK_OPENSCAD setzen.

use halterwerk_core::customizer::{Wert, Werte};
use halterwerk_core::konstruktion::Konstruktion;
use halterwerk_core::module::Bibliothek;
use halterwerk_core::openscad::{self, OpenScad};
use halterwerk_core::pruefung::{pruefe, Druckbett, Pruefling, Status, Werkbank};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

fn wurzel() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scad-lib")
}

async fn programm() -> OpenScad {
    let pfad = std::env::var_os("HALTERWERK_OPENSCAD").map(PathBuf::from);
    openscad::finde(pfad.as_deref())
        .await
        .expect("OpenSCAD wird für diese Tests benötigt")
}

async fn teste(k: &Konstruktion) -> Pruefling {
    let (o, b) = (programm().await, Bibliothek::lade(&wurzel()).unwrap());
    let w = Werkbank {
        openscad: &o,
        bibliothek: &b,
        bett: Druckbett {
            x: 400.0,
            y: 400.0,
            z: 260.0,
        },
        abbruch: &CancellationToken::new(),
    };
    pruefe(k, &w, &|_| {}).await.unwrap()
}

fn code(c: &str) -> Konstruktion {
    Konstruktion::Code { code: c.into() }
}

fn modul(id: &str, werte: Werte) -> Konstruktion {
    Konstruktion::Modul {
        modul: id.into(),
        werte,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn alle_modultestfaelle_bestehen() {
    let b = Bibliothek::lade(&wurzel()).unwrap();
    assert!(b.module.len() >= 5);
    for m in &b.module {
        assert!(!m.testfaelle.is_empty(), "{} hat keinen Testfall", m.id);
        for p in &m.parameter {
            if !matches!(p.standard, Wert::Schalter(_)) {
                assert!(
                    p.min.is_some() && p.max.is_some(),
                    "{}.{} ohne Grenzen",
                    m.id,
                    p.name
                );
            }
        }
        for t in &m.testfaelle {
            let p = teste(&modul(&m.id, t.werte.clone())).await;
            let name = format!("{} / {}", m.id, t.name);
            assert!(
                p.bericht.bestanden,
                "{name}: {:?}",
                p.bericht.fehler().collect::<Vec<_>>()
            );
            assert_eq!(p.bericht.status("plausibilitaet"), Status::Ok, "{name}");
            let mesh = p.bericht.mesh.unwrap();
            for k in 0..3 {
                assert!(
                    (mesh.masse[k] - t.masse[k]).abs() < 0.05,
                    "{name}: {:?} statt {:?}",
                    mesh.masse,
                    t.masse
                );
            }
            assert_eq!(mesh.durchbrueche, Some(t.durchbrueche), "{name}");
            assert_eq!(
                p.bericht.stufen[4].status,
                Status::Ok,
                "{name}: {:?}",
                p.bericht.stufen[4].details
            );
        }
    }
}

/// Der Gegenstand muss wirklich hineinpassen: Seine Schnittmenge mit der Halterung ist leer.
#[tokio::test(flavor = "multi_thread")]
async fn gegenstand_passt_in_die_halterung() {
    for (halter, gegenstand) in [
        (
            "u_halterung",
            "translate([-30, -40, -1]) cube([60, 40, 40]);",
        ),
        (
            "geraetehalterung",
            "translate([-50, -30, 3.01]) cube([100, 30, 80]);",
        ),
        (
            "klemme",
            "translate([0, -10, -1]) cylinder(d = 20, h = 30, $fn = 96);",
        ),
    ] {
        let p = teste(&code(&format!(
            "include <BOSL2/std.scad>\nuse <halterwerk/{halter}.scad>\nintersection() {{ {halter}(); {gegenstand} }}"
        )))
        .await;
        assert!(p.stl.is_none(), "{halter}: Gegenstand stößt an");
        assert!(
            p.bericht.konsole.contains("top level object is empty"),
            "{halter}: {}",
            p.bericht.konsole
        );
        // Gegenprobe: 2 mm verschoben muss es eine Kollision geben.
        let p = teste(&code(&format!(
            "include <BOSL2/std.scad>\nuse <halterwerk/{halter}.scad>\nintersection() {{ {halter}(); translate([2, 0, 0]) {gegenstand} }}"
        )))
        .await;
        assert!(p.stl.is_some(), "{halter}: Gegenprobe ohne Kollision");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn unsinnige_kombinationen_erklaeren_das_problem() {
    let p = teste(&modul(
        "u_halterung",
        Werte::from([("laschen_dicke".into(), Wert::Zahl(2.0))]),
    ))
    .await;
    assert!(!p.bericht.bestanden && p.stl.is_none());
    let f: Vec<_> = p.bericht.fehler().collect();
    assert!(
        f.iter()
            .any(|f| f.contains("zu dünn für den Senkkopf") && !f.contains("ERROR")),
        "{f:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn fehlerarten_werden_unterschieden() {
    let b = teste(&code("cube([10,10,10)")).await.bericht;
    assert_eq!(
        (b.status("syntax"), b.status("rendering")),
        (Status::Fehler, Status::NichtGeprueft)
    );

    let b = teste(&code("cube([10,10,10]); gibt_es_nicht();"))
        .await
        .bericht;
    assert_eq!(
        (b.status("syntax"), b.status("rendering"), b.bestanden),
        (Status::Ok, Status::Fehler, false)
    );

    let b = teste(&code("cube(0);")).await.bericht;
    assert_eq!(
        (b.status("rendering"), b.bestanden),
        (Status::Fehler, false)
    );

    let b = teste(&code("cube(10); translate([30,0,0]) cube(10);"))
        .await
        .bericht;
    assert_eq!(
        (b.status("mesh"), b.status("plausibilitaet")),
        (Status::Ok, Status::Fehler)
    );

    let b = teste(&code("echo(HW_ERWARTET=[10,10,12]); cube(10);"))
        .await
        .bericht;
    assert_eq!(
        (b.status("plausibilitaet"), b.bestanden),
        (Status::Fehler, false)
    );

    let b = teste(&code(
        "echo(HW_ERWARTET=[10,10,10]); echo(HW_DURCHBRUECHE=1); cube(10);",
    ))
    .await
    .bericht;
    assert_eq!(b.status("plausibilitaet"), Status::Fehler);

    // Zwei Würfel teilen nur eine Kante: rendert, ist aber nicht druckbar.
    let b = teste(&code("cube(10); translate([10,10,0]) cube(10);"))
        .await
        .bericht;
    assert!(!b.bestanden, "{:?}", b.stufen);

    let b = teste(&code(
        "echo(HW_ERWARTET=[40,40,22]); cube([5,40,20]); translate([0,0,20]) cube([40,40,2]);",
    ))
    .await
    .bericht;
    assert!(b.bestanden, "{:?}", b.stufen);
    assert_eq!(b.status("druckbarkeit"), Status::Warnung);
}

#[tokio::test(flavor = "multi_thread")]
async fn zeitlimit_und_abbruch_beenden_den_prozess() {
    let o = programm().await;
    let endlos = "function f(n) = n <= 0 ? 0 : f(n - 1); for (i = [0:9000], j = [0:9000], k = [0:9000]) echo(f(5000)); cube(1);";
    let t = Instant::now();
    let e = o
        .rendere(
            endlos,
            &wurzel(),
            Duration::from_secs(2),
            &CancellationToken::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(e.code, "zeitlimit");
    assert!(t.elapsed() < Duration::from_secs(10));

    let a = CancellationToken::new();
    let (a2, t) = (a.clone(), Instant::now());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        a2.cancel();
    });
    let e = o
        .rendere(endlos, &wurzel(), Duration::from_secs(60), &a)
        .await
        .unwrap_err();
    assert_eq!(e.code, "abgebrochen");
    assert!(t.elapsed() < Duration::from_secs(10));
}

/// Installationspfade wie C:\Users\Jörg Müller\... müssen funktionieren.
#[tokio::test(flavor = "multi_thread")]
async fn bibliothek_in_pfad_mit_leerzeichen_und_umlauten() {
    let t = tempfile::tempdir().unwrap();
    let ziel = t.path().join("Jörg Müller ß");
    for d in ["BOSL2", "halterwerk"] {
        std::fs::create_dir_all(ziel.join(d)).unwrap();
        for e in std::fs::read_dir(wurzel().join(d)).unwrap() {
            let e = e.unwrap();
            std::fs::copy(e.path(), ziel.join(d).join(e.file_name())).unwrap();
        }
    }
    let (o, b) = (programm().await, Bibliothek::lade(&ziel).unwrap());
    let w = Werkbank {
        openscad: &o,
        bibliothek: &b,
        bett: Druckbett::default(),
        abbruch: &CancellationToken::new(),
    };
    let p = pruefe(&modul("klemme", Werte::new()), &w, &|_| {})
        .await
        .unwrap();
    assert!(
        p.bericht.bestanden,
        "{:?}\n{}",
        p.bericht.stufen, p.bericht.konsole
    );
}

/// Zufällige erlaubte Werte ergeben entweder ein einwandfreies Modell oder eine klare Erklärung,
/// aber nie kaputte Geometrie. Mehr Durchläufe: HALTERWERK_ZUFALL=50 (je Modul).
#[tokio::test(flavor = "multi_thread")]
async fn zufaellige_parameter_ergeben_nie_kaputte_modelle() {
    let n: usize = std::env::var("HALTERWERK_ZUFALL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let b = Bibliothek::lade(&wurzel()).unwrap();
    let mut saat = 20_261_214u64;
    let mut zufall = move || {
        saat = saat
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (saat >> 33) as f64 / (1u64 << 31) as f64
    };
    let (mut gut, mut erklaert, mut schlecht) = (0, 0, vec![]);
    for m in &b.module {
        for _ in 0..n {
            let werte: Werte = m
                .parameter
                .iter()
                .filter_map(|p| {
                    // Ein Teil bleibt beim Standard, sonst wären fast alle Kombinationen unsinnig.
                    if zufall() < 0.4 {
                        return None;
                    }
                    let w = match p.standard {
                        Wert::Schalter(_) => Wert::Schalter(zufall() < 0.5),
                        Wert::Zahl(s) => {
                            let (min, max, schritt) =
                                (p.min.unwrap(), p.max.unwrap(), p.schritt.unwrap());
                            let ziel = if zufall() < 0.15 {
                                max
                            } else {
                                (s * 2.5).clamp(min, max)
                            };
                            Wert::Zahl(
                                (((min + zufall() * (ziel - min)) / schritt).round()
                                    * schritt
                                    * 100.0)
                                    .round()
                                    / 100.0,
                            )
                        }
                    };
                    Some((p.name.clone(), w))
                })
                .collect();
            let p = teste(&modul(&m.id, werte.clone())).await.bericht;
            let f: Vec<String> = p.fehler().cloned().collect();
            if p.bestanden {
                gut += 1;
            } else if p.mesh.is_none()
                && f.iter().all(|f| {
                    !f.contains("ERROR") && !f.contains("WARNING") && !f.contains("Exit-Code")
                })
            {
                erklaert += 1;
            } else {
                schlecht.push(format!("{} {werte:?}: {f:?}", m.id));
            }
        }
    }
    println!(
        "einwandfrei: {gut}, erklärt: {erklaert}, schlecht: {}",
        schlecht.len()
    );
    assert!(schlecht.is_empty(), "{}", schlecht.join("\n"));
    assert!(gut > 0);
}
