import { useState } from "react";
import { alsFehler, api, type Einstellungen as E, type Fehler, type Systemstatus } from "./api";
import { Fehlerbox, Feld } from "./bausteine";
import { DIENSTE, dienstZu, EIGENER } from "./dienste";
import { liesZahl, zeigeZahl } from "./hilfen";

type Ok<T> = { Ok: T };
const istOk = <T,>(r: object): r is Ok<T> => "Ok" in r;

export function Einstellungen(props: { einstellungen: E; status: Systemstatus; gespeichert: () => Promise<void> }) {
  const [e, setE] = useState(props.einstellungen);
  const [zahlen, setZahlen] = useState(() => ({
    x: zeigeZahl(e.druckbett.x),
    y: zeigeZahl(e.druckbett.y),
    z: zeigeZahl(e.druckbett.z),
    schichthoehe_mm: zeigeZahl(e.druckprofil.schichthoehe_mm),
    fuellung_prozent: zeigeZahl(e.druckprofil.fuellung_prozent),
    waende: zeigeZahl(e.druckprofil.waende),
    preis_je_kg: zeigeZahl(e.druckprofil.preis_je_kg),
  }));
  const [schluessel, setSchluessel] = useState("");
  const [modelle, setModelle] = useState<string[]>([]);
  const [meldung, setMeldung] = useState<string | null>(null);
  const [fehler, setFehler] = useState<Fehler | null>(null);
  const [laeuft, setLaeuft] = useState(false);
  const { openscad, slicer, api_key_vorhanden } = props.status;
  const [dienst, setDienst] = useState(() => dienstZu(e.anbieter, e.ki_adresse));
  const gespeicherterDienst = e.anbieter === props.einstellungen.anbieter && e.ki_adresse === props.einstellungen.ki_adresse;
  const hatSchluessel = gespeicherterDienst && istOk<boolean>(api_key_vorhanden) && api_key_vorhanden.Ok;

  const grenzen: Record<keyof typeof zahlen, [string, string, number, number, boolean]> = {
    x: ["Druckbett Breite", "mm", 50, 1000, false],
    y: ["Druckbett Tiefe", "mm", 50, 1000, false],
    z: ["Druckhöhe", "mm", 50, 1000, false],
    schichthoehe_mm: ["Schichthöhe", "mm", 0.05, 0.3, false],
    fuellung_prozent: ["Füllung", "%", 0, 100, true],
    waende: ["Anzahl Wände", "", 1, 20, true],
    preis_je_kg: ["Filamentpreis", "€/kg", 0, 10000, false],
  };
  const zahlfehler = (k: keyof typeof zahlen) => {
    const z = liesZahl(zahlen[k]);
    const [, , min, max, ganz] = grenzen[k];
    return z === null || z < min || z > max || (ganz && !Number.isInteger(z)) ? `Bitte ${ganz ? "eine ganze Zahl" : "eine Zahl"} von ${zeigeZahl(min)} bis ${zeigeZahl(max)}.` : null;
  };

  /** Speichert und führt danach optional einen echten Verbindungstest aus. */
  const speichere = async (danach?: () => Promise<string>) => {
    setFehler(null);
    setMeldung(null);
    if ((Object.keys(zahlen) as (keyof typeof zahlen)[]).some(zahlfehler)) return;
    const z = (k: keyof typeof zahlen) => liesZahl(zahlen[k])!;
    setLaeuft(true);
    try {
      if (schluessel.trim()) {
        await api.apiKeySpeichern(e.anbieter, e.ki_adresse, schluessel);
        setSchluessel("");
      }
      await api.einstellungenSpeichern({
        ...e,
        druckbett: { x: z("x"), y: z("y"), z: z("z") },
        druckprofil: { schichthoehe_mm: z("schichthoehe_mm"), fuellung_prozent: z("fuellung_prozent"), waende: z("waende"), preis_je_kg: z("preis_je_kg") },
      });
      await props.gespeichert();
      setMeldung(danach ? await danach() : "Gespeichert.");
    } catch (f) {
      setFehler(alsFehler(f));
    } finally {
      setLaeuft(false);
    }
  };

  const teste = () =>
    speichere(async () => {
      let m: string[] = [];
      try {
        m = await api.kiModelle();
      } catch (f) {
        // Nicht jeder Dienst hat eine Modellliste. Entscheidend ist die Testanfrage unten.
        if (!e.modell.trim() || alsFehler(f).code !== "modell_unbekannt") throw f;
      }
      setModelle(m);
      if (!e.modell.trim()) return `${m.length === 1 ? "Ein Modell" : `${m.length} Modelle`} gefunden. Wähle eines aus und teste noch einmal. Erst dann wird der Zugang wirklich geprüft.`;
      await api.kiTesten();
      return `Es klappt: ${e.modell} hat auf eine Testanfrage geantwortet.`;
    });
  const zahlfelder = (namen: (keyof typeof zahlen)[]) => (
    <div className="raster">
      {namen.map((k) => (
        <Feld key={k} label={grenzen[k][0]} einheit={grenzen[k][1]} wert={zahlen[k]} setze={(w) => setZahlen((v) => ({ ...v, [k]: w }))} fehler={zahlfehler(k)} />
      ))}
    </div>
  );

  return (
    <div className="seiteninhalt">
      <h1>Einstellungen</h1>

      <section className="karte">
        <h2>KI-Dienst</h2>
        <div className="feld">
          <label htmlFor="anbieter">Anbieter</label>
          <select
            id="anbieter"
            value={dienst.id}
            onChange={(ev) => {
              const d = [...DIENSTE, EIGENER].find((x) => x.id === ev.target.value)!;
              setDienst(d);
              setE({ ...e, anbieter: d.anbieter, ki_adresse: d.adresse, modell: d.modell });
              setModelle([]);
              setSchluessel("");
              setMeldung(null);
              setFehler(null);
            }}
          >
            {[...DIENSTE, EIGENER].map((d) => (
              <option key={d.id} value={d.id}>
                {d.name}
              </option>
            ))}
          </select>
          <small>
            {dienst.schluesselVon && `Den API-Schlüssel bekommst du auf ${dienst.schluesselVon}. Anfragen können dort Geld kosten. `}
            {dienst.hinweis}
          </small>
        </div>
        {dienst.id === "eigener" && (
          <Feld label="Adresse" wert={e.ki_adresse} setze={(ki_adresse) => setE({ ...e, ki_adresse })} platzhalter="https://beispiel.de/v1" hilfe="Ohne „/chat/completions“ am Ende." />
        )}
        {e.anbieter !== "ollama" && (
          <>
            <Feld
              label={dienst.id === "eigener" ? "API-Schlüssel (falls nötig)" : "API-Schlüssel"}
              typ="password"
              wert={schluessel}
              setze={setSchluessel}
              platzhalter={hatSchluessel ? "Ist gespeichert. Zum Ändern neu eingeben." : "Hier einfügen"}
              hilfe="Wird nur im Schlüsselbund deines Betriebssystems gespeichert, für jeden Dienst getrennt."
            />
            {hatSchluessel && (
              <button
                className="leise"
                onClick={() =>
                  void api.apiKeySpeichern(e.anbieter, e.ki_adresse, "").then(
                    async () => {
                      await props.gespeichert();
                      setMeldung("API-Schlüssel gelöscht.");
                    },
                    (f) => setFehler(alsFehler(f)),
                  )
                }
              >
                Gespeicherten Schlüssel löschen
              </button>
            )}
          </>
        )}
        <div className="feld">
          <label htmlFor="modell">KI-Modell</label>
          <input id="modell" list="modelle" value={e.modell} spellCheck={false} onChange={(ev) => setE({ ...e, modell: ev.target.value })} />
          <datalist id="modelle">
            {modelle.map((m) => (
              <option key={m} value={m} />
            ))}
          </datalist>
          <small>Leer lassen und „Speichern und testen“ klicken, dann erscheint hier eine Auswahl.</small>
        </div>
        {dienst.id !== "eigener" && (
          <details>
            <summary>Adresse des Dienstes ändern</summary>
            <Feld label="Adresse" wert={e.ki_adresse} setze={(ki_adresse) => setE({ ...e, ki_adresse })} />
          </details>
        )}
        <button disabled={laeuft} onClick={() => void teste()}>
          {laeuft ? "Wird getestet …" : "Speichern und testen"}
        </button>
      </section>

      <section className="karte">
        <h2>3D-Drucker</h2>
        {zahlfelder(["x", "y", "z"])}
        <details>
          <summary>Druckprofil für Zeit und Kosten</summary>
          {zahlfelder(["schichthoehe_mm", "fuellung_prozent", "waende", "preis_je_kg"])}
        </details>
      </section>

      <section className="karte">
        <h2>Benötigte Programme</h2>
        {istOk<{ version: string; pfad: string; manifold: boolean }>(openscad) ? (
          <div className="box gut" data-testid="openscad">
            <p>OpenSCAD {openscad.Ok.version} gefunden</p>
            <small className="pfad">{openscad.Ok.pfad}</small>
            {!openscad.Ok.manifold && <p>Tipp: Ein aktueller „Development Snapshot“ von openscad.org berechnet Modelle mehrfach schneller.</p>}
          </div>
        ) : (
          <Fehlerbox fehler={openscad.Err} />
        )}
        <Feld label="Pfad zu OpenSCAD" wert={e.openscad_pfad} setze={(openscad_pfad) => setE({ ...e, openscad_pfad })} platzhalter="Automatisch suchen" />
        {istOk<{ version: string; pfad: string }>(slicer) ? (
          <div className="box gut" data-testid="slicer">
            <p>PrusaSlicer {slicer.Ok.version} gefunden</p>
            <small className="pfad">{slicer.Ok.pfad}</small>
          </div>
        ) : e.slicer_pfad ? (
          <Fehlerbox fehler={slicer.Err} />
        ) : (
          <div className="box warnung">PrusaSlicer wurde nicht gefunden. Er ist optional; ohne ihn gibt es nur grobe Schätzungen zu Zeit und Material.</div>
        )}
        <Feld label="Pfad zu PrusaSlicer (optional)" wert={e.slicer_pfad} setze={(slicer_pfad) => setE({ ...e, slicer_pfad })} platzhalter="Automatisch suchen" />
      </section>

      <p className="leise">Halterwerk ist kostenlos und nur für private Nutzung erlaubt. Der vollständige Lizenztext liegt im Programmordner.</p>

      {/* Immer im Blick, auch wenn der Testknopf weit oben steht */}
      <div className="leiste">
      <Fehlerbox fehler={fehler} />
      {meldung && (
        <div className="box gut" role="status">
          {meldung}
        </div>
      )}
      <button className="haupt" disabled={laeuft} onClick={() => void speichere()}>
        {laeuft ? "Einen Moment …" : "Speichern"}
      </button>
      </div>
    </div>
  );
}
