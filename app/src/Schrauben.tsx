import { useState } from "react";
import { alsFehler, api, type Fehler, type Schraubenempfehlung, type Werkstoff } from "./api";
import { Fehlerbox, Feld } from "./bausteine";
import { liesZahl, zeigeZahl } from "./hilfen";

const WERKSTOFFE: [Werkstoff, string][] = [
  ["spanplatte", "Spanplatte (die meisten Möbel)"],
  ["mdf", "MDF"],
  ["sperrholz", "Sperrholz oder Multiplex"],
  ["weichholz", "Weichholz (Fichte, Kiefer)"],
  ["hartholz", "Hartholz (Buche, Eiche)"],
];

const FELDER = [
  ["plattendicke_mm", "Dicke der Tischplatte", "mm", "An der Kante messen"],
  ["laschendicke_mm", "Dicke der Lasche an der Halterung", "mm", "Steht bei den Maßen deines Modells"],
  ["gewicht_kg", "Gewicht des Geräts mit Kabeln", "kg", "Im Zweifel wiegen"],
  ["anzahl", "Schrauben insgesamt", "Stück", "Über alle Halterungen zusammen"],
] as const;

export function Schrauben() {
  const [t, setT] = useState<Record<string, string>>({ plattendicke_mm: "", laschendicke_mm: "5", gewicht_kg: "", anzahl: "4" });
  const [werkstoff, setWerkstoff] = useState<Werkstoff>("spanplatte");
  const [ergebnis, setErgebnis] = useState<Schraubenempfehlung | null>(null);
  const [fehler, setFehler] = useState<Fehler | null>(null);
  const [geprueft, setGeprueft] = useState(false);

  const feldfehler = (k: string) => {
    const z = liesZahl(t[k]);
    if (z === null) return "Bitte gib eine Zahl ein.";
    return k === "anzahl" && (!Number.isInteger(z) || z < 1) ? "Bitte gib eine ganze Zahl ab 1 ein." : null;
  };
  const aendere = (tue: () => void) => {
    tue();
    setErgebnis(null);
    setFehler(null);
  };

  const berechne = async () => {
    setGeprueft(true);
    if (FELDER.some(([k]) => feldfehler(k))) return;
    const z = (k: string) => liesZahl(t[k])!;
    try {
      setErgebnis(
        await api.schrauben({ werkstoff, plattendicke_mm: z("plattendicke_mm"), laschendicke_mm: z("laschendicke_mm"), gewicht_kg: z("gewicht_kg"), anzahl: z("anzahl") }),
      );
      setFehler(null);
    } catch (e) {
      setErgebnis(null);
      setFehler(alsFehler(e));
    }
  };

  const e = ergebnis;
  return (
    <div className="seiteninhalt">
      <h1>Welche Schrauben passen?</h1>
      <form
        className="karte"
        onSubmit={(ev) => {
          ev.preventDefault();
          void berechne();
        }}
      >
        <div className="raster">
          <div className="feld">
            <label htmlFor="werkstoff">Material der Platte</label>
            <select id="werkstoff" value={werkstoff} onChange={(ev) => aendere(() => setWerkstoff(ev.target.value as Werkstoff))}>
              {WERKSTOFFE.map(([id, name]) => (
                <option key={id} value={id}>
                  {name}
                </option>
              ))}
            </select>
            <small>Glas, Stein und Metall unterstützt dieser Rechner nicht.</small>
          </div>
          {FELDER.map(([k, label, einheit, hilfe]) => (
            <Feld
              key={k}
              label={label}
              einheit={einheit}
              hilfe={hilfe}
              wert={t[k]}
              setze={(w) => aendere(() => setT((a) => ({ ...a, [k]: w })))}
              fehler={geprueft ? feldfehler(k) : null}
            />
          ))}
        </div>
        <button className="haupt">Schrauben berechnen</button>
      </form>
      <Fehlerbox fehler={fehler} />
      {e && (
        <section className={`karte ergebnis ${e.auslastung > 1 ? "warnung" : ""}`} role="status" data-testid="schrauben">
          <h2>
            {e.anzahl} {e.anzahl === 1 ? "Schraube" : "Schrauben"} {zeigeZahl(e.durchmesser_mm)} × {zeigeZahl(e.laenge_mm)} mm
          </h2>
          <p>{e.typ}</p>
          <dl>
            <dt>Vorbohren in die Platte</dt>
            <dd>
              {zeigeZahl(e.bohrung_mm)} mm Bohrer, höchstens {zeigeZahl(e.bohrtiefe_mm)} mm tief
            </dd>
            <dt>Loch in der Halterung</dt>
            <dd>{zeigeZahl(e.durchgangsloch_mm)} mm</dd>
            <dt>Abstand zwischen Schrauben</dt>
            <dd>mindestens {zeigeZahl(e.mindestabstand_mm)} mm</dd>
            <dt>Abstand zum Plattenrand</dt>
            <dd>mindestens {zeigeZahl(e.randabstand_mm)} mm</dd>
            <dt>Bleibt über der Schraubenspitze</dt>
            <dd>{zeigeZahl(e.restdicke_mm, 1)} mm Platte</dd>
            <dt>Rechnerische Auslastung</dt>
            <dd>{zeigeZahl(e.auslastung * 100, 0)} % eines vorsichtigen Richtwerts</dd>
          </dl>
          <ul>
            {e.hinweise.map((h) => (
              <li key={h}>{h}</li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
