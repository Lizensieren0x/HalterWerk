# Mitmachen

## Einrichten

Benötigt werden Rust (stable), ein aktuelles Node.js 24 oder 26 und OpenSCAD. Unter Linux zusätzlich die [Systempakete von Tauri](https://tauri.app/start/prerequisites/) und `libdbus-1-dev`.

```
cd app
npm ci
npx tauri dev
```

## Prüfen

```
cargo fmt --all --check
cargo clippy --workspace --all-targets
cargo test -p halterwerk-core          # nutzt das echte OpenSCAD
cd app
npm test                               # Oberfläche mit ersetztem Backend
npx tauri build --debug --no-bundle
npm run e2e                            # steuert die echte App (nur Windows)
```

| Variable | Wirkung |
|---|---|
| `HALTERWERK_OPENSCAD` | OpenSCAD für die Kern-Tests |
| `HALTERWERK_PRUSASLICER` | PrusaSlicer für die Kern-Tests; ohne ihn wird dieser Test übersprungen |
| `HALTERWERK_ZUFALL` | Zufällige Parametersätze je Modul (Standard 3) |
| `HALTERWERK_DATENORDNER` | Anderer Datenordner für die App |
| `HALTERWERK_KI_*` | Test gegen eine echte KI, siehe `app/core/tests/ki_echt.rs` |

## Ein Modul hinzufügen

1. `scad-lib/halterwerk/<name>.scad` mit Customizer-Kopf anlegen. Jeder Parameter braucht einen Kommentar, Standardwert und `[min:schritt:max]`.
2. Unmögliche Kombinationen mit `assert` und einer verständlichen deutschen Meldung abfangen.
3. `HW_ERWARTET` und `HW_DURCHBRUECHE` ausgeben.
4. In `module.json` eintragen, mit mindestens einem Testfall samt Maßen und Durchbrüchen.
5. Mit `HALTERWERK_ZUFALL=50` testen und die Beispiele neu erzeugen: `cargo run -p halterwerk-core --example beispiele`.

## Release

1. Version in `Cargo.toml`, `app/package.json` und `app/src-tauri/tauri.conf.json` anpassen, `CHANGELOG.md` ergänzen.
2. Tag setzen und hochladen: `git tag v0.1.0` und `git push origin v0.1.0`.
3. GitHub testet, baut die Pakete für Windows und Linux, startet sie zur Probe und legt einen Entwurf mit Prüfsummen an.
4. Entwurf unter „Releases“ ansehen und veröffentlichen.

Lokal gebaute Programme nicht veröffentlichen: Der Compiler bettet Pfade des eigenen Rechners ein, samt Benutzernamen.

## Geräte

Mitgelieferte Geräte brauchen eine Herstellerquelle. Unbekannte Werte bleiben `null`.

## Grundregeln

- Keine vorgetäuschten Funktionen und keine erfundenen Werte. Was nicht geht, wird so benannt.
- Fehlermeldungen auf Deutsch, ohne Fachsprache, mit einem nächsten Schritt.
- Nach Änderungen an Abhängigkeiten in `app/` `node skripte/lizenzen.mjs` ausführen. Neue Abhängigkeiten müssen eine freizügige Lizenz haben (MIT, BSD, Apache-2.0 oder ähnlich), keine GPL.
- Halterwerk ist keine Open-Source-Software, siehe `LICENSE`. Wer einen Beitrag einreicht, erlaubt dem Projekt, ihn dauerhaft und kostenlos zu nutzen, zu ändern und unter der Lizenz des Projekts zu verbreiten.
