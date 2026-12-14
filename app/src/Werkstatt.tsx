import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { alsFehler, api, type Fehler, type Geraet, type Konstruktion, type Modell, type Modul, type Projekt, type Schritt, type Werte } from "./api";
import { Fehlerbox } from "./bausteine";
import { Export } from "./Export";
import { alsBeitrag, projektname, SCHRITTE, zeigeZahl } from "./hilfen";
import { Masse } from "./Masse";
import { Vorschau } from "./Vorschau";

const ZEICHEN = { ok: "✓", warnung: "!", fehler: "✕", nicht_geprueft: "–" };
const STATUSTEXT = { ok: "in Ordnung", warnung: "Hinweis", fehler: "Fehler", nicht_geprueft: "nicht geprüft" };

function Pruefung({ modell }: { modell: Modell }) {
  return (
    <ul className="stufen">
      {modell.bericht.stufen.map((s) => (
        <li key={s.id} className={s.status}>
          <span className="zeichen" aria-hidden>
            {ZEICHEN[s.status]}
          </span>
          <div>
            <strong>{s.titel}</strong> <em>{STATUSTEXT[s.status]}</em>
            {s.details.map((d, i) => (
              <p key={i}>{d}</p>
            ))}
          </div>
        </li>
      ))}
    </ul>
  );
}

function Codefeld({ modell, uebernimm, gesperrt }: { modell: Modell; uebernimm: (k: Konstruktion) => void; gesperrt: boolean }) {
  const [code, setCode] = useState(modell.bericht.code);
  useEffect(() => setCode(modell.bericht.code), [modell.bericht.code]);
  return (
    <>
      <p>Für Fortgeschrittene: der OpenSCAD-Code dieses Modells. Änderungen werden genauso geprüft wie alles andere.</p>
      <textarea className="code" aria-label="OpenSCAD-Code" spellCheck={false} value={code} onChange={(e) => setCode(e.target.value)} />
      <div className="reihe">
        <button className="haupt" disabled={gesperrt || code === modell.bericht.code} onClick={() => uebernimm({ art: "code", code })}>
          Übernehmen und prüfen
        </button>
        <button disabled={code === modell.bericht.code} onClick={() => setCode(modell.bericht.code)}>
          Verwerfen
        </button>
      </div>
      <details>
        <summary>Ausgabe von OpenSCAD</summary>
        <pre>{modell.bericht.konsole}</pre>
      </details>
    </>
  );
}

const TABS = ["Maße", "Prüfung", "Export", "Code"] as const;

