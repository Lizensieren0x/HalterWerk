# Halterwerk

Beschreibe in eigenen Worten, was du befestigen möchtest. Halterwerk konstruiert daraus eine Halterung, prüft sie und speichert sie als STL-Datei für den 3D-Drucker. CAD-Kenntnisse brauchst du nicht.

**Kostenlos, aber nur für private Nutzung**, siehe [Lizenz](#lizenz).

![Werkstatt mit Gespräch, Vorschau und Maßen](docs/bilder/werkstatt.png)

*Das Gespräch im Bild stammt aus dem automatischen Test, die KI-Antwort darin ist vorgegeben. Das Modell ist echt berechnet.*

## Loslegen

### Windows 10 und 11

1. [OpenSCAD](https://openscad.org/downloads.html) installieren (kostenlos). Es berechnet die Modelle.
2. Unter [Releases](../../releases) die Datei `Halterwerk_…_x64-setup.exe` laden und öffnen. Administratorrechte sind nicht nötig.
3. Die Datei ist nicht signiert. Warnt Windows, dann „Weitere Informationen“ und „Trotzdem ausführen“ wählen.

Halterwerk nutzt WebView2 von Microsoft. Windows 11 bringt es mit. Fehlt es unter Windows 10, lädt der Installer es aus dem Internet nach.

### Linux (x64)

Gebaut für Systeme ab Ubuntu 22.04 oder vergleichbar.

**Debian, Ubuntu, Mint:** die `.deb`-Datei von [Releases](../../releases) laden, dann im Download-Ordner:

```
sudo apt install ./Halterwerk_*_amd64.deb openscad
```

**Andere Distributionen:** OpenSCAD über die Paketverwaltung installieren, die `.AppImage`-Datei laden, ausführbar machen und starten:

```
chmod +x Halterwerk_*.AppImage
./Halterwerk_*.AppImage
```

- OpenSCAD als **Snap** funktioniert nicht, weil es keinen Zugriff auf die Arbeitsdateien hat. Für Flatpak ist das ungeprüft.
- Für API-Schlüssel braucht es einen Schlüsselbund mit Secret-Service-Schnittstelle, zum Beispiel GNOME Keyring oder KWallet.
- Bleibt das Fenster leer, hilft bei manchen Grafiktreibern der Start mit `WEBKIT_DISABLE_DMABUF_RENDERER=1`.

### Erste Schritte

Vorlage wählen und Maße einstellen. Das geht ohne KI und ohne Internet. Ein aktueller „Development Snapshot“ von OpenSCAD rechnet mehrfach schneller als Version 2021.01, beide funktionieren.

Für Beschreibungen in eigenen Worten unter *Einstellungen* einen KI-Dienst einrichten:

| Dienst | Voraussetzung |
|---|---|
| Claude, OpenAI, Google Gemini, Mistral, OpenRouter, DeepSeek, xAI, Cohere, Together AI, Cerebras, Hugging Face, Ollama Cloud | API-Schlüssel des Dienstes, Anfragen können Geld kosten |
| Jeder andere Dienst mit OpenAI-kompatibler Schnittstelle | „Anderer Dienst“ wählen und Adresse eintragen, zum Beispiel für LM Studio auf dem eigenen Rechner |
| [Ollama](https://ollama.com) | läuft kostenlos auf dem eigenen Rechner, kleine Modelle machen deutlich mehr Fehler |

„Speichern und testen“ stellt eine kleine echte Anfrage. Der Schlüssel liegt im Schlüsselbund deines Betriebssystems, für jeden Dienst getrennt, und geht nur an diesen Dienst. Deine Beschreibung, die gewählten Gerätemaße und die aktuelle Konstruktion werden an den eingestellten Dienst geschickt.

[PrusaSlicer](https://www.prusa3d.com/prusaslicer/) ist optional. Mit ihm werden Druckzeit und Material berechnet, sonst nur grob geschätzt und so gekennzeichnet.

## Was es kann

- Sechs geprüfte Vorlagen: U-Halterung, Gerätehalterung, L-Winkel, Klemme, Kabelkanal, Lasche mit Senkbohrung
- KI-Konstrukteur, der fehlende Maße nachfragt und Fehler bis zu dreimal selbst korrigiert
- Prüfung von Geometrie, Maßen, Bohrungen, Wandstärke, Überhängen und Druckbett
- Gerätebibliothek, Schraubenrechner, Materialempfehlung

## Grenzen

- **Keine Aussage zur Tragfähigkeit.** Halterwerk prüft Form und Druckbarkeit, nicht die Belastbarkeit. Teste jede Halterung, bevor du ihr etwas Wertvolles oder Schweres anvertraust.
- Schraubenrechner und Materialhinweise sind vorsichtige Richtwerte, siehe [docs/schraubenrechner.md](docs/schraubenrechner.md).
- Wandstärken werden an Stichproben gemessen. Sehr kleine dünne Stellen können unentdeckt bleiben.
- Fotos und Datenblätter kann die KI noch nicht auswerten (nicht verfügbar).
- Die Gerätebibliothek enthält nur zwei Geräte, deren Maße beim Hersteller nachgelesen wurden. Eigene lassen sich ergänzen.
- Die Oberfläche gibt es nur auf Deutsch.
- Es gibt Pakete nur für x64, nicht für ARM oder macOS.

Was auf welcher Plattform tatsächlich getestet wurde, steht in [docs/teststand.md](docs/teststand.md).

## Entwicklung

Siehe [CONTRIBUTING.md](CONTRIBUTING.md) und [docs/architektur.md](docs/architektur.md).

## Lizenz

**Nur für private Nutzung.** Privatpersonen dürfen Halterwerk kostenlos nutzen und für sich anpassen. Nicht erlaubt sind gewerbliche Nutzung, Nutzung in Organisationen, Verkauf und Weitergabe. Verbindlich ist der Text in [LICENSE](LICENSE).

Mitgelieferte Bestandteile Dritter, darunter BOSL2 (BSD-2-Clause), stehen in [THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES). OpenSCAD und PrusaSlicer sind nicht enthalten und werden als eigenständige Programme aufgerufen.
