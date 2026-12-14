# Teststand 0.1.0

Stand: 14.12.2026. Hier steht nur, was tatsächlich ausgeführt wurde.

## Windows 10 (x64), lokal

| Was | Ergebnis |
|---|---|
| Kern: Parameter, Codefilter, Mesh-Prüfung, Dateien, Rechner | 35 Tests bestanden |
| Module mit echtem OpenSCAD 2021.01 und Snapshot 2026.12.12 | alle Testfälle bestanden |
| 360 zufällige Parametersätze (Snapshot) | 206 einwandfrei, 154 mit Begründung abgelehnt, 0 kaputt |
| KI-Ablauf mit echtem OpenSCAD und vorgegebenen KI-Antworten | 9 Tests bestanden |
| STL-Export und PrusaSlicer 2.9.8 | bestanden |
| Oberfläche mit ersetztem Backend | 13 Tests bestanden |
| Echte App ferngesteuert, samt Schlüsselbund und Neustart | alle Schritte bestanden |
| Installer: installieren, starten, deinstallieren | bestanden, Pfad mit Leerzeichen und Umlaut |

Der native Speichern-Dialog wurde nicht automatisch bedient, nur der Befehl dahinter.

## KI-Dienste

| Dienst | Geprüft |
|---|---|
| Alle zwölf Online-Dienste der Auswahl | erreichbar, falscher Schlüssel wird erkannt und verständlich gemeldet |
| Alle zwölf Online-Dienste der Auswahl | **nicht getestet:** Konstruktion mit gültigem Schlüssel |
| Ollama 0.40.22 mit `qwen3:8b`, ohne Grafikkarte | siehe unten |

### Ollama mit `qwen3:8b`: 3 von 5 Wünschen richtig

Aufruf: `app/core/tests/ki_echt.rs`. Ein Durchlauf, die Ergebnisse können schwanken.

| Wunsch | Ergebnis | Dauer |
|---|---|---|
| Steckdosenleiste, vier Schrauben | **falsch:** Maße richtig, aber 8 statt 4 Schrauben und unnötig tief | 11 min |
| Schelle für 22-mm-Rohr | richtig | 4 min |
| Winkel 60 × 40 mm | richtig | 1 min |
| Router ohne Maße | richtig, fragt nach Breite und Höhe | 1 min |
| Abstandsblock 30 × 20 × 10 mm (braucht eigenen Code) | **gescheitert:** viermal ungültiger Code, Fehler wird offen gemeldet | 14 min |

Fazit: Für einfache Wünsche, zu denen eine Vorlage passt, brauchbar. Für eigene Konstruktionen ist dieses Modell zu schwach. Die Zeiten gelten ohne Grafikkarte.

## Nicht getestet

- **Linux:** Der Kern wurde für Linux übersetzt (`cargo check`, ohne Netzwerkteil), aber nicht ausgeführt. Oberfläche, Schlüsselbund, `.deb` und AppImage sind ungetestet.
- **Windows 11, andere Rechner, Bildschirmleser.**
- **GitHub-Abläufe:** `ci.yml` und `release.yml` waren bei Redaktionsschluss noch nie gelaufen. Sie sind für Windows Server 2022 und 2025 sowie Ubuntu 22.04 und 24.04 eingerichtet. Den aktuellen Stand zeigt der Reiter „Actions“.
- **Gedruckte Teile:** Passform und Haltbarkeit wurden nicht an echten Drucken geprüft.
