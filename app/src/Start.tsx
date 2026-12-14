import { useState } from "react";
import type { Geraet, Modul, Projekt } from "./api";
import { neuesProjekt, zeigeZahl } from "./hilfen";

// Einfache Querschnitte der Module als Wiedererkennungshilfe, keine Modellvorschau.
const SYMBOLE: Record<string, string> = {
  u_halterung: "M6 14H18V44H46V14H58",
  geraetehalterung: "M6 14H18V44H46V14H58M18 24H46M26 32V36M32 32V36M38 32V36",
  l_winkel: "M16 10V48H54M22 42L30 34",
  klemme: "M6 14H18V28A14 14 0 0 0 46 28V14H58",
  kabelkanal: "M20 16H14V46H50V16H44",
  lasche_mit_senkbohrung: "M8 24H56V40H8ZM20 24L23 32V40M28 24L25 32V40M38 24L41 32V40M46 24L43 32V40",
};

/** Werte aus der Gerätebibliothek, die ein Modul direkt übernehmen kann. */
export function werteVomGeraet(modul: string, g: Geraet | undefined): Record<string, number> {
  if (!g) return {};
  if (modul === "u_halterung") return { innen_breite: g.breite_mm, innen_hoehe: g.hoehe_mm };
  if (modul === "geraetehalterung") return { geraet_breite: g.breite_mm, geraet_hoehe: g.hoehe_mm };
  return {};
}

export function Start(props: {
  module: Modul[];
  geraete: Geraet[];
  kiBereit: boolean;
  starte: (p: Projekt) => void;
  zu: (seite: "einstellungen" | "geraete") => void;
}) {
  const [text, setText] = useState("");
  const [geraetId, setGeraetId] = useState("");
  const geraet = props.geraete.find((g) => g.id === geraetId);
  const geraet_id = geraetId || null;

  return (
    <div className="seiteninhalt">
      <h1>Was möchtest du befestigen?</h1>

      <section className="karte">
        <label htmlFor="geraet">
          <strong>Gerät</strong> (wenn es in deiner Bibliothek steht)
        </label>
        <div className="reihe">
          <select id="geraet" value={geraetId} onChange={(e) => setGeraetId(e.target.value)}>
            <option value="">Kein Gerät ausgewählt</option>
            {props.geraete.map((g) => (
              <option key={g.id} value={g.id}>
                {`${g.hersteller} ${g.modell}`.trim()}
              </option>
            ))}
          </select>
          <button onClick={() => props.zu("geraete")}>Gerät hinzufügen</button>
        </div>
        {geraet && (
          <small>
            {zeigeZahl(geraet.breite_mm)} × {zeigeZahl(geraet.hoehe_mm)} × {zeigeZahl(geraet.tiefe_mm)} mm (Breite × Höhe × Tiefe)
            {geraet.bestaetigt ? "" : ". Maße sind unbestätigt, bitte nachmessen."}
          </small>
        )}

        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (text.trim()) props.starte(neuesProjekt({ geraet_id, gespraech: [{ von: "nutzer", text: text.trim() }] }));
          }}
        >
          <label htmlFor="wunsch">
            <strong>Beschreibe, was du brauchst</strong>
          </label>
          <textarea
            id="wunsch"
            rows={4}
            value={text}
            disabled={!props.kiBereit}
            onChange={(e) => setText(e.target.value)}
            placeholder="Zum Beispiel: Ich brauche eine Halterung für meine Steckdosenleiste unter dem Schreibtisch. Sie ist 28 cm lang, 6 cm breit und 4 cm hoch. Vier Schrauben."
          />
          {props.kiBereit ? (
            <button className="haupt" disabled={!text.trim()}>
              Halterung erstellen
            </button>
          ) : (
            <div className="box warnung">
              <p>Für Beschreibungen in eigenen Worten braucht Halterwerk Zugang zu einem KI-Dienst. Die Vorlagen unten funktionieren auch ohne.</p>
              <button type="button" onClick={() => props.zu("einstellungen")}>
                KI einrichten
              </button>
            </div>
          )}
        </form>
      </section>

      <h2>Oder beginne mit einer Vorlage</h2>
      <div className="kacheln">
        {props.module.map((m) => (
          <button
            key={m.id}
            className="kachel"
            onClick={() =>
              props.starte(neuesProjekt({ name: m.titel, geraet_id, konstruktion: { art: "modul", modul: m.id, werte: werteVomGeraet(m.id, geraet) } }))
            }
          >
            <svg viewBox="0 0 64 56" aria-hidden>
              <path d={SYMBOLE[m.id] ?? "M12 12H52V44H12Z"} />
            </svg>
            <strong>{m.titel}</strong>
            <span>{m.kurz}</span>
          </button>
        ))}
      </div>
    </div>
  );
}
