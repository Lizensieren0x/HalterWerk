// Erzeugt /THIRD_PARTY_LICENSES aus den tatsächlich ausgelieferten Abhängigkeiten.
// Aufruf in app/: node skripte/lizenzen.mjs
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const app = join(dirname(fileURLToPath(import.meta.url)), "..");
const wurzel = join(app, "..");
const pakete = new Map();

function texte(ordner) {
  return readdirSync(ordner)
    .filter((d) => /^(licen[sc]e|copying|notice|unlicense)/i.test(d) && !/\.(rs|js)$/i.test(d))
    .flatMap((d) => {
      try {
        return [readFileSync(join(ordner, d), "utf8").replace(/\r/g, "").trim()];
      } catch {
        return []; // Unterordner
      }
    });
}

// npm: alles, was ins Bundle gelangen kann
(function npm(namen) {
  for (const n of namen) {
    const ordner = join(app, "node_modules", n);
    if (pakete.has(`npm ${n}`) || !existsSync(ordner)) continue;
    const p = JSON.parse(readFileSync(join(ordner, "package.json"), "utf8"));
    pakete.set(`npm ${n}`, { name: `${n} ${p.version} (npm)`, lizenz: p.license, texte: texte(ordner) });
    npm(Object.keys(p.dependencies ?? {}));
  }
})(Object.keys(JSON.parse(readFileSync(join(app, "package.json"), "utf8")).dependencies));

// Rust: nur normale Abhängigkeiten, je Zielplattform
for (const ziel of ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"]) {
  const m = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", ziel], { cwd: wurzel, maxBuffer: 1 << 28 }));
  const knoten = new Map(m.resolve.nodes.map((n) => [n.id, n]));
  const offen = [...m.workspace_members];
  const gesehen = new Set(offen);
  while (offen.length) {
    for (const d of knoten.get(offen.pop()).deps) {
      if (gesehen.has(d.pkg) || !d.dep_kinds.some((k) => k.kind === null)) continue;
      gesehen.add(d.pkg);
      offen.push(d.pkg);
    }
  }
  for (const p of m.packages) {
    if (!gesehen.has(p.id) || m.workspace_members.includes(p.id)) continue;
    pakete.set(`rust ${p.name} ${p.version}`, { name: `${p.name} ${p.version} (Rust)`, lizenz: p.license ?? "siehe Text", texte: texte(dirname(p.manifest_path)) });
  }
}

const liste = [...pakete.values()].sort((a, b) => a.name.localeCompare(b.name));
const nachText = new Map();
for (const p of liste) for (const t of p.texte) nachText.set(t, [...(nachText.get(t) ?? []), p.name]);
const ohne = liste.filter((p) => !p.texte.length);
const strich = "=".repeat(80);

writeFileSync(
  join(wurzel, "THIRD_PARTY_LICENSES"),
  `Halterwerk selbst darf nur privat genutzt werden (Datei LICENSE).
Diese Datei nennt die mitgelieferten Bestandteile Dritter. Sie wird erzeugt mit
app/skripte/lizenzen.mjs und umfasst die Abhängigkeiten für Windows und Linux.

Pakete unter MPL-2.0 sind unverändert enthalten. Ihr Quelltext liegt in der genannten
Version auf https://crates.io.

Nicht mitgeliefert, sondern als eigenständige Programme aufgerufen:
  OpenSCAD     GPL-2.0-or-later    https://openscad.org
  PrusaSlicer  AGPL-3.0            https://github.com/prusa3d/PrusaSlicer

${strich}
BOSL2 (OpenSCAD-Bibliothek, Ordner scad-lib/BOSL2)
https://github.com/BelfrySCAD/BOSL2, Commit 5f7d7e5c4a591b39a9b3e94334a08afbb36dd35e
${strich}
${readFileSync(join(wurzel, "scad-lib/BOSL2/LICENSE"), "utf8").replace(/\r/g, "").trim()}

${strich}
Übersicht
${strich}
${liste.map((p) => `${p.name}: ${p.lizenz}`).join("\n")}

${ohne.length ? `Diese Pakete liefern keinen eigenen Lizenztext mit; es gilt die oben genannte Lizenz:\n${ohne.map((p) => `  ${p.name}`).join("\n")}\n` : ""}
${[...nachText].map(([t, n]) => `${strich}\n${n.join("\n")}\n${strich}\n${t}\n`).join("\n")}`,
);
const haeufig = {};
for (const p of liste) haeufig[p.lizenz] = (haeufig[p.lizenz] ?? 0) + 1;
console.log(haeufig, `ohne Text: ${ohne.length}`);
