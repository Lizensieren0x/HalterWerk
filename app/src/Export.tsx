import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { alsFehler, api, type Fehler, type Materialbewertung, type Modell, type Verbrauch } from "./api";
import { Fehlerbox, Feld } from "./bausteine";
import { dateiname, liesZahl, zeigeDauer, zeigeZahl } from "./hilfen";

const EIGNUNG = { geeignet: "Geeignet", grenzwertig: "Grenzwertig", ungeeignet: "Zu warm" };

export function Export(props: { modell: Modell; name: string; stueckzahl: number; hinweis?: string; gesperrt: boolean }) {
  const { modell, stueckzahl } = props;
  const [temperatur, setTemperatur] = useState("25");
  const [materialien, setMaterialien] = useState<Materialbewertung[]>([]);
  const [filament, setFilament] = useState("petg");
  const [verbrauch, setVerbrauch] = useState<Verbrauch | null>(null);
  const [rechnet, setRechnet] = useState(false);
  const [ziel, setZiel] = useState<string | null>(null);
  const [fehler, setFehler] = useState<Fehler | null>(null);

  const bereit = modell.bericht.bestanden && modell.nummer !== null && !props.gesperrt;
  const t = liesZahl(temperatur);

  useEffect(() => {
    if (t !== null) api.material(t).then(setMaterialien, (e) => setFehler(alsFehler(e)));
  }, [t]);

  // Angaben gehören immer zu genau einem Modell und Material
  useEffect(() => {
    setVerbrauch(null);
    setZiel(null);
    setFehler(null);
  }, [modell.nummer, filament]);

  const exportiere = async () => {
    setFehler(null);
    try {
      const pfad = await save({ defaultPath: dateiname(props.name), filters: [{ name: "3D-Modell (STL)", extensions: ["stl"] }] });
      if (pfad) setZiel(await api.exportieren(modell.nummer!, pfad));
    } catch (e) {
      setFehler(alsFehler(e));
    }
  };

  const berechne = async () => {
    setRechnet(true);
    setFehler(null);
    try {
      setVerbrauch(await api.verbrauch(modell.nummer!, filament));
    } catch (e) {
      setFehler(alsFehler(e));
    } finally {
      setRechnet(false);
    }
  };

  return (
    <>
      <fieldset>
        <legend>Datei speichern</legend>
        <p>Die STL-Datei öffnest du im Programm deines 3D-Druckers.{props.hinweis && ` ${props.hinweis}`}</p>
        <button className="haupt" disabled={!bereit} onClick={exportiere}>
          STL-Datei speichern
        </button>
        {!modell.bericht.bestanden && <small className="schlecht">Das Modell hat die Prüfung nicht bestanden.</small>}
        {ziel && (
          <div className="box gut" role="status">
            Gespeichert: <span className="pfad">{ziel}</span>
          </div>
        )}
      </fieldset>

      <fieldset>
        <legend>Material</legend>
        <Feld
          label="Wie warm wird es am Einsatzort höchstens?"
          wert={temperatur}
          setze={setTemperatur}
          einheit="°C"
          fehler={t === null ? "Bitte gib eine Zahl ein." : null}
          hilfe="Wohnraum etwa 25, hinter warmen Geräten 40 bis 50, Auto in der Sonne 70 und mehr."
        />
        <div className="materialien" role="radiogroup" aria-label="Material">
          {materialien.map((m) => (
            <label key={m.filament.id} className={`material ${m.eignung}`}>
              <input type="radio" name="filament" checked={filament === m.filament.id} onChange={() => setFilament(m.filament.id)} />
              <span>
                <strong>{m.filament.name}</strong> <em>{EIGNUNG[m.eignung]}</em>
                <small>{m.filament.hinweis}</small>
              </span>
            </label>
          ))}
        </div>
        <small>Richtwerte. Maßgeblich ist das Datenblatt deines Filaments.</small>
      </fieldset>

      <fieldset>
        <legend>Druckzeit und Kosten</legend>
        <button disabled={!bereit || rechnet} onClick={berechne}>
          {rechnet ? "Wird berechnet …" : "Berechnen"}
        </button>
        {verbrauch && (
          <div className={`box ${verbrauch.aus_slicer ? "gut" : "warnung"}`} role="status" data-testid="verbrauch">
            <p>
              <strong>{verbrauch.aus_slicer ? `Berechnet mit ${verbrauch.quelle}` : "Nur eine grobe Schätzung"}</strong>
            </p>
            <dl>
              <dt>Druckzeit</dt>
              <dd>{zeigeDauer(verbrauch.druckzeit_s * stueckzahl)}</dd>
              <dt>Material</dt>
              <dd>
                {zeigeZahl(verbrauch.gramm * stueckzahl, 1)} g ({zeigeZahl(verbrauch.meter * stueckzahl, 1)} m)
              </dd>
              <dt>Materialkosten</dt>
              <dd>{(verbrauch.kosten * stueckzahl).toLocaleString("de-DE", { style: "currency", currency: "EUR" })}</dd>
            </dl>
            {stueckzahl > 1 && <small>Für {stueckzahl} Stück, einzeln gedruckt. </small>}
            <small>
              {verbrauch.aus_slicer
                ? "Dein Drucker kann je nach Profil abweichen."
                : "Ohne PrusaSlicer aus dem Modellvolumen geschätzt. Druckzeiten können stark abweichen."}
            </small>
          </div>
        )}
      </fieldset>
      <Fehlerbox fehler={fehler} />
    </>
  );
}
