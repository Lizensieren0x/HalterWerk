import { useState } from "react";
import { alsFehler, api, type Fehler, type Geraet } from "./api";
import { Fehlerbox, Feld, LoeschKnopf } from "./bausteine";
import { liesZahl, zeigeZahl } from "./hilfen";

const MASSE = [
  ["breite_mm", "Breite", "mm"],
  ["hoehe_mm", "Höhe", "mm"],
  ["tiefe_mm", "Tiefe", "mm"],
] as const;
const OPTIONAL = [
  ["gewicht_g", "Gewicht", "g"],
  ["max_leistung_w", "Maximale Leistung", "W"],
  ["max_umgebung_c", "Erlaubte Umgebungstemperatur", "°C"],
] as const;

function Formular({ geraet, fertig, abbrechen }: { geraet: Geraet | null; fertig: () => void; abbrechen: () => void }) {
  const [t, setT] = useState<Record<string, string>>(() =>
    Object.fromEntries(Object.entries(geraet ?? {}).map(([k, v]) => [k, typeof v === "number" ? zeigeZahl(v) : typeof v === "string" ? v : ""])),
  );
  const [bestaetigt, setBestaetigt] = useState(geraet?.bestaetigt ?? false);
  const [geprueft, setGeprueft] = useState(false);
  const [fehler, setFehler] = useState<Fehler | null>(null);
  const setze = (k: string) => (w: string) => setT((a) => ({ ...a, [k]: w }));

  const zahlfehler = (k: string, pflicht: boolean) => {
    const leer = !t[k]?.trim();
    if (leer) return pflicht ? "Bitte miss dieses Maß und trage es ein." : null;
    return liesZahl(t[k]) === null ? "Bitte gib eine Zahl ein." : null;
  };

  const speichere = async () => {
    setGeprueft(true);
    if (!t.modell?.trim() || MASSE.some(([k]) => zahlfehler(k, true)) || OPTIONAL.some(([k]) => zahlfehler(k, false))) return;
    const z = (k: string) => (t[k]?.trim() ? liesZahl(t[k]) : null);
    try {
      await api.geraetSpeichern({
        id: geraet?.id ?? "",
        hersteller: t.hersteller?.trim() ?? "",
        modell: t.modell.trim(),
        breite_mm: z("breite_mm")!,
        hoehe_mm: z("hoehe_mm")!,
        tiefe_mm: z("tiefe_mm")!,
        gewicht_g: z("gewicht_g"),
        kabelaustritt: t.kabelaustritt?.trim() || null,
        max_leistung_w: z("max_leistung_w"),
        max_umgebung_c: z("max_umgebung_c"),
        quelle: t.quelle?.trim() || null,
        bestaetigt,
        eigenes: true,
      });
      fertig();
    } catch (e) {
      setFehler(alsFehler(e));
    }
  };

  return (
    <form
      className="karte"
      onSubmit={(e) => {
        e.preventDefault();
        void speichere();
      }}
    >
      <h2>{geraet ? "Gerät bearbeiten" : "Neues Gerät"}</h2>
      <div className="raster">
        <Feld label="Hersteller" wert={t.hersteller ?? ""} setze={setze("hersteller")} />
        <Feld label="Bezeichnung" wert={t.modell ?? ""} setze={setze("modell")} fehler={geprueft && !t.modell?.trim() ? "Bitte gib einen Namen ein." : null} />
        {MASSE.map(([k, l, e]) => (
          <Feld key={k} label={l} einheit={e} wert={t[k] ?? ""} setze={setze(k)} fehler={geprueft ? zahlfehler(k, true) : null} />
        ))}
        {OPTIONAL.map(([k, l, e]) => (
          <Feld key={k} label={`${l} (wenn bekannt)`} einheit={e} wert={t[k] ?? ""} setze={setze(k)} fehler={geprueft ? zahlfehler(k, false) : null} />
        ))}
        <Feld label="Wo kommen Kabel heraus? (wenn bekannt)" wert={t.kabelaustritt ?? ""} setze={setze("kabelaustritt")} platzhalter="zum Beispiel hinten links" />
        <Feld label="Woher stammen die Maße?" wert={t.quelle ?? ""} setze={setze("quelle")} platzhalter="zum Beispiel selbst gemessen" />
      </div>
      <label className="schalter">
        <input type="checkbox" checked={bestaetigt} onChange={(e) => setBestaetigt(e.target.checked)} />
        Ich habe Breite, Höhe und Tiefe nachgemessen oder im Datenblatt geprüft.
      </label>
      <Fehlerbox fehler={fehler} />
      <div className="reihe">
        <button className="haupt">Gerät speichern</button>
        <button type="button" onClick={abbrechen}>
          Abbrechen
        </button>
      </div>
    </form>
  );
}

export function Geraete({ geraete, neuLaden }: { geraete: Geraet[]; neuLaden: () => Promise<void> }) {
  const [offen, setOffen] = useState<Geraet | "neu" | null>(null);
  const [fehler, setFehler] = useState<Fehler | null>(null);

  if (offen)
    return (
      <div className="seiteninhalt">
        <Formular
          geraet={offen === "neu" ? null : offen}
          abbrechen={() => setOffen(null)}
          fertig={() => {
            setOffen(null);
            void neuLaden();
          }}
        />
      </div>
    );

  return (
    <div className="seiteninhalt">
      <div className="kopf">
        <h1>Gerätebibliothek</h1>
        <button className="haupt" onClick={() => setOffen("neu")}>
          Gerät hinzufügen
        </button>
      </div>
      <p>Halterwerk übernimmt die Maße von hier. Mitgelieferte Geräte stammen von den Herstellerseiten, Unbekanntes bleibt leer.</p>
      <Fehlerbox fehler={fehler} />
      <ul className="liste">
        {geraete.map((g) => (
          <li key={g.id} className="karte">
            <div>
              <strong>{`${g.hersteller} ${g.modell}`.trim()}</strong> {!g.bestaetigt && <em className="marke gelb">Maße unbestätigt</em>}
              <p>
                {zeigeZahl(g.breite_mm)} × {zeigeZahl(g.hoehe_mm)} × {zeigeZahl(g.tiefe_mm)} mm (Breite × Höhe × Tiefe)
                {g.gewicht_g !== null ? `, ${zeigeZahl(g.gewicht_g)} g` : ", Gewicht unbekannt"}
              </p>
              {g.quelle && <small className="pfad">Quelle: {g.quelle}</small>}
            </div>
            {g.eigenes && (
              <div className="reihe">
                <button onClick={() => setOffen(g)}>Bearbeiten</button>
                <LoeschKnopf was={g.modell} tue={() => void api.geraetLoeschen(g.id).then(neuLaden, (e) => setFehler(alsFehler(e)))} />
              </div>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}
