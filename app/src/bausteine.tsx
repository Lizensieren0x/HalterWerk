import { useEffect, useId, useState, type ReactNode } from "react";
import type { Fehler } from "./api";

export function Fehlerbox({ fehler, children }: { fehler: Fehler | null; children?: ReactNode }) {
  if (!fehler) return null;
  return (
    <div className="box fehler" role="alert">
      <p>{fehler.meldung}</p>
      {children}
      {fehler.details && (
        <details>
          <summary>Technische Details</summary>
          <pre>{fehler.details}</pre>
        </details>
      )}
    </div>
  );
}

export function Feld(props: {
  label: string;
  wert: string;
  setze: (w: string) => void;
  einheit?: string;
  hilfe?: string;
  fehler?: string | null;
  typ?: "text" | "password";
  platzhalter?: string;
}) {
  const id = useId();
  return (
    <div className="feld">
      <label htmlFor={id}>{props.label}</label>
      <div className="eingabe">
        <input
          id={id}
          type={props.typ ?? "text"}
          value={props.wert}
          placeholder={props.platzhalter}
          autoComplete="off"
          spellCheck={false}
          aria-invalid={!!props.fehler}
          aria-describedby={`${id}-h`}
          onChange={(e) => props.setze(e.target.value)}
        />
        {props.einheit && <span className="einheit">{props.einheit}</span>}
      </div>
      <small id={`${id}-h`} className={props.fehler ? "schlecht" : ""}>
        {props.fehler ?? props.hilfe}
      </small>
    </div>
  );
}

/** Löschen erst beim zweiten Klick; die Rückfrage verschwindet von selbst. */
export function LoeschKnopf({ was, tue }: { was: string; tue: () => void }) {
  const [sicher, setSicher] = useState(false);
  useEffect(() => {
    if (!sicher) return;
    const t = setTimeout(() => setSicher(false), 4000);
    return () => clearTimeout(t);
  }, [sicher]);
  return (
    <button className={sicher ? "gefahr" : "leise"} aria-label={sicher ? `${was} endgültig löschen` : `${was} löschen`} onClick={() => (sicher ? tue() : setSicher(true))}>
      {sicher ? "Wirklich löschen?" : "Löschen"}
    </button>
  );
}
