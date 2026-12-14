import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Geraet, Modell, Parameter, Projekt } from "./api";
import { alsBeitrag, dateiname, liesZahl, neuesProjekt, projektname, pruefeEingabe, zeigeDauer } from "./hilfen";
import { DIENSTE, dienstZu } from "./dienste";
import { Masse } from "./Masse";
import { Start, werteVomGeraet } from "./Start";
import { Werkstatt } from "./Werkstatt";

// Das Backend wird hier ersetzt; das echte Zusammenspiel prüft tests/e2e/app.e2e.mjs.
const { invoke, hoerer } = vi.hoisted(() => ({ invoke: vi.fn(), hoerer: { aktuell: (_: { payload: string }) => {} } }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (_: string, h: (e: { payload: string }) => void) => {
    hoerer.aktuell = h;
    return () => {};
  },
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ save: vi.fn() }));
vi.mock("./Vorschau", () => ({ Vorschau: ({ nummer, veraltet }: { nummer: number | null; veraltet: boolean }) => <div data-testid="vorschau">{`${nummer}/${veraltet}`}</div> }));

const breite: Parameter = { name: "breite", beschreibung: "Breite in mm", gruppe: "Form", standard: 60, min: 5, max: 300, schritt: 0.5, einheit: "mm", ganzzahl: false };

function modell(nummer: number | null, b = 60, bestanden = true): Modell {
  return {
    konstruktion: { art: "modul", modul: "u_halterung", werte: { breite: b } },
    parameter: [{ ...breite, standard: b }],
    nummer,
    bericht: {
      bestanden,
      code: "cube(1);",
      konsole: "",
      render_ms: 1,
      mesh: { masse: [109, 44.5, 30], volumen_mm3: 1, dreiecke: 12 },
      stufen: [{ id: "rendering", titel: "Rendering", status: bestanden ? "ok" : "fehler", details: [bestanden ? "gut" : "Zu dünn."] }],
    },
  };
}

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation(async (name: string, a: { projekt?: Projekt }) => (name === "projekt_speichern" ? { ...a.projekt, id: a.projekt!.id || "p1" } : undefined));
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Hilfen", () => {
  it("liest Zahlen streng", () => {
    expect([liesZahl("6,5"), liesZahl(" 60 "), liesZahl("-0.3")]).toEqual([6.5, 60, -0.3]);
    expect([liesZahl(""), liesZahl("6 cm"), liesZahl("1e3"), liesZahl("1.2.3")]).toEqual([null, null, null, null]);
  });

  it("prüft Grenzen", () => {
    expect(pruefeEingabe(breite, "4,9")).toBe("Mindestens 5 mm.");
    expect(pruefeEingabe(breite, "301")).toBe("Höchstens 300 mm.");
    expect(pruefeEingabe({ ...breite, ganzzahl: true }, "7,5")).toContain("ganze Zahl");
    expect(pruefeEingabe(breite, "60,5")).toBeNull();
  });

  it("formatiert Dauer, Namen und Dateinamen", () => {
    expect(zeigeDauer(3723)).toBe("1 Std. 2 Min.");
    expect(zeigeDauer(20)).toBe("1 Min.");
    expect(projektname("Halter für Leiste. Sie ist lang")).toBe("Halter für Leiste");
    expect(dateiname('a/b:c*"d".')).toBe("abcd.stl");
    expect(dateiname("...")).toBe("Halterung.stl");
  });

  it("verschweigt weder Korrekturen noch Scheitern", () => {
    const runde = { nummer: 0, bestanden: false, probleme: [] };
    const m = alsBeitrag({ art: "modell", nachricht: "Da.", stueckzahl: 2, annahmen: ["PETG"], hinweise: [], runden: [runde, runde], modell: modell(1) });
    expect(m.text).toContain("2-mal drucken");
    expect(m.text).toContain("1 Korrektur war");
    expect(m.text).not.toContain("Schrauben");
    const zwei = modell(1);
    zwei.parameter.push({ ...breite, name: "schrauben_je_seite", standard: 2 });
    expect(alsBeitrag({ art: "modell", nachricht: "", stueckzahl: 2, annahmen: [], hinweise: [], runden: [runde], modell: zwei }).text).toContain("insgesamt 8 Schrauben");
    expect(alsBeitrag({ art: "gescheitert", probleme: ["Loch fehlt"], runden: [runde, runde, runde, runde], modell: null }).text).toMatch(/nicht geklappt[\s\S]*3 Korrekturen[\s\S]*Loch fehlt/);
  });

  it("übernimmt Gerätemaße nur in passende Module", () => {
    const g = { breite_mm: 158, hoehe_mm: 25 } as Geraet;
    expect(werteVomGeraet("geraetehalterung", g)).toEqual({ geraet_breite: 158, geraet_hoehe: 25 });
    expect(werteVomGeraet("klemme", g)).toEqual({});
  });
});

