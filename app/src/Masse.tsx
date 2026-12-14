import { useEffect, useId, useState } from "react";
import type { Parameter, Wert, Werte } from "./api";
import { liesZahl, pruefeEingabe, zeigeZahl } from "./hilfen";

function Zahlenfeld({ p, aendere }: { p: Parameter; aendere: (w: Wert) => void }) {
  const id = useId();
  const wert = p.standard as number;
  const [text, setText] = useState(zeigeZahl(wert));
  // Neuer Wert von außen (KI oder Projektwechsel), aber nicht beim eigenen Tippen überschreiben
  useEffect(() => setText((t) => (liesZahl(t) === wert ? t : zeigeZahl(wert))), [wert]);
  const fehler = pruefeEingabe(p, text);

  const setze = (t: string) => {
    setText(t);
    if (!pruefeEingabe(p, t)) aendere(liesZahl(t)!);
  };

  return (
    <div className="mass">
      <label htmlFor={id}>{p.beschreibung.replace(/,? in mm\b/, "")}</label>
      <div className="regler">
        {p.min !== null && p.max !== null && (
          <input
            type="range"
            tabIndex={-1}
            aria-hidden
            min={p.min}
            max={p.max}
            step={p.schritt ?? "any"}
            value={wert}
            onChange={(e) => setze(zeigeZahl(Number(e.target.value)))}
          />
        )}
        <div className="eingabe schmal">
          <input id={id} inputMode="decimal" value={text} aria-invalid={!!fehler} onChange={(e) => setze(e.target.value)} />
          {p.einheit && <span className="einheit">{p.einheit}</span>}
        </div>
      </div>
      {fehler && <small className="schlecht">{fehler}</small>}
    </div>
  );
}

/** Parameter der aktuellen Konstruktion, nach Gruppen sortiert. */
export function Masse({ parameter, aendere }: { parameter: Parameter[]; aendere: (w: Werte) => void }) {
  if (!parameter.length) return <p className="leise">Dieses Modell hat keine einstellbaren Maße.</p>;
  const gruppen = [...new Set(parameter.map((p) => p.gruppe))];
  return (
    <>
      {gruppen.map((g) => (
        <fieldset key={g}>
          <legend>{g}</legend>
          {parameter
            .filter((p) => p.gruppe === g)
            .map((p) =>
              typeof p.standard === "boolean" ? (
                <label key={p.name} className="schalter">
                  <input type="checkbox" checked={p.standard} onChange={(e) => aendere({ [p.name]: e.target.checked })} />
                  {p.beschreibung}
                </label>
              ) : (
                <Zahlenfeld key={p.name} p={p} aendere={(w) => aendere({ [p.name]: w })} />
              ),
            )}
        </fieldset>
      ))}
    </>
  );
}
