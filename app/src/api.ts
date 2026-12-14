// Typen und Aufrufe des Rust-Backends. Die Feldnamen entsprechen den Rust-Strukturen.
import { invoke } from "@tauri-apps/api/core";

export type Wert = number | boolean;
export type Werte = Record<string, Wert>;

export interface Fehler {
  code: string;
  meldung: string;
  details?: string | null;
}

export interface Parameter {
  name: string;
  beschreibung: string;
  gruppe: string;
  standard: Wert;
  min: number | null;
  max: number | null;
  schritt: number | null;
  einheit: string | null;
  ganzzahl: boolean;
}

export interface Modul {
  id: string;
  titel: string;
  kurz: string;
  druckhinweis: string;
  parameter: Parameter[];
}

export type Konstruktion = { art: "modul"; modul: string; werte: Werte } | { art: "code"; code: string };

export type Status = "ok" | "warnung" | "fehler" | "nicht_geprueft";
export type Schritt = "analyse" | "konstruktion" | "openscad" | "pruefung" | "korrektur";

export interface Stufe {
  id: string;
  titel: string;
  status: Status;
  details: string[];
}

export interface Pruefbericht {
  stufen: Stufe[];
  bestanden: boolean;
  mesh: { masse: [number, number, number]; volumen_mm3: number; dreiecke: number } | null;
  konsole: string;
  render_ms: number;
  code: string;
}

export interface Modell {
  konstruktion: Konstruktion;
  parameter: Parameter[];
  bericht: Pruefbericht;
  nummer: number | null;
}

export interface Runde {
  nummer: number;
  bestanden: boolean;
  probleme: string[];
}

export type KiErgebnis =
  | { art: "rueckfrage"; nachricht: string; fragen: string[] }
  | { art: "nicht_moeglich"; nachricht: string }
  | {
      art: "modell";
      nachricht: string;
      stueckzahl: number;
      annahmen: string[];
      hinweise: string[];
      runden: Runde[];
      modell: Modell;
    }
  | { art: "gescheitert"; probleme: string[]; runden: Runde[]; modell: Modell | null };

export interface Beitrag {
  von: "nutzer" | "ki";
  text: string;
}

export interface Projekt {
  id: string;
  name: string;
  konstruktion: Konstruktion | null;
  stueckzahl: number;
  gespraech: Beitrag[];
  geraet_id: string | null;
  geaendert: number;
}

export interface Geraet {
  id: string;
  hersteller: string;
  modell: string;
  breite_mm: number;
  hoehe_mm: number;
  tiefe_mm: number;
  gewicht_g: number | null;
  kabelaustritt: string | null;
  max_leistung_w: number | null;
  max_umgebung_c: number | null;
  quelle: string | null;
  bestaetigt: boolean;
  eigenes: boolean;
}

export type Anbieter = "anthropic" | "openai_kompatibel" | "ollama";

export interface Einstellungen {
  openscad_pfad: string;
  slicer_pfad: string;
  anbieter: Anbieter;
  ki_adresse: string;
  modell: string;
  druckbett: { x: number; y: number; z: number };
  druckprofil: { schichthoehe_mm: number; fuellung_prozent: number; waende: number; preis_je_kg: number };
}

type RustResult<T> = { Ok: T } | { Err: Fehler };

export interface Systemstatus {
  openscad: RustResult<{ pfad: string; version: string; manifold: boolean }>;
  slicer: RustResult<{ pfad: string; version: string }>;
  api_key_vorhanden: RustResult<boolean>;
  ki_bereit: boolean;
}

export interface Verbrauch {
  aus_slicer: boolean;
  quelle: string;
  druckzeit_s: number;
  gramm: number;
  meter: number;
  kosten: number;
}

export interface Materialbewertung {
  filament: { id: string; name: string; hinweis: string; dauer_c: number };
  eignung: "geeignet" | "grenzwertig" | "ungeeignet";
}

export type Werkstoff = "spanplatte" | "mdf" | "sperrholz" | "weichholz" | "hartholz";

export interface SchraubenEingabe {
  plattendicke_mm: number;
  werkstoff: Werkstoff;
  gewicht_kg: number;
  anzahl: number;
  laschendicke_mm: number;
}

export interface Schraubenempfehlung {
  typ: string;
  durchmesser_mm: number;
  laenge_mm: number;
  anzahl: number;
  bohrung_mm: number;
  bohrtiefe_mm: number;
  durchgangsloch_mm: number;
  mindestabstand_mm: number;
  randabstand_mm: number;
  einschraubtiefe_mm: number;
  restdicke_mm: number;
  auslastung: number;
  hinweise: string[];
}

export const api = {
  status: () => invoke<Systemstatus>("system_status"),
  einstellungen: () => invoke<Einstellungen>("einstellungen_lesen"),
  einstellungenSpeichern: (neu: Einstellungen) => invoke<Einstellungen>("einstellungen_speichern", { neu }),
  apiKeySpeichern: (anbieter: Anbieter, adresse: string, schluessel: string) => invoke<void>("api_key_speichern", { anbieter, adresse, schluessel }),
  kiModelle: () => invoke<string[]>("ki_modelle"),
  kiTesten: () => invoke<void>("ki_testen"),
  module: () => invoke<Modul[]>("module_liste"),
  pruefen: (konstruktion: Konstruktion, werte: Werte) => invoke<Modell>("modell_pruefen", { konstruktion, werte }),
  kiErzeugen: (gespraech: Beitrag[], geraetId: string | null, konstruktion: Konstruktion | null) =>
    invoke<KiErgebnis>("ki_erzeugen", { gespraech, geraetId, konstruktion }),
  abbrechen: () => invoke<void>("abbrechen"),
  stl: (nummer: number) => invoke<ArrayBuffer>("modell_stl", { nummer }),
  exportieren: (nummer: number, ziel: string) => invoke<string>("stl_exportieren", { nummer, ziel }),
  verbrauch: (nummer: number, filament: string) => invoke<Verbrauch>("verbrauch_berechnen", { nummer, filament }),
  material: (temperaturC: number) => invoke<Materialbewertung[]>("material_bewerten", { temperaturC }),
  schrauben: (eingabe: SchraubenEingabe) => invoke<Schraubenempfehlung>("schrauben_empfehlen", { eingabe }),
  geraete: () => invoke<Geraet[]>("geraete_liste"),
  geraetSpeichern: (geraet: Geraet) => invoke<Geraet>("geraet_speichern", { geraet }),
  geraetLoeschen: (id: string) => invoke<void>("geraet_loeschen", { id }),
  projekte: () => invoke<{ projekte: Projekt[]; beschaedigt: string[] }>("projekte_liste"),
  projektSpeichern: (projekt: Projekt) => invoke<Projekt>("projekt_speichern", { projekt }),
  projektLoeschen: (id: string) => invoke<void>("projekt_loeschen", { id }),
};

/** Rust-Fehler kommen als Objekt an, alles andere wird lesbar verpackt. */
export function alsFehler(e: unknown): Fehler {
  if (e && typeof e === "object" && "meldung" in e) return e as Fehler;
  return { code: "unbekannt", meldung: "Etwas ist unerwartet schiefgegangen.", details: String(e) };
}