describe("KI-Dienste", () => {
  it("erkennt gespeicherte Dienste an der Adresse", () => {
    for (const d of DIENSTE) expect(dienstZu(d.anbieter, `${d.adresse}/`).id).toBe(d.id);
    expect(dienstZu("openai_kompatibel", "https://ki.example/v1").id).toBe("eigener");
    expect(dienstZu("ollama", "http://127.0.0.1:11500").id).toBe("ollama");
    expect(new Set(DIENSTE.map((d) => d.adresse)).size).toBe(DIENSTE.length);
    expect(DIENSTE.every((d) => d.anbieter === "ollama" || d.adresse.startsWith("https://"))).toBe(true);
  });
});

describe("Maße", () => {
  it("meldet nur gültige Werte weiter", () => {
    const aendere = vi.fn();
    render(<Masse parameter={[breite]} aendere={aendere} />);
    const feld = screen.getByLabelText("Breite");
    fireEvent.change(feld, { target: { value: "400" } });
    expect(aendere).not.toHaveBeenCalled();
    expect(screen.getByText("Höchstens 300 mm.")).toBeTruthy();
    fireEvent.change(feld, { target: { value: "72,5" } });
    expect(aendere).toHaveBeenCalledWith({ breite: 72.5 });
  });
});

describe("Start", () => {
  it("sperrt die KI-Eingabe ohne Einrichtung, aber nicht die Vorlagen", () => {
    const starte = vi.fn();
    render(<Start module={[{ id: "klemme", titel: "Klemme", kurz: "", druckhinweis: "", parameter: [] }]} geraete={[]} kiBereit={false} starte={starte} zu={vi.fn()} />);
    expect((screen.getByLabelText("Beschreibe, was du brauchst") as HTMLTextAreaElement).disabled).toBe(true);
    expect(screen.queryByText("Halterung erstellen")).toBeNull();
    fireEvent.click(screen.getByText("Klemme"));
    expect(starte.mock.calls[0][0].konstruktion).toEqual({ art: "modul", modul: "klemme", werte: {} });
  });
});

