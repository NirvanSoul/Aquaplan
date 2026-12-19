#!/usr/bin/env node
// Inventario de licencias de las dependencias de PRODUCCIÓN del frontend.
// Lee el package.json real de cada paquete del árbol `npm ls --omit=dev --all --json --long`
// y falla si alguna licencia queda fuera de la lista permitida. Uso: node scripts/check-licenses.mjs
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const ALLOWED = new Set([
  "MIT",
  "ISC",
  "Apache-2.0",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "0BSD",
  "MPL-2.0",
  "Unicode-3.0",
  "Zlib",
  "BlueOak-1.0.0",
]);
const frontend = join(
  dirname(fileURLToPath(import.meta.url)),
  "..",
  "frontend",
);

let raw;
try {
  raw = execFileSync("npm", ["ls", "--omit=dev", "--all", "--json", "--long"], {
    cwd: frontend,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "ignore"],
  });
} catch (e) {
  raw = e.stdout; // npm ls sale con 1 si hay opcionales ausentes (binarios de otras plataformas)
}
const tree = JSON.parse(raw);

const found = new Map(); // "nombre@versión" -> { license, path }
(function walk(deps) {
  for (const [name, d] of Object.entries(deps ?? {})) {
    if (d.path) {
      try {
        const pkg = JSON.parse(
          readFileSync(join(d.path, "package.json"), "utf8"),
        );
        let lic =
          pkg.license ??
          (pkg.licenses
            ? pkg.licenses.map((l) => l.type ?? l).join(" OR ")
            : null);
        if (lic && typeof lic === "object") lic = lic.type;
        found.set(`${name}@${pkg.version}`, lic ?? "DESCONOCIDA");
      } catch {
        /* dependencia opcional no instalada en esta plataforma */
      }
    }
    walk(d.dependencies);
  }
})(tree.dependencies);

// Una expresión SPDX "A OR B" es aceptable si alguna alternativa lo es; "A AND B" exige todas.
function ok(expr) {
  const e = expr.replace(/[()]/g, " ").trim();
  return e
    .split(/\s+OR\s+/)
    .some((alt) => alt.split(/\s+AND\s+/).every((l) => ALLOWED.has(l.trim())));
}

const byLicense = new Map();
const bad = [];
for (const [pkg, lic] of [...found].sort()) {
  byLicense.set(lic, (byLicense.get(lic) ?? 0) + 1);
  if (!ok(lic)) bad.push(`${pkg}: ${lic}`);
}
console.log(`Paquetes de producción inspeccionados: ${found.size}`);
for (const [l, n] of [...byLicense].sort()) console.log(`  ${l}: ${n}`);
if (byLicense.has("MPL-2.0"))
  console.log(
    "AVISO: hay paquetes MPL-2.0 (copyleft de archivo): " +
      [...found]
        .filter(([, l]) => l.includes("MPL-2.0"))
        .map(([p]) => p)
        .join(", "),
  );
if (bad.length) {
  console.error("\nLicencias NO permitidas:\n  " + bad.join("\n  "));
  process.exit(1);
}
console.log(
  "OK: todas las licencias de producción están en la lista permitida.",
);