export function Werkstatt(props: { start: Projekt; module: Modul[]; geraete: Geraet[]; kiBereit: boolean; zuEinstellungen: () => void }) {
  const [projekt, setProjekt] = useState(props.start);
  const [modell, setModell] = useState<Modell | null>(null);
  const [schritt, setSchritt] = useState<Schritt | null>(null);
  const [wartet, setWartet] = useState(false);
  const [kiArbeitet, setKiArbeitet] = useState(false);
  const [fehler, setFehler] = useState<Fehler | null>(null);
  const [tab, setTab] = useState<(typeof TABS)[number]>("Maße");
  const [eingabe, setEingabe] = useState("");
  const lauf = useRef(0);
  const uhr = useRef<ReturnType<typeof setTimeout>>(undefined);
  const aktuell = useRef(props.start);
  const schlange = useRef(Promise.resolve());
  const verlaufEnde = useRef<HTMLDivElement>(null);
  /** Zuletzt vom Backend geliefertes Modell. Scheitert eine Änderung, zeigen wir wieder diesen Stand. */
  const geprueft = useRef<Modell | null>(null);

  const beschaeftigt = schritt !== null;

  /** Aktualisiert das Projekt und speichert es, der Reihe nach, damit nie zwei Dateien entstehen. */
  const merke = useCallback((teil: Partial<Projekt>) => {
    const neu = { ...aktuell.current, ...teil };
    aktuell.current = neu;
    setProjekt(neu);
    if (!neu.konstruktion && !neu.gespraech.length) return;
    schlange.current = schlange.current.then(async () => {
      try {
        const s = await api.projektSpeichern({ ...aktuell.current, name: aktuell.current.name.trim() || "Ohne Namen" });
        aktuell.current = { ...aktuell.current, id: s.id };
      } catch (e) {
        setFehler(alsFehler(e));
      }
    });
  }, []);

  const uebernimm = useCallback((m: Modell) => {
    geprueft.current = m;
    setModell(m);
  }, []);

  /** Führt genau einen Vorgang aus; Ergebnisse überholter Vorgänge werden verworfen. */
  const fuehreAus = useCallback(async <T,>(erster: Schritt, tue: () => Promise<T>, fertig: (t: T) => void) => {
    const nr = ++lauf.current;
    clearTimeout(uhr.current);
    setWartet(false);
    setSchritt(erster);
    setFehler(null);
    try {
      const t = await tue();
      if (nr === lauf.current) fertig(t);
    } catch (e) {
      const f = alsFehler(e);
      if (nr === lauf.current) {
        setFehler(f.code === "abgebrochen" ? null : f);
        setModell(geprueft.current);
      }
    } finally {
      if (nr === lauf.current) setSchritt(null);
    }
  }, []);

  const pruefe = useCallback(
    (k: Konstruktion, werte: Werte = {}) =>
      fuehreAus(
        "openscad",
        () => api.pruefen(k, werte),
        (m) => {
          uebernimm(m);
          merke({ konstruktion: m.konstruktion });
          if (!m.bericht.bestanden) setTab((t) => (t === "Code" ? t : "Prüfung"));
        },
      ),
    [fuehreAus, merke, uebernimm],
  );

  const frage = useCallback(
    (text: string) => {
      const gespraech = [...aktuell.current.gespraech, { von: "nutzer" as const, text }];
      merke({ gespraech, ...(aktuell.current.gespraech.length || aktuell.current.konstruktion ? {} : { name: projektname(text) }) });
      setEingabe("");
      setKiArbeitet(true);
      return fuehreAus(
        "analyse",
        () => api.kiErzeugen(gespraech, aktuell.current.geraet_id, aktuell.current.konstruktion),
        (e) => {
          const teil: Partial<Projekt> = { gespraech: [...gespraech, alsBeitrag(e)] };
          if (e.art === "modell") {
            uebernimm(e.modell);
            teil.konstruktion = e.modell.konstruktion;
            teil.stueckzahl = e.stueckzahl;
          } else if (e.art === "gescheitert" && e.modell) {
            uebernimm(e.modell);
            setTab("Prüfung");
          }
          merke(teil);
        },
      ).finally(() => setKiArbeitet(false));
    },
    [fuehreAus, merke, uebernimm],
  );

  /** Wiederholt, was zuletzt gescheitert ist. */
  const erneut = () => {
    const { gespraech, konstruktion } = aktuell.current;
    const letzter = gespraech.at(-1);
    if (letzter?.von === "nutzer") {
      aktuell.current = { ...aktuell.current, gespraech: gespraech.slice(0, -1) };
      void frage(letzter.text);
    } else if (konstruktion) void pruefe(konstruktion);
  };

  useEffect(() => {
    let vorbei = false;
    // Statusmeldungen stammen ausschließlich vom tatsächlich laufenden Vorgang im Backend.
    const abo = listen<Schritt>("schritt", (e) => setSchritt((s) => (s === null ? null : e.payload)));
    abo.then(() => {
      if (vorbei) return;
      const letzter = props.start.gespraech.at(-1);
      if (props.start.konstruktion) pruefe(props.start.konstruktion);
      else if (letzter?.von === "nutzer" && !props.start.id) {
        aktuell.current = { ...aktuell.current, gespraech: props.start.gespraech.slice(0, -1) };
        frage(letzter.text);
      }
    });
    return () => {
      vorbei = true;
      lauf.current++;
      clearTimeout(uhr.current);
      abo.then((ab) => ab());
      void api.abbrechen();
    };
    // Nur beim Öffnen eines Projekts
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    // Ohne Klammern ginge das Promise neuer Browser als Aufräumfunktion an React.
    void verlaufEnde.current?.scrollIntoView?.({ block: "end" });
  }, [projekt.gespraech.length, beschaeftigt]);

  const offen = useRef<Werte>({});
  const aendere = (werte: Werte) => {
    if (!modell) return;
    offen.current = { ...offen.current, ...werte };
    setModell({ ...modell, parameter: modell.parameter.map((p) => (p.name in werte ? { ...p, standard: werte[p.name] } : p)) });
    setWartet(true);
    clearTimeout(uhr.current);
    uhr.current = setTimeout(() => {
      const w = offen.current;
      offen.current = {};
      // Auf dem Stand aufbauen, den die Regler zeigen, auch wenn der letzte Lauf überholt wurde
      void pruefe(modell.konstruktion, { ...Object.fromEntries(modell.parameter.map((p) => [p.name, p.standard])), ...w });
    }, 500);
  };

  const modul = modell?.konstruktion.art === "modul" ? props.module.find((m) => m.id === (modell.konstruktion as { modul: string }).modul) : undefined;
  const geraet = props.geraete.find((g) => g.id === projekt.geraet_id);
  const masse = modell?.bericht.mesh?.masse;
  const belastung = modell?.bericht.stufen.find((s) => s.id === "druckbarkeit")?.status;

  return (
    <div className="werkstatt">
      <section className="gespraech" aria-label="KI-Konstrukteur">
        <input className="projektname" aria-label="Projektname" value={projekt.name} onChange={(e) => merke({ name: e.target.value })} />
        {geraet && (
          <p className="marke">
            {geraet.hersteller} {geraet.modell}
            {!geraet.bestaetigt && " · Maße unbestätigt"}
          </p>
        )}
        <div className="verlauf" aria-live="polite">
          {!projekt.gespraech.length && <p className="leise">{props.kiBereit ? "Beschreibe in eigenen Worten, was du brauchst oder was sich ändern soll." : "Du kannst die Maße rechts direkt einstellen. Für Beschreibungen in eigenen Worten richte zuerst die KI ein."}</p>}
          {projekt.gespraech.map((b, i) => (
            <p key={i} className={`beitrag ${b.von}`}>
              {b.text}
            </p>
          ))}
          <div ref={verlaufEnde} />
        </div>
        <Fehlerbox fehler={fehler}>
          {fehler && /^(api_key|modell_|adresse|openscad|slicer|schluesselbund)/.test(fehler.code) && <button onClick={props.zuEinstellungen}>Einstellungen öffnen</button>}
          {!beschaeftigt && <button onClick={erneut}>Erneut versuchen</button>}
        </Fehlerbox>
        {props.kiBereit ? (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (eingabe.trim() && !beschaeftigt && !wartet) void frage(eingabe.trim());
            }}
          >
            <textarea
              aria-label="Nachricht an die KI"
              rows={3}
              placeholder={modell ? "Was soll anders werden?" : "Zum Beispiel: 6 cm breit und 4 cm hoch"}
              value={eingabe}
              onChange={(e) => setEingabe(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  e.currentTarget.form!.requestSubmit();
                }
              }}
            />
            <button className="haupt" disabled={beschaeftigt || wartet || !eingabe.trim()}>
              Senden
            </button>
          </form>
        ) : (
          <button onClick={props.zuEinstellungen}>KI einrichten</button>
        )}
      </section>

      <section className="mitte" aria-label="3D-Vorschau">
        <Vorschau nummer={modell?.nummer ?? null} veraltet={beschaeftigt || wartet || modell?.nummer === null} />
        {!modell && !beschaeftigt && <p className="platzhalter">Hier erscheint dein Modell.</p>}
        <div className="statusleiste" role="status" data-testid="status">
          {beschaeftigt ? (
            <>
              <span className="kreisel" aria-hidden /> {SCHRITTE[schritt]}
              <button onClick={() => void api.abbrechen()}>Abbrechen</button>
            </>
          ) : wartet ? (
            "Änderung wird übernommen …"
          ) : modell?.bericht.bestanden ? (
            <>
              <span className="punkt gut" aria-hidden /> Modell erfolgreich geprüft
              {belastung === "warnung" && " (mit Druckhinweisen)"}
              {masse && <span className="masse">{masse.map((m) => zeigeZahl(m, 1)).join(" × ")} mm</span>}
            </>
          ) : modell ? (
            <>
              <span className="punkt schlecht" aria-hidden /> Prüfung nicht bestanden
            </>
          ) : null}
        </div>
      </section>

      <section className="seite" aria-label="Einstellungen des Modells">
        <div className="tabs" role="tablist">
          {TABS.map((t) => (
            <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)}>
              {t}
            </button>
          ))}
        </div>
        {/* Eine Änderung während der KI-Anfrage würde deren Antwort verwerfen. */}
        <div className="tabinhalt" role="tabpanel" inert={kiArbeitet}>
          {!modell ? (
            <p className="leise">Sobald es ein Modell gibt, kannst du es hier anpassen.</p>
          ) : tab === "Maße" ? (
            <>
              <Masse parameter={modell.parameter} aendere={aendere} />
              <fieldset>
                <legend>Anzahl</legend>
                <label className="schalter">
                  <input
                    type="number"
                    min={1}
                    max={50}
                    value={projekt.stueckzahl}
                    onChange={(e) => merke({ stueckzahl: Math.min(50, Math.max(1, Math.round(Number(e.target.value)) || 1)) })}
                  />
                  Stück drucken
                </label>
              </fieldset>
            </>
          ) : tab === "Prüfung" ? (
            <Pruefung modell={modell} />
          ) : tab === "Export" ? (
            <Export modell={modell} name={projekt.name} stueckzahl={projekt.stueckzahl} hinweis={modul?.druckhinweis} gesperrt={beschaeftigt || wartet} />
          ) : (
            <Codefeld modell={modell} gesperrt={beschaeftigt} uebernimm={(k) => void pruefe(k)} />
          )}
        </div>
      </section>
    </div>
  );
}
