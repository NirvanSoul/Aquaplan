import { useCallback, useEffect, useRef, useState } from 'react';
import { CATEGORY_STYLE } from './categories';
import { CATEGORIES, generateEmployees } from './generator';
import type { Employee } from './generator';
import { DAY_LABELS } from './generator';
import { ScheduleGrid } from './ScheduleGrid';
import type { ViewMode } from './ScheduleGrid';
import { afterNextPaint, autoScroll, observeLongTasks } from './metrics';
import type { AutoScrollResult } from './metrics';

const SIZES = [200, 900, 2000] as const;
const SCROLL_PX_PER_SEC = 4000;

interface Dataset {
  n: number;
  employees: Employee[];
  genMs: number;
  /** instante tras terminar la generacion (para medir hasta pintar) */
  t1: number;
}

function build(n: number): Dataset {
  const t0 = performance.now();
  const employees = generateEmployees(n);
  const t1 = performance.now();
  return { n, employees, genMs: t1 - t0, t1 };
}

const fmt = (v: number | null, d = 1) => (v === null ? '—' : v.toFixed(d));

export default function ScheduleSpikePage() {
  const [ds, setDs] = useState<Dataset>(() => build(900));
  const [view, setView] = useState<ViewMode>('week');
  const [day, setDay] = useState(0);
  const [renderMs, setRenderMs] = useState<number | null>(null);
  const [nodes, setNodes] = useState({ now: 0, max: 0 });
  const [lt, setLt] = useState({ count: 0, maxMs: 0, totalMs: 0 });
  const [scrolling, setScrolling] = useState(false);
  const [result, setResult] = useState<AutoScrollResult | null>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const ltRef = useRef({ count: 0, maxMs: 0, totalMs: 0 });
  const stopRef = useRef<(() => void) | null>(null);
  const tMarkRef = useRef(ds.t1);

  const countNodes = useCallback(() => {
    const n = scrollRef.current?.querySelectorAll('*').length ?? 0;
    setNodes((p) => ({ now: n, max: Math.max(p.max, n) }));
  }, []);

  // Primer render pintado tras cambio de dataset/vista/dia.
  useEffect(() => {
    return afterNextPaint((now) => {
      setRenderMs(now - tMarkRef.current);
      setNodes({
        now: scrollRef.current?.querySelectorAll('*').length ?? 0,
        max: scrollRef.current?.querySelectorAll('*').length ?? 0,
      });
    });
  }, [ds, view, day]);

  useEffect(
    () =>
      observeLongTasks((d) => {
        const s = ltRef.current;
        s.count++;
        s.totalMs += d;
        s.maxMs = Math.max(s.maxMs, d);
      }),
    [],
  );

  // Actualiza el panel de long tasks periodicamente (evita re-render por tarea).
  useEffect(() => {
    const id = setInterval(() => {
      setLt((p) => {
        const s = ltRef.current;
        return p.count === s.count && p.maxMs === s.maxMs ? p : { ...s };
      });
    }, 500);
    return () => clearInterval(id);
  }, []);

  useEffect(() => () => stopRef.current?.(), []);

  const mark = () => {
    tMarkRef.current = performance.now();
  };
  const changeN = (n: number) => {
    stopRef.current?.();
    setScrolling(false);
    const next = build(n);
    tMarkRef.current = next.t1;
    setResult(null);
    setDs(next);
  };
  const changeView = (v: ViewMode) => {
    mark();
    setView(v);
  };

  const resetLongTasks = () => {
    ltRef.current = { count: 0, maxMs: 0, totalMs: 0 };
    setLt({ count: 0, maxMs: 0, totalMs: 0 });
  };

  const runAutoScroll = () => {
    const el = scrollRef.current;
    if (!el || scrolling) return;
    resetLongTasks();
    setResult(null);
    setScrolling(true);
    const poll = setInterval(countNodes, 250);
    const stop = autoScroll(el, SCROLL_PX_PER_SEC, (r) => {
      clearInterval(poll);
      countNodes();
      setLt({ ...ltRef.current });
      setResult(r);
      setScrolling(false);
    });
    stopRef.current = () => {
      stop();
      clearInterval(poll);
    };
  };

  return (
    <div className="flex flex-col gap-3">
      <header>
        <h1 className="text-lg font-semibold">Spike de rendimiento de rejilla (S1-13)</h1>
        <p className="text-muted text-xs">
          Datos sintéticos arbitrarios generados en memoria. Categorías, horas y turnos NO son
          reglas ni horarios de AquaService. Página desechable.
        </p>
      </header>

      <div className="flex flex-wrap items-end gap-3 text-xs">
        <label className="flex flex-col gap-1">
          Empleados
          <select
            className="rounded-sm border border-border-strong bg-surface px-2 py-1"
            value={ds.n}
            onChange={(e) => changeN(Number(e.target.value))}
          >
            {SIZES.map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          Vista
          <select
            className="rounded-sm border border-border-strong bg-surface px-2 py-1"
            value={view}
            onChange={(e) => changeView(e.target.value as ViewMode)}
          >
            <option value="week">Semana (7 días)</option>
            <option value="day">Día (44 × 15 min)</option>
          </select>
        </label>
        {view === 'day' && (
          <label className="flex flex-col gap-1">
            Día
            <select
              className="rounded-sm border border-border-strong bg-surface px-2 py-1"
              value={day}
              onChange={(e) => {
                mark();
                setDay(Number(e.target.value));
              }}
            >
              {DAY_LABELS.map((d, i) => (
                <option key={d} value={i}>
                  {d}
                </option>
              ))}
            </select>
          </label>
        )}
        <button
          type="button"
          onClick={runAutoScroll}
          disabled={scrolling}
          className="rounded-sm border border-border-strong bg-primary px-3 py-1 text-white disabled:opacity-60"
        >
          {scrolling ? 'Desplazando…' : 'Scroll automático'}
        </button>
        <button
          type="button"
          onClick={resetLongTasks}
          className="rounded-sm border border-border-strong bg-surface px-3 py-1"
        >
          Reiniciar long tasks
        </button>

        <ul className="flex flex-wrap items-center gap-3" aria-label="Leyenda (datos sintéticos)">
          {CATEGORIES.map((c) => (
            <li key={c} className="flex items-center gap-1">
              <span
                aria-hidden
                className="inline-flex h-4 w-6 items-center justify-center rounded-sm font-semibold"
                style={CATEGORY_STYLE[c].style}
              >
                {CATEGORY_STYLE[c].code}
              </span>
              {c}
            </li>
          ))}
        </ul>
      </div>

      <section
        aria-label="Mediciones"
        data-testid="metrics"
        data-state={scrolling ? 'running' : result ? 'done' : 'idle'}
        data-result={result ? JSON.stringify(result) : ''}
        className="grid grid-cols-2 gap-x-6 gap-y-1 rounded-md border border-border bg-surface p-3 text-xs sm:grid-cols-4"
      >
        <h2 className="col-span-full text-sm font-semibold">Mediciones</h2>
        <Metric k="gen" label="Generación (ms)" v={fmt(ds.genMs)} />
        <Metric k="render" label="Hasta primer render pintado (ms)" v={fmt(renderMs)} />
        <Metric
          k="nodes"
          label="Nodos DOM rejilla (actual / máx)"
          v={`${nodes.now} / ${nodes.max}`}
        />
        <Metric k="lt-count" label="Long tasks (nº)" v={String(lt.count)} />
        <Metric k="lt-max" label="Long task máx (ms)" v={fmt(lt.maxMs)} />
        <Metric k="lt-total" label="Long tasks total (ms)" v={fmt(lt.totalMs)} />
        <Metric
          k="scroll-ms"
          label="Scroll auto duración (ms)"
          v={fmt(result?.durationMs ?? null, 0)}
        />
        <Metric k="frame-max" label="Frame máx (ms)" v={fmt(result?.maxFrameGapMs ?? null)} />
        <Metric
          k="frame-50"
          label="Frames > 50 ms"
          v={result ? String(result.framesOver50ms) : '—'}
        />
        <Metric k="frames" label="Frames totales" v={result ? String(result.frames) : '—'} />
      </section>

      <ScheduleGrid employees={ds.employees} view={view} day={day} scrollRef={scrollRef} />
    </div>
  );
}

function Metric({ k, label, v }: { k: string; label: string; v: string }) {
  return (
    <div className="flex flex-col">
      <span className="text-muted">{label}</span>
      <strong data-metric={k}>{v}</strong>
    </div>
  );
}
