#!/usr/bin/env node
// Rendimiento de la API de horarios (S2-09). Uso: node scripts/perf-api.mjs [baseUrl] [--requests 40]
// --keep: no descarta el borrador al terminar. Crea (en la BD que sirve baseUrl; usa una BD de pruebas) un borrador de 7 días con todo el personal visible
// y mide p50/p95 de GET /schedules/{id}, /findings, /coverage, /export.csv (calentado) y del bulk 900x5 replace.
// Solo datos sintéticos. Imprime JSON al final.
const base = (
  process.argv[2] && !process.argv[2].startsWith("--")
    ? process.argv[2]
    : "http://127.0.0.1:8080"
).replace(/\/$/, "");
const N = Number(
  process.argv.includes("--requests")
    ? process.argv[process.argv.indexOf("--requests") + 1]
    : 40,
);
const FIXTURE = process.argv.includes("--fixture")
  ? process.argv[process.argv.indexOf("--fixture") + 1]
  : "clean"; // clean | stress
const API = `${base}/api/v1`;
let cookie = "";
const CSRF = { "X-AquaPlan-Request": "1" };

async function call(method, path, body) {
  const t0 = performance.now();
  const res = await fetch(API + path, {
    method,
    headers: {
      cookie,
      ...(method === "GET"
        ? {}
        : { ...CSRF, "content-type": "application/json" }),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const buf = Buffer.from(await res.arrayBuffer());
  const ms = performance.now() - t0;
  return {
    status: res.status,
    ms,
    bytes: buf.length,
    text: () => buf.toString("utf8"),
    json: () => JSON.parse(buf.toString("utf8")),
  };
}
const pct = (xs, p) => {
  const s = [...xs].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.ceil((p / 100) * s.length) - 1)];
};
const round = (x) => Math.round(x * 10) / 10;
function stats(xs) {
  return {
    n: xs.length,
    min: round(Math.min(...xs)),
    p50: round(pct(xs, 50)),
    p95: round(pct(xs, 95)),
    max: round(Math.max(...xs)),
  };
}

// Login demo (Planificación)
const users = await (await fetch(`${API}/auth/demo-users`)).json();
const plan = users.find((u) => u.roles.some((r) => r.code === "planning"));
const lr = await fetch(`${API}/auth/demo-login`, {
  method: "POST",
  headers: { ...CSRF, "content-type": "application/json" },
  body: JSON.stringify({ user_id: plan.id }),
});
if (!lr.ok) throw new Error(`login ${lr.status}`);
cookie = lr.headers
  .getSetCookie()
  .map((c) => c.split(";")[0])
  .join("; ");

const units = await (await call("GET", "/org/units?on=2026-12-19")).json();
const root = units.find((u) => u.parent_id === null);
const tpls = (await call("GET", "/scheduling/shift-templates")).json();
const t8 = tpls.find((t) => t.code === "T8");

// Fixture. clean: lun-vie con la plantilla que corresponde al perfil de cada persona (sin errores de validación).
// stress: 7 días x todo el personal con T8 (como en el contrato "900 x 7"; incluye errores por día cerrado y perfil).
const label = `perf ${FIXTURE} ${new Date().toISOString()}`;
const cr = await call("POST", "/schedules", {
  unit_id: root.id,
  period_start: "2026-12-14",
  days: 7,
  kind: "plan",
  label,
});
if (cr.status !== 201)
  throw new Error(`crear borrador ${cr.status} ${cr.text()}`);
const vid = cr.json().version.id;
const emps = (await call("GET", `/schedules/${vid}`)).json().employees;
const empIds = emps.map((e) => e.id);
const t6 = tpls.find((t) => t.code === "T6");
const dates = Array.from({ length: 7 }, (_, i) => `2026-12-${14 + i}`);
const useDates = FIXTURE === "stress" ? dates : dates.slice(0, 5);
/** Aplica plantillas en bloque: stress = T8 a todos; clean = T6 a perfil J6, T8 al resto. Devuelve [ms totales, creados, reemplazados, omitidos]. */
async function applyBulk(on_existing) {
  const groups =
    FIXTURE === "stress"
      ? [[t8, empIds]]
      : [
          [
            t6,
            emps.filter((e) => e.work_profile?.code === "J6").map((e) => e.id),
          ],
          [
            t8,
            emps.filter((e) => e.work_profile?.code !== "J6").map((e) => e.id),
          ],
        ];
  let ms = 0,
    created = 0,
    replaced = 0,
    skipped = 0;
  for (const [tpl, ids] of groups) {
    const r = await call("POST", `/schedules/${vid}/shifts/bulk`, {
      template_id: tpl.id,
      employee_ids: ids,
      dates: useDates,
      on_existing,
    });
    if (r.status !== 200 && r.status !== 201)
      throw new Error(`bulk ${r.status} ${r.text()}`);
    const j = r.json();
    ms += r.ms;
    created += j.created;
    replaced += j.replaced;
    skipped += j.skipped.length;
  }
  return [round(ms), created, replaced, skipped];
}
const fxB = await applyBulk("replace");
const out = {
  base,
  fixture: FIXTURE,
  employees: empIds.length,
  dates: useDates.length,
  fixture_bulk: {
    ms: fxB[0],
    created: fxB[1],
    replaced: fxB[2],
    skipped: fxB[3],
  },
  requests_per_endpoint: N,
  endpoints: {},
};
out.findings_summary = {};
for (const f of (await call("GET", `/schedules/${vid}/findings`)).json()
  .findings)
  out.findings_summary[`${f.code}/${f.severity}`] =
    (out.findings_summary[`${f.code}/${f.severity}`] ?? 0) + 1;
out.shifts = (await call("GET", `/schedules/${vid}`)).json().shifts.length;

async function measure(name, path) {
  for (let i = 0; i < 5; i++) await call("GET", path); // calentamiento
  const ms = [];
  let bytes = 0,
    status = 0;
  for (let i = 0; i < N; i++) {
    const r = await call("GET", path);
    ms.push(r.ms);
    bytes = r.bytes;
    status = r.status;
    if (r.status !== 200) throw new Error(`${name} -> ${r.status}`);
  }
  out.endpoints[name] = { ...stats(ms), bytes, status };
}
await measure("GET /schedules/{id}", `/schedules/${vid}`);
await measure("GET /schedules/{id}/findings", `/schedules/${vid}/findings`);
await measure(
  "GET /schedules/{id}/coverage",
  `/schedules/${vid}/coverage?date=2026-12-14&block_minutes=30`,
);
await measure("GET /schedules/{id}/export.csv", `/schedules/${vid}/export.csv`);

// Bulk (empleados x 5 días) con reemplazo; varias repeticiones. El borrador queda igual (misma plantilla).
const bulk = [];
for (let i = 0; i < 5; i++) {
  const r = await applyBulk("replace");
  bulk.push(r[0]);
  out.bulk_last = `${r[2]} replaced / ${r[1]} created / ${r[3]} skipped`;
}
out.bulk_replace_ms = bulk;
out.bulk_replace_max_ms = Math.max(...bulk);

if (process.argv.includes("--keep"))
  out.discarded = false; // lo usa perf-frontend.mjs
else {
  const detail = (await call("GET", `/schedules/${vid}`)).json();
  const dr = await call("POST", `/schedules/${vid}/discard`, {
    revision: detail.version.revision,
    reason: "perf",
  });
  out.discarded = dr.status;
}
out.version_id = vid;
console.log(JSON.stringify(out, null, 2));
