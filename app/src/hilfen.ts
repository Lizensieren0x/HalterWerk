import type { Beitrag, KiErgebnis, Parameter, Projekt, Schritt } from "./api";

/** Liest deutsche und englische Schreibweise; alles andere ist null, nie 0. */
export function liesZahl(text: string): number | null {
  const t = text.trim().replace(",", ".");
  return /^-?\d+(\.\d+)?$/.test(t) ? Number(t) : null;
}

export function zeigeZahl(z: number, stellen = 2): string {
  return z.toLocaleString("de-DE", { maximumFractionDigits: stellen, useGrouping: false });
}

export function zeigeDauer(s: number): string {
  const min = Math.max(1, Math.round(s / 60));
  const h = Math.floor(min / 60);
  return h > 0 ? `${h} Std. ${min % 60} Min.` : `${min} Min.`;
}

/** Fehlermeldung zu einer Eingabe oder null, wenn der Wert erlaubt ist. */
export function pruefeEingabe(p: Parameter, text: string): string | null {
  const z = liesZahl(text);
  const e = p.einheit ? ` ${p.einheit}` : "";
  if (z === null) return "Bitte gib eine Zahl ein.";
  if (p.ganzzahl && !Number.isInteger(z)) return "Bitte gib eine ganze Zahl ein.";
  if (p.min !== null && z < p.min) return `Mindestens ${zeigeZahl(p.min)}${e}.`;
  if (p.max !== null && z > p.max) return `Höchstens ${zeigeZahl(p.max)}${e}.`;
  return null;
}

export const SCHRITTE: Record<Schritt, string> = {
  analyse: "Anforderungen werden analysiert …",
  konstruktion: "Konstruktion wird erstellt …",
  openscad: "OpenSCAD wird ausgeführt …",
  pruefung: "Geometrie wird überprüft …",
  korrektur: "Fehler werden korrigiert …",
};

export function neuesProjekt(teil: Partial<Projekt> = {}): Projekt {
  return { id: "", name: "Neue Halterung", konstruktion: null, stueckzahl: 1, gespraech: [], geraet_id: null, geaendert: 0, ...teil };
}

/** Was die KI im Gespräch sagt, ausschließlich aus dem tatsächlichen Ergebnis abgeleitet. */
export function alsBeitrag(e: KiErgebnis): Beitrag {
  const liste = (titel: string, punkte: string[]) => (punkte.length ? `\n\n${titel}\n${punkte.map((p) => `• ${p}`).join("\n")}` : "");
  switch (e.art) {
    case "rueckfrage":
      return { von: "ki", text: (e.nachricht + liste("Ich brauche noch:", e.fragen)).trim() };
    case "nicht_moeglich":
      return { von: "ki", text: e.nachricht };
    case "modell": {
      const korrekturen = e.runden.length - 1;
      const stueck = e.stueckzahl > 1 ? `\n\nBitte ${e.stueckzahl}-mal drucken.` : "";
      // Selbst nachgerechnet, damit eine falsch verstandene Schraubenzahl auffällt
      const jeSeite = e.modell.parameter.find((p) => p.name === "schrauben_je_seite")?.standard;
      const schrauben = typeof jeSeite === "number" ? `\n\nDu brauchst insgesamt ${e.stueckzahl * 2 * jeSeite} Schrauben.` : "";
      const runden = korrekturen > 0 ? `\n\n(${korrekturen} ${korrekturen === 1 ? "Korrektur war" : "Korrekturen waren"} nötig.)` : "";
      return { von: "ki", text: (e.nachricht + stueck + schrauben + liste("Das habe ich angenommen:", e.annahmen) + liste("Beachte:", e.hinweise) + runden).trim() };
    }
    case "gescheitert":
      return {
        von: "ki",
        text: `Das hat nicht geklappt. Auch nach ${e.runden.length - 1} Korrekturen blieb ein Problem.${liste("Zuletzt gemeldet:", e.probleme)}\n\nBeschreibe deinen Wunsch etwas anders oder beginne mit einer Vorlage.`,
      };
  }
}

export function projektname(text: string): string {
  const satz = text.trim().split(/[.!?\n]/)[0].trim();
  return satz.length > 60 ? `${satz.slice(0, 57).trimEnd()}…` : satz || "Neue Halterung";
}

export function dateiname(name: string): string {
  return `${name.replace(/[<>:"/\\|?*\u0000-\u001f…]/g, "").trim().replace(/[. ]+$/, "") || "Halterung"}.stl`;
}