describe("Werkstatt", () => {
  const vorlage = () => neuesProjekt({ name: "Test", konstruktion: { art: "modul", modul: "u_halterung", werte: {} } });
  const zeige = (p: Projekt) => render(<Werkstatt start={p} module={[]} geraete={[]} kiBereit zuEinstellungen={vi.fn()} />);
  const status = () => screen.getByTestId("status").textContent;
  const beantworte = (pruefen: (a: never) => unknown, ki?: () => unknown) =>
    invoke.mockImplementation(async (name: string, a: never) => {
      if (name === "modell_pruefen") return pruefen(a);
      if (name === "ki_erzeugen") return ki?.();
      if (name === "projekt_speichern") return { ...(a as { projekt: Projekt }).projekt, id: "p1" };
      return name === "material_bewerten" ? [] : undefined;
    });

  it("zeigt Erfolg erst nach der echten Antwort und folgt den Backend-Schritten", async () => {
    let fertig: (m: Modell) => void = () => {};
    beantworte(() => new Promise((r) => (fertig = r)));
    zeige(vorlage());
    await waitFor(() => expect(status()).toContain("OpenSCAD wird ausgeführt"));
    act(() => hoerer.aktuell({ payload: "pruefung" }));
    expect(status()).toContain("Geometrie wird überprüft");
    await act(async () => fertig(modell(1)));
    expect(status()).toContain("Modell erfolgreich geprüft");
    expect(status()).toContain("109 × 44,5 × 30 mm");
    act(() => hoerer.aktuell({ payload: "openscad" }));
    expect(status()).toContain("erfolgreich geprüft");
  });

  it("sperrt den Export bei nicht bestandener Prüfung", async () => {
    beantworte(() => modell(1, 60, false));
    zeige(vorlage());
    await waitFor(() => expect(status()).toContain("Prüfung nicht bestanden"));
    expect(screen.getByText("Zu dünn.")).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: "Export" }));
    expect((screen.getByText("STL-Datei speichern") as HTMLButtonElement).disabled).toBe(true);
  });

  it("rechnet nach einer Änderung neu und fällt bei Fehlern auf den geprüften Stand zurück", async () => {
    beantworte(() => modell(1));
    zeige(vorlage());
    await waitFor(() => expect(status()).toContain("erfolgreich"));
    beantworte(() => Promise.reject({ code: "zeitlimit", meldung: "Zu komplex." }));
    fireEvent.change(screen.getByLabelText("Breite"), { target: { value: "80" } });
    expect(screen.getByTestId("vorschau").textContent).toBe("1/true");
    expect(status()).not.toContain("erfolgreich");
    await waitFor(() => expect(screen.getByText("Zu komplex.")).toBeTruthy(), { timeout: 2000 });
    await waitFor(() => expect((screen.getByLabelText("Breite") as HTMLInputElement).value).toBe("60"));
    const letzter = invoke.mock.calls.filter((c) => c[0] === "modell_pruefen").at(-1)!;
    expect(letzter[1].werte).toEqual({ breite: 80 });
  });

  it("sperrt die Maße, solange die KI arbeitet", async () => {
    let antworte: (e: unknown) => void = () => {};
    beantworte(
      () => modell(1),
      () => new Promise((r) => (antworte = r)),
    );
    zeige(vorlage());
    await waitFor(() => expect(status()).toContain("erfolgreich"));
    fireEvent.change(screen.getByLabelText("Nachricht an die KI"), { target: { value: "breiter" } });
    fireEvent.click(screen.getByText("Senden"));
    await waitFor(() => expect(screen.getByRole("tabpanel", { hidden: true }).hasAttribute("inert")).toBe(true));
    const anfrage = invoke.mock.calls.find((c) => c[0] === "ki_erzeugen")![1];
    expect(anfrage.konstruktion.werte).toEqual({ breite: 60 });
    await act(async () => antworte({ art: "nicht_moeglich", nachricht: "Geht nicht." }));
    expect(screen.getByRole("tabpanel").hasAttribute("inert")).toBe(false);
    expect(status()).toContain("erfolgreich");
  });

  it("stellt Rückfragen der KI dar, ohne ein Modell vorzutäuschen", async () => {
    beantworte(
      () => modell(1),
      () => ({ art: "rueckfrage", nachricht: "Fast.", fragen: ["Wie hoch?"] }),
    );
    zeige(neuesProjekt({ gespraech: [{ von: "nutzer", text: "Halter" }] }));
    await waitFor(() => expect(screen.getByText(/Wie hoch\?/)).toBeTruthy());
    expect(status()).toBe("");
    expect(screen.getByTestId("vorschau").textContent).toBe("null/false");
    const gespeichert = invoke.mock.calls.filter((c) => c[0] === "projekt_speichern").map((c) => c[1].projekt as Projekt);
    expect(gespeichert.at(-1)!.gespraech).toHaveLength(2);
    expect(gespeichert.slice(1).every((p) => p.id === "p1")).toBe(true);
  });
});
