# Architektur

```
app/src           Oberfläche (React, Three.js). Keine Fachlogik, zeigt nur Ergebnisse des Backends.
app/src-tauri     Dünne Tauri-Schicht: Befehle, Einstellungen, Schlüsselbund.
app/core          Gesamte Logik, ohne Fenster testbar.
scad-lib          Eigene Module (halterwerk/) und BOSL2.
devices, prompts  Gerätedaten und Systemanweisung der KI.
```

## Weg vom Wunsch zum Modell

1. `pipeline.rs` fragt die KI. Die Antwort muss einem festen JSON-Schema entsprechen (`protokoll.rs`).
2. Pflichtmaße, die weder im Gespräch noch in den Gerätedaten vorkommen, gelten als geraten und werden zur Rückfrage.
3. Die KI wählt ein Modul mit Werten oder schreibt eigenen OpenSCAD-Code.
4. `filter.rs` prüft den Code: kein `import`, kein `surface`, Einbindungen nur aus `BOSL2/` und `halterwerk/`.
5. `openscad.rs` startet OpenSCAD in einem eigenen temporären Ordner, mit Zeitlimit (180 s) und Abbruch.
6. `pruefung.rs` bewertet das Ergebnis in getrennten Stufen.
7. Bei Fehlern geht der echte Fehlerbericht zurück an die KI, höchstens dreimal. Danach sieht die Person den ungelösten Fehler.

## Prüfstufen

| Stufe | Geprüft wird |
|---|---|
| Syntax | OpenSCAD meldet keinen Fehler im Code |
| Rendering | OpenSCAD hat ein Modell geliefert, alle `assert` sind erfüllt |
| Mesh | geschlossen, manifold, richtig orientiert, ein Körper |
| Plausibilität | Außenmaße und Zahl der Durchbrüche stimmen mit der Angabe des Modells überein |
| Druckbarkeit | Druckbett, Wandstärke, Überhänge, Auflagefläche |
| Belastbarkeit | immer „nicht geprüft“: Das kann die Software nicht nachweisen |

Die Module geben dafür `HW_ERWARTET = [x, y, z]` und `HW_DURCHBRUECHE = n` aus. Rust misst beides am fertigen Mesh nach.

## Parameter

Einzige Quelle für Namen, Beschreibung, Grenzen und Standardwerte ist der Customizer-Kopf der `.scad`-Datei. Oberfläche, KI-Anweisung und Prüfung lesen ihn. Dieselbe Datei funktioniert im Customizer von OpenSCAD.

## Sicherheit

- API-Schlüssel liegen nur im Schlüsselbund des Betriebssystems. Die Oberfläche kann sie setzen, aber nicht auslesen.
- Jeder Schlüssel ist fest an einen Server gebunden. Beim Wechsel des Dienstes wird er nicht weitergegeben.
- Schlüssel gehen nur an die eingestellte Adresse, nur über HTTPS (Ausnahme: der eigene Rechner), ohne Weiterleitungen.
- Der Codefilter ist eine Vorsichtsmaßnahme und keine Sandbox. OpenSCAD läuft mit den Rechten der angemeldeten Person.
