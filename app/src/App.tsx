import { useCallback, useEffect, useState } from "react";
import { alsFehler, api, type Einstellungen as E, type Fehler, type Geraet, type Modul, type Projekt, type Systemstatus } from "./api";
import { Fehlerbox } from "./bausteine";
import { Einstellungen } from "./Einstellungen";
import { Geraete } from "./Geraete";
import { Projekte } from "./Projekte";
import { Schrauben } from "./Schrauben";
import { Start } from "./Start";
import { Werkstatt } from "./Werkstatt";

type Seite = "start" | "werkstatt" | "projekte" | "geraete" | "schrauben" | "einstellungen";

const NAVIGATION: [Seite, string][] = [
  ["start", "Neues Projekt"],
  ["werkstatt", "Werkstatt"],
  ["projekte", "Meine Projekte"],
  ["geraete", "Geräte"],
  ["schrauben", "Schrauben"],
  ["einstellungen", "Einstellungen"],
];

interface Daten {
  module: Modul[];
  geraete: Geraet[];
  einstellungen: E;
  status: Systemstatus;
}

export function App() {
  const [seite, setSeite] = useState<Seite>("start");
  const [daten, setDaten] = useState<Daten | null>(null);
  const [fehler, setFehler] = useState<Fehler | null>(null);
  const [offen, setOffen] = useState<{ nr: number; projekt: Projekt } | null>(null);

  const lade = useCallback(async () => {
    try {
      const [module, geraete, einstellungen, status] = await Promise.all([api.module(), api.geraete(), api.einstellungen(), api.status()]);
      setDaten({ module, geraete, einstellungen, status });
      setFehler(null);
    } catch (e) {
      setFehler(alsFehler(e));
    }
  }, []);
  useEffect(() => void lade(), [lade]);

  const oeffne = (projekt: Projekt) => {
    setOffen((o) => ({ nr: (o?.nr ?? 0) + 1, projekt }));
    setSeite("werkstatt");
  };

  const kiBereit = !!daten?.status.ki_bereit;
  const openscadFehlt = daten && "Err" in daten.status.openscad ? daten.status.openscad.Err : null;

  return (
    <div className="app">
      <nav aria-label="Hauptmenü">
        <p className="logo">Halterwerk</p>
        {NAVIGATION.map(([id, name]) => (
          <button key={id} aria-current={seite === id ? "page" : undefined} disabled={id === "werkstatt" && !offen} onClick={() => setSeite(id)}>
            {name}
          </button>
        ))}
      </nav>
      <main>
        <Fehlerbox fehler={fehler}>
          <button onClick={() => void lade()}>Erneut versuchen</button>
        </Fehlerbox>
        {openscadFehlt && seite !== "einstellungen" && (
          <div className="box fehler oben" role="alert">
            <p>Halterwerk braucht das kostenlose Programm OpenSCAD, um Modelle zu berechnen. {openscadFehlt.meldung}</p>
            <div className="reihe">
              <button onClick={() => setSeite("einstellungen")}>Einstellungen öffnen</button>
              <button onClick={() => void lade()}>Erneut suchen</button>
            </div>
          </div>
        )}
        {!daten && !fehler && <p className="platzhalter">Halterwerk wird gestartet …</p>}
        {daten && (
          <>
            {seite === "start" && <Start module={daten.module} geraete={daten.geraete} kiBereit={kiBereit} starte={oeffne} zu={setSeite} />}
            {seite === "projekte" && (
              <Projekte module={daten.module} oeffne={oeffne} geloescht={(id) => setOffen((o) => (o?.projekt.id === id ? null : o))} />
            )}
            {seite === "geraete" && <Geraete geraete={daten.geraete} neuLaden={lade} />}
            {seite === "schrauben" && <Schrauben />}
            {seite === "einstellungen" && <Einstellungen einstellungen={daten.einstellungen} status={daten.status} gespeichert={lade} />}
            {/* Bleibt beim Seitenwechsel bestehen, damit keine Arbeit und kein laufender Vorgang verloren geht. */}
            {offen && (
              <div className="halter" hidden={seite !== "werkstatt"}>
                <Werkstatt key={offen.nr} start={offen.projekt} module={daten.module} geraete={daten.geraete} kiBereit={kiBereit} zuEinstellungen={() => setSeite("einstellungen")} />
              </div>
            )}
          </>
        )}
      </main>
    </div>
  );
}
