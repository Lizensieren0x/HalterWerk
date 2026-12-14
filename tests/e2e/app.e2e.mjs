// End-to-End-Test der echten Windows-App: startet das Programm, steuert die WebView2-Oberfläche
// und prüft die von OpenSCAD erzeugten Dateien. Nichts am Backend ist ersetzt, außer dem KI-Dienst:
// Hier antwortet ein lokaler Server an Stelle von Ollama.
// Nur mit Debug-Build: Das ausgelieferte Programm enthält keine Fernsteuerung.
//
// Aufruf (in app/): node ../tests/e2e/app.e2e.mjs [Pfad zur halterwerk.exe]
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const hier = dirname(fileURLToPath(import.meta.url));
const { chromium } = createRequire(join(hier, "../../app/package.json"))("playwright-core");
const exe = resolve(process.argv[2] ?? join(hier, "../../target/debug/halterwerk.exe"));
const bilder = join(hier, "ausgabe");
mkdirSync(bilder, { recursive: true });
const daten = mkdtempSync(join(tmpdir(), "halterwerk e2e ü "));
const port = 9333;

const antwort = (inhalt) => JSON.stringify({ done_reason: "stop", message: { content: JSON.stringify(inhalt) } });
const leiste = (dicke) => ({
  aktion: "modul", nachricht: "Ich habe zwei U-Halterungen geplant.", fragen: [], modul: "u_halterung", code: "", stueckzahl: 2,
  parameter: [
    { name: "innen_breite", wert: 60, herkunft: "nutzer" },
    { name: "innen_hoehe", wert: 40, herkunft: "nutzer" },
    { name: "laschen_dicke", wert: dicke, herkunft: "annahme" },
  ],
  annahmen: ["Schrauben mit 4 mm Durchmesser"], hinweise: [],
});
// Erste Antwort ist absichtlich fehlerhaft: OpenSCAD lehnt sie tatsächlich ab.
const folge = [leiste(2), leiste(5)];
const anmeldung = [];
const ki = createServer((req, res) => {
  if (req.headers.authorization) anmeldung.push(req.headers.authorization);
  if (req.url === "/v1/models") return res.end(JSON.stringify({ data: [{ id: "testmodell" }] }));
  let koerper = "";
  req.on("data", (d) => (koerper += d));
  req.on("end", () => {
    if (koerper.includes("bereit")) {
      const content = JSON.stringify({ bereit: true });
      return res.end(JSON.stringify({ done_reason: "stop", message: { content }, choices: [{ finish_reason: "stop", message: { content } }] }));
    }
    res.end(req.url === "/api/tags" ? JSON.stringify({ models: [{ name: "testmodell" }] }) : antwort(folge.shift()));
  });
});
await new Promise((r) => ki.listen(0, "127.0.0.1", r));

function starte() {
  return spawn(exe, [], {
    env: { ...process.env, HALTERWERK_DATENORDNER: daten, WEBVIEW2_USER_DATA_FOLDER: join(daten, "webview"), HALTERWERK_TESTPORT: String(port) },
    stdio: "inherit",
  });
}

