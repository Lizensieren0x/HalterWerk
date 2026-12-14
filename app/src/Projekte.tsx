import { useCallback, useEffect, useState } from "react";
import { alsFehler, api, type Fehler, type Modul, type Projekt } from "./api";
import { Fehlerbox, LoeschKnopf } from "./bausteine";

export function Projekte({ module, oeffne, geloescht }: { module: Modul[]; oeffne: (p: Projekt) => void; geloescht: (id: string) => void }) {
  const [liste, setListe] = useState<Projekt[] | null>(null);
  const [beschaedigt, setBeschaedigt] = useState<string[]>([]);
  const [fehler, setFehler] = useState<Fehler | null>(null);

  const lade = useCallback(
    () =>
      api.projekte().then(
        (r) => {
          setListe(r.projekte);
          setBeschaedigt(r.beschaedigt);
        },
        (e) => setFehler(alsFehler(e)),
      ),
    [],
  );
  useEffect(() => void lade(), [lade]);

  const art = (p: Projekt) => {
    const k = p.konstruktion;
    if (!k) return "Noch kein Modell";
    return k.art === "code" ? "Eigene Konstruktion" : (module.find((m) => m.id === k.modul)?.titel ?? k.modul);
  };

  return (
    <div className="seiteninhalt">
      <h1>Meine Projekte</h1>
      <Fehlerbox fehler={fehler} />
      {beschaedigt.length > 0 && <div className="box warnung">Diese Projektdateien sind beschädigt und werden nicht angezeigt: {beschaedigt.join(", ")}</div>}
      {liste?.length === 0 && <p>Du hast noch keine Projekte. Alles, was du erstellst, wird hier automatisch gespeichert.</p>}
      <ul className="liste">
        {liste?.map((p) => (
          <li key={p.id} className="karte">
            <div>
              <strong>{p.name}</strong>
              <p>
                {art(p)}, zuletzt geändert am {new Date(p.geaendert * 1000).toLocaleString("de-DE", { dateStyle: "medium", timeStyle: "short" })}
              </p>
            </div>
            <div className="reihe">
              <button className="haupt" onClick={() => oeffne(p)}>
                Öffnen
              </button>
              <LoeschKnopf
                was={p.name}
                tue={() =>
                  void api.projektLoeschen(p.id).then(
                    () => {
                      geloescht(p.id);
                      return lade();
                    },
                    (e) => setFehler(alsFehler(e)),
                  )
                }
              />
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}
