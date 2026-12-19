#!/usr/bin/env node
// Rendimiento del editor en Chromium headless (S2-09): tiempo hasta la primera rejilla, nodos DOM, tareas largas
// y estimación de jank al desplazar. Uso: node scripts/perf-frontend.mjs <baseUrl> <versionId> (requiere sesión demo;
// usa la identidad de Planificación). AQUAPLAN_CHROMIUM = headless shell ya instalado (no se descarga nada).
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import path from "node:path";
const require = createRequire(
  path.join(
    path.dirname(fileURLToPath(import.meta.url)),
    "../frontend/package.json",
  ),
);
const { chromium } = require("@playwright/test");

const base = (process.argv[2] ?? "http://127.0.0.1:8080").replace(/\/$/, "");
const vid = process.argv[3];
if (!vid) throw new Error("uso: perf-frontend.mjs <baseUrl> <versionId>");
const exe = process.env.AQUAPLAN_CHROMIUM || undefined;
const round = (x) => Math.round(x * 10) / 10;
const pct = (xs, p) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length
    ? s[Math.min(s.length - 1, Math.ceil((p / 100) * s.length) - 1)]
    : 0;
};

const browser = await chromium.launch({ executablePath: exe });
const ctx = await browser.newContext({
  baseURL: base,
  viewport: { width: 1366, height: 768 },
  locale: "es-ES",
});
const page = await ctx.newPage();
const users = await (await page.request.get("/api/v1/auth/demo-users")).json();
const plan = users.find((u) => u.roles.some((r) => r.code === "planning"));
const lr = await page.request.post("/api/v1/auth/demo-login", {
  headers: { "X-AquaPlan-Request": "1" },
  data: { user_id: plan.id },
});
if (!lr.ok()) throw new Error("login " + lr.status());

const out = { base, version: vid, runs: [] };
for (let run = 0; run < 3; run++) {
  const p = await ctx.newPage();
  // Observadores antes de cualquier script de la página
  await p.addInitScript(() => {
    window.__long = [];
    new PerformanceObserver((l) => {
      for (const e of l.getEntries())
        window.__long.push([e.startTime, e.duration]);
    }).observe({ type: "longtask", buffered: true });
    window.__firstCell = null;
    const mo = new MutationObserver(() => {
      if (!window.__firstCell && document.querySelector("[role=gridcell]")) {
        window.__firstCell = performance.now();
        mo.disconnect();
      }
    });
    document.addEventListener("DOMContentLoaded", () =>
      mo.observe(document.documentElement, { childList: true, subtree: true }),
    );
  });
  const t0 = Date.now();
  await p.goto(`/horarios/${vid}`, { waitUntil: "commit" });
  await p.waitForSelector("[role=gridcell]", { timeout: 60000 });
  const tFirstWall = Date.now() - t0;
  await p.waitForTimeout(1500); // deja terminar findings/actividades
  const m = await p.evaluate(() => {
    const nav = performance.getEntriesByType("navigation")[0];
    const grid = document.querySelector("[role=grid]");
    return {
      first_gridcell_ms_since_nav_start: Math.round(window.__firstCell),
      dom_content_loaded_ms: Math.round(nav.domContentLoadedEventEnd),
      load_ms: Math.round(nav.loadEventEnd),
      dom_nodes_total: document.getElementsByTagName("*").length,
      dom_nodes_in_grid: grid ? grid.getElementsByTagName("*").length : 0,
      rendered_rows: document.querySelectorAll("[role=grid] [role=row]").length,
      rendered_cells: document.querySelectorAll("[role=gridcell]").length,
      aria_rowcount: grid?.getAttribute("aria-rowcount"),
      long_tasks_total: window.__long.length,
      long_tasks_total_ms: Math.round(
        window.__long.reduce((a, [, d]) => a + d, 0),
      ),
      long_task_max_ms: Math.round(
        Math.max(0, ...window.__long.map(([, d]) => d)),
      ),
      js_heap_mb: performance.memory
        ? Math.round(performance.memory.usedJSHeapSize / 1e5) / 10
        : null,
    };
  });
  out.runs.push({ first_gridcell_wall_ms: tFirstWall, ...m });
  if (run < 2) await p.close();
  else {
    // Desplazamiento: vertical 3 s con velocidad constante y medida de fotogramas (rAF)
    const scroll = await p.evaluate(async () => {
      const sc = document.querySelector("[role=grid]").parentElement;
      const max = sc.scrollHeight - sc.clientHeight;
      const deltas = [];
      let last = performance.now();
      const start = last;
      const dur = 3000;
      window.__long.length = 0;
      await new Promise((resolve) => {
        const step = (now) => {
          deltas.push(now - last);
          last = now;
          const k = Math.min(1, (now - start) / dur);
          sc.scrollTop = k * max;
          if (k < 1) requestAnimationFrame(step);
          else resolve();
        };
        requestAnimationFrame(step);
      });
      return {
        deltas,
        long: window.__long.map(([, d]) => d),
        rows_after: document.querySelectorAll("[role=grid] [role=row]").length,
        nodes_after: document.getElementsByTagName("*").length,
        scrolled_px: max,
      };
    });
    const d = scroll.deltas.slice(1);
    out.scroll_3s_full_height = {
      scrolled_px: scroll.scrolled_px,
      frames: d.length,
      frame_ms_p50: round(pct(d, 50)),
      frame_ms_p95: round(pct(d, 95)),
      frame_ms_max: round(Math.max(...d)),
      frames_over_50ms: d.filter((x) => x > 50).length,
      long_tasks: scroll.long.length,
      long_tasks_max_ms: Math.round(Math.max(0, ...scroll.long)),
      rows_rendered_after: scroll.rows_after,
      dom_nodes_after: scroll.nodes_after,
    };
    // Navegación por teclado: 60 pulsaciones de flecha abajo con medida de latencia de render
    await p.locator("[role=gridcell]").first().focus();
    const lat = [];
    for (let i = 0; i < 60; i++) {
      const t = performance.now ? Date.now() : 0;
      const t1 = await p.evaluate(
        () =>
          new Promise((r) => {
            const s = performance.now();
            document.activeElement.dispatchEvent(
              new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
            );
            requestAnimationFrame(() =>
              requestAnimationFrame(() => r(performance.now() - s)),
            );
          }),
      );
      lat.push(t1);
    }
    out.keyboard_arrow_down_60 = {
      latency_ms_p50: round(pct(lat, 50)),
      latency_ms_p95: round(pct(lat, 95)),
      max: round(Math.max(...lat)),
    };
    // Vista de día
    const td = Date.now();
    await p.getByRole("button", { name: "Día", exact: true }).click();
    await p.waitForSelector(
      '[role=grid][aria-label^="Vista de día"] [role=row][aria-label="Cobertura"] [role=gridcell]',
    );
    out.day_view_render_ms = Date.now() - td;
    out.day_view_dom_nodes = await p.evaluate(
      () => document.getElementsByTagName("*").length,
    );
    // Filtro por texto
    await p.getByRole("button", { name: "Semana", exact: true }).click();
    const tf = Date.now();
    await p.getByLabel("Buscar persona").fill("Persona 05");
    await p.waitForFunction(
      () =>
        document.querySelector("[role=grid]")?.getAttribute("aria-rowcount") !==
        "877",
    );
    out.search_filter_ms = Date.now() - tf;
    await p.close();
  }
}
await browser.close();
console.log(JSON.stringify(out, null, 2));