async function verbinde() {
  for (let i = 0; i < 60; i++) {
    try {
      const b = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
      const s = b.contexts()[0]?.pages()[0];
      if (s) return [b, s];
      await b.close();
    } catch {}
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error("App-Fenster nicht erreichbar");
}

let app = starte();
let erfolg = false;
try {
  let [browser, s] = await verbinde();
  s.setDefaultTimeout(60_000);
  const konsolenfehler = [];
  s.on("pageerror", (e) => (konsolenfehler.push(String(e)), console.log("SEITENFEHLER", String(e))));
  s.on("console", (m) => m.type() === "error" && konsolenfehler.push(m.text()));
  const schritt = async (name, tue) => {
    await tue();
    await s.screenshot({ path: join(bilder, `${name}.png`) });
    console.log(`ok  ${name}`);
  };
  const zu = (name) => s.getByRole("navigation").getByRole("button", { name }).click();
  const status = s.getByTestId("status");
  const geprueft = () => status.getByText("Modell erfolgreich geprüft").waitFor();
  const invoke = (name, args) => s.evaluate(([n, a]) => window.__TAURI_INTERNALS__.invoke(n, a), [name, args]);
  const gezeigt = () => s.locator(".vorschau").getAttribute("data-gezeigt");
  const wartAufNeu = (alt) => s.waitForFunction((a) => !["", a].includes(document.querySelector(".vorschau")?.dataset.gezeigt), alt);

  await schritt("01-start", async () => {
    await s.getByText("Was möchtest du befestigen?").waitFor();
    assert.equal(await s.locator(".kachel").count(), 6);
  });

  await schritt("02-geraet-anlegen", async () => {
    await zu("Geräte");
    await s.getByText("FRITZ!Box 7590 AX").waitFor();
    await s.getByRole("button", { name: "Gerät hinzufügen" }).click();
    await s.getByRole("button", { name: "Gerät speichern" }).click();
    await s.getByText("Bitte miss dieses Maß").first().waitFor();
    await s.getByLabel("Bezeichnung").fill("Netzteil Büro");
    await s.getByLabel("Breite", { exact: true }).fill("62,5");
    await s.getByLabel("Höhe", { exact: true }).fill("35");
    await s.getByLabel("Tiefe", { exact: true }).fill("140");
    await s.getByRole("button", { name: "Gerät speichern" }).click();
    await s.getByText("62,5 × 35 × 140 mm").waitFor();
    await s.getByText("Maße unbestätigt").waitFor();
  });

  await schritt("03-vorlage-mit-geraet", async () => {
    await zu("Neues Projekt");
    await s.getByLabel(/Gerät/).first().selectOption({ label: "Netzteil Büro" });
    await s.getByRole("button", { name: /^Gerätehalterung/ }).click();
    await geprueft();
    await wartAufNeu("");
    assert.equal(await s.getByLabel("Breite des Geräts").inputValue(), "62,5");
    // 62,5 + 2 x 0,5 Spiel + 2 x 3 Wand + 2 x 18 Lasche
    await status.getByText("105,5 × 38,5 × 63 mm").waitFor();
    const farben = await s.evaluate(() => document.querySelector(".leinwand canvas").width);
    assert.ok(farben > 100, "Vorschau hat keine Größe");
  });

  await schritt("04-mass-aendern", async () => {
    const alt = await gezeigt();
    await s.getByLabel("Breite des Geräts").fill("80");
    await wartAufNeu(alt);
    await status.getByText("123 × 38,5 × 63 mm").waitFor();
  });

  await schritt("05-unmoegliches-mass", async () => {
    await s.getByLabel("Dicke der Befestigungslaschen").fill("2");
    await status.getByText("Prüfung nicht bestanden").waitFor();
    await s.getByText(/zu dünn für den Senkkopf/).waitFor();
    await s.getByRole("tab", { name: "Export" }).click();
    assert.ok(await s.getByRole("button", { name: "STL-Datei speichern" }).isDisabled());
    await s.getByRole("tab", { name: "Maße" }).click();
    await s.getByLabel("Dicke der Befestigungslaschen").fill("5");
    await geprueft();
  });

  await schritt("06-export", async () => {
    await s.getByRole("tab", { name: "Export" }).click();
    assert.ok(await s.getByRole("button", { name: "STL-Datei speichern" }).isEnabled());
    const nummer = Number(await s.waitForFunction(() => document.querySelector(".vorschau").dataset.gezeigt).then((h) => h.jsonValue()));
    // Der native Speichern-Dialog liegt außerhalb der WebView; hier wird der Befehl dahinter benutzt.
    const ziel = await invoke("stl_exportieren", { nummer, ziel: join(daten, "Mein Export") });
    const stl = readFileSync(ziel, "latin1");
    assert.match(stl.slice(0, 5), /solid/);
    const x = [...stl.matchAll(/vertex\s+(\S+)/g)].map((m) => Number(m[1]));
    assert.ok(Math.abs(Math.max(...x) - Math.min(...x) - 123) < 0.01);
    await assert.rejects(invoke("stl_exportieren", { nummer: nummer + 100, ziel: join(daten, "falsch") }));
  });

  await schritt("07-druckzeit", async () => {
    const slicer_pfad = process.env.HALTERWERK_PRUSASLICER;
    if (slicer_pfad) await invoke("einstellungen_speichern", { neu: { ...(await invoke("einstellungen_lesen", {})), slicer_pfad } });
    await s.getByRole("button", { name: "Berechnen" }).click();
    const v = s.getByTestId("verbrauch");
    await v.waitFor();
    const t = await v.textContent();
    console.log(`    ${t}`);
    assert.match(t, process.env.HALTERWERK_PRUSASLICER ? /Berechnet mit PrusaSlicer/ : /Schätzung|PrusaSlicer/);
  });

  await schritt("08-code", async () => {
    await s.getByRole("tab", { name: "Code" }).click();
    const feld = s.getByLabel("OpenSCAD-Code");
    assert.match(await feld.inputValue(), /geraetehalterung\(/);
    await feld.fill('import("C:/geheim.stl");');
    await s.getByRole("button", { name: "Übernehmen und prüfen" }).click();
    await s.getByText(/lokale Dateien gelesen/).waitFor();
    await feld.fill("// Kantenlänge in mm\nkante = 12; // [5:1:50]\necho(HW_ERWARTET = [kante, kante, kante]);\ncube(kante);");
    await s.getByRole("button", { name: "Übernehmen und prüfen" }).click();
    await status.getByText("12 × 12 × 12 mm").waitFor();
    await s.getByRole("tab", { name: "Maße" }).click();
    await s.getByLabel("Kantenlänge").fill("20");
    await status.getByText("20 × 20 × 20 mm").waitFor();
  });

  await schritt("09-einstellungen", async () => {
    await zu("Einstellungen");
    console.log(`    ${await s.getByTestId("openscad").textContent()}`);
    await s.getByLabel("Anbieter").selectOption("ollama");
    await s.getByText("Adresse des Dienstes ändern").click();
    await s.getByLabel("Adresse", { exact: true }).fill("http://127.0.0.1:9");
    await s.getByLabel("KI-Modell").fill("testmodell");
    await s.getByRole("button", { name: "Speichern und testen" }).click();
    await s.getByText(/Ollama ist nicht erreichbar/).waitFor();
    await s.getByLabel("Adresse", { exact: true }).fill(`http://127.0.0.1:${ki.address().port}`);
    await s.getByRole("button", { name: "Speichern und testen" }).click();
    await s.getByText("testmodell hat auf eine Testanfrage geantwortet").waitFor();
    // Beliebiger anderer Dienst, komplett über die Oberfläche
    await s.getByLabel("Anbieter").selectOption("eigener");
    await s.getByLabel("Adresse", { exact: true }).fill(`http://127.0.0.1:${ki.address().port}/v1`);
    await s.getByRole("button", { name: "Speichern und testen" }).click();
    await s.getByText("Ein Modell gefunden").waitFor();
    await s.getByLabel("KI-Modell").fill("testmodell");
    await s.getByRole("button", { name: "Speichern und testen" }).click();
    await s.getByText("testmodell hat auf eine Testanfrage geantwortet").waitFor();
    await s.screenshot({ path: join(bilder, "09-eigener-dienst.png") });
    assert.equal((await invoke("system_status", {})).ki_bereit, true);
    await s.getByLabel("Anbieter").selectOption("ollama");
    await s.getByLabel("KI-Modell").fill("testmodell");
    await s.getByText("Adresse des Dienstes ändern").click();
    await s.getByLabel("Adresse", { exact: true }).fill(`http://127.0.0.1:${ki.address().port}`);
    await s.getByRole("button", { name: "Speichern und testen" }).click();
    await s.getByText("testmodell hat auf eine Testanfrage geantwortet").waitFor();
  });

  await schritt("09b-schluesselbund", async () => {
    // Echter Schlüsselbund. Einen vorhandenen Schlüssel der Person am Rechner niemals anfassen.
    const gespeichert = await invoke("einstellungen_lesen", {});
    const adresse = `http://127.0.0.1:${ki.address().port}/v1`;
    await invoke("einstellungen_speichern", { neu: { ...gespeichert, anbieter: "openai_kompatibel", ki_adresse: adresse } });
    if ((await invoke("system_status", {})).api_key_vorhanden.Ok) console.log("    übersprungen: Es ist bereits ein eigener Schlüssel gespeichert.");
    else {
      const geheim = "test-schluessel-nur-e2e";
      try {
        await invoke("api_key_speichern", { anbieter: "openai_kompatibel", adresse, schluessel: geheim });
        assert.equal((await invoke("system_status", {})).api_key_vorhanden.Ok, true);
        assert.deepEqual(await invoke("ki_modelle", {}), ["testmodell"]);
        assert.deepEqual(anmeldung, [`Bearer ${geheim}`]);
        const dateien = readdirSync(daten, { recursive: true, withFileTypes: true }).filter((d) => d.isFile() && d.name.endsWith(".json") && !d.parentPath.includes("webview"));
        assert.ok(dateien.length > 0);
        for (const d of dateien) assert.ok(!readFileSync(join(d.parentPath, d.name), "utf8").includes(geheim), d.name);
      } finally {
        await invoke("api_key_speichern", { anbieter: "openai_kompatibel", adresse, schluessel: "" });
      }
      assert.equal((await invoke("system_status", {})).api_key_vorhanden.Ok, false);
    }
    await invoke("einstellungen_speichern", { neu: gespeichert });
  });

  await schritt("10-ki-mit-korrektur", async () => {
    await zu("Neues Projekt");
    await s
      .getByLabel("Beschreibe, was du brauchst")
      .fill("Ich brauche eine Halterung für meine Steckdosenleiste unter meinem Schreibtisch. Sie ist 28 cm lang, 6 cm breit und 4 cm hoch. Die Halterung soll mit vier Schrauben befestigt werden.");
    await s.getByRole("button", { name: "Halterung erstellen" }).click();
    await s.getByText(/1 Korrektur war nötig/).waitFor();
    await geprueft();
    await status.getByText("109 × 44,5 × 30 mm").waitFor();
    await wartAufNeu("");
    assert.equal(folge.length, 0);
    assert.equal(await s.getByRole("spinbutton").inputValue(), "2");
  });

  await schritt("11-schrauben", async () => {
    await zu("Schrauben");
    await s.getByLabel("Dicke der Tischplatte").fill("18");
    await s.getByLabel("Gewicht des Geräts mit Kabeln").fill("1,2");
    await s.getByRole("button", { name: "Schrauben berechnen" }).click();
    await s.getByTestId("schrauben").getByText("4 Schrauben 4 × 20 mm").waitFor();
  });

  await browser.close().catch(() => {});
  app.kill();
  await new Promise((r) => app.once("exit", r));
  app = starte();
  [browser, s] = await verbinde();
  s.setDefaultTimeout(60_000);

  await schritt("12-nach-neustart", async () => {
    await s.getByRole("navigation").getByRole("button", { name: "Meine Projekte" }).click();
    await s.getByText("Ich brauche eine Halterung").waitFor();
    assert.equal(await s.locator(".liste li").count(), 2);
    await s.getByRole("button", { name: "Öffnen" }).first().click();
    await s.getByTestId("status").getByText("109 × 44,5 × 30 mm").waitFor();
    await s.getByText(/1 Korrektur war nötig/).waitFor();
    await s.waitForFunction(() => document.querySelector(".vorschau")?.dataset.gezeigt);
  });
  assert.deepEqual(konsolenfehler, []);
  erfolg = true;
  console.log("Alle E2E-Schritte bestanden.");
} finally {
  if (!erfolg) {
    const [, s] = await verbinde().catch(() => []);
    await s?.screenshot({ path: join(bilder, "fehler.png") }).catch(() => {});
  }
  app.kill();
  ki.close();
  await new Promise((r) => setTimeout(r, 1500));
  rmSync(daten, { recursive: true, force: true, maxRetries: 5, retryDelay: 500 });
}
process.exit(0);
