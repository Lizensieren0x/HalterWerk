import { Component, type ReactNode } from "react";
import { Fehlerbox } from "./bausteine";

/** Fängt Programmfehler der Oberfläche ab, damit nie nur ein leeres Fenster bleibt. */
export class Fehlergrenze extends Component<{ children: ReactNode }, { fehler: unknown }> {
  state = { fehler: null as unknown };

  static getDerivedStateFromError(fehler: unknown) {
    return { fehler };
  }

  render() {
    if (this.state.fehler === null) return this.props.children;
    return (
      <div className="seiteninhalt">
        <Fehlerbox fehler={{ code: "oberflaeche", meldung: "In der Anzeige ist ein Programmfehler aufgetreten. Gespeicherte Projekte sind davon nicht betroffen.", details: String(this.state.fehler) }}>
          <button onClick={() => location.reload()}>Neu laden</button>
        </Fehlerbox>
      </div>
    );
  }
}