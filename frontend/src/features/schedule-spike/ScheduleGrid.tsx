import { useVirtualizer, defaultRangeExtractor } from '@tanstack/react-virtual';
import type { Range } from '@tanstack/react-virtual';
import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent, RefObject } from 'react';
import { CATEGORY_STYLE } from './categories';
import {
  DAY_END_MIN,
  DAY_LABELS,
  DAY_SLOTS,
  DAY_START_MIN,
  SLOT_MIN,
  categoryAt,
  fmtTime,
} from './generator';
import type { Employee, Shift } from './generator';

export type ViewMode = 'week' | 'day';

export const ROW_H = 32;
export const GROUP_H = 28;
export const HEADER_H = 32;
export const NAME_W = 208;
const WEEK_COL_W = 150;
const DAY_COL_W = 36;

type Item = { kind: 'group'; unit: string; count: number } | { kind: 'emp'; emp: Employee };

export function buildItems(employees: Employee[], collapsed: ReadonlySet<string>): Item[] {
  const items: Item[] = [];
  let i = 0;
  while (i < employees.length) {
    const unit = (employees[i] as Employee).unit;
    let j = i;
    while (j < employees.length && (employees[j] as Employee).unit === unit) j++;
    items.push({ kind: 'group', unit, count: j - i });
    if (!collapsed.has(unit))
      for (let k = i; k < j; k++) items.push({ kind: 'emp', emp: employees[k] as Employee });
    i = j;
  }
  return items;
}

function describeShift(shift: Shift | null): string {
  if (!shift) return 'sin turno';
  return `${fmtTime(shift.start)}-${fmtTime(shift.end)}: ${shift.segments
    .map((s) => `${s.cat} ${fmtTime(s.start)}-${fmtTime(s.end)}`)
    .join('; ')}`;
}

const WeekCell = memo(function WeekCell({ shift }: { shift: Shift | null }) {
  if (!shift) return <span className="text-muted text-xs">—</span>;
  const span = DAY_END_MIN - DAY_START_MIN;
  return (
    <div className="relative h-4 w-full overflow-hidden rounded-sm bg-bg" aria-hidden>
      {shift.segments.map((s, i) => {
        const st = CATEGORY_STYLE[s.cat];
        return (
          <span
            key={i}
            className="absolute top-0 h-full"
            style={{
              left: `${((s.start - DAY_START_MIN) / span) * 100}%`,
              width: `${((s.end - s.start) / span) * 100}%`,
              ...st.style,
            }}
          />
        );
      })}
    </div>
  );
});

export interface ScheduleGridProps {
  employees: Employee[];
  view: ViewMode;
  /** 0..6, solo vista dia */
  day: number;
  scrollRef: RefObject<HTMLDivElement | null>;
  onScroll?: () => void;
}

export function ScheduleGrid({ employees, view, day, scrollRef, onScroll }: ScheduleGridProps) {
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set());
  const [active, setActive] = useState({ row: 0, col: 0 }); // col 0 = nombre; 1..n = datos
  const focusPending = useRef(false);
  const rootRef = useRef<HTMLDivElement>(null);

  const items = useMemo(() => buildItems(employees, collapsed), [employees, collapsed]);
  const nCols = view === 'week' ? 7 : DAY_SLOTS;
  const colW = view === 'week' ? WEEK_COL_W : DAY_COL_W;

  const rowExtractor = useCallback(
    (range: Range) => {
      const base = defaultRangeExtractor(range);
      return base.includes(active.row) ? base : [...base, active.row].sort((a, b) => a - b);
    },
    [active.row],
  );
  const colExtractor = useCallback(
    (range: Range) => {
      const base = defaultRangeExtractor(range);
      const c = active.col - 1;
      return c < 0 || c >= nCols || base.includes(c) ? base : [...base, c].sort((a, b) => a - b);
    },
    [active.col, nCols],
  );

  // eslint-disable-next-line react-hooks/incompatible-library -- spike; el compilador omite este componente
  const rowV = useVirtualizer({
    count: items.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: (i) => (items[i]?.kind === 'group' ? GROUP_H : ROW_H),
    overscan: 8,
    scrollMargin: HEADER_H,
    scrollPaddingStart: HEADER_H,
    rangeExtractor: rowExtractor,
  });
  const colV = useVirtualizer({
    horizontal: true,
    count: nCols,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => colW,
    overscan: 3,
    scrollMargin: NAME_W,
    scrollPaddingStart: NAME_W,
    rangeExtractor: colExtractor,
  });

  // Si cambian columnas/tamano, recalcular medidas.
  useEffect(() => {
    colV.measure();
  }, [colV, view, colW]);
  useEffect(() => {
    rowV.measure();
  }, [rowV, items]);

  // getTotalSize() excluye scrollMargin; los start de los items lo incluyen.
  const totalW = NAME_W + colV.getTotalSize();
  const bodyH = rowV.getTotalSize();

  const toggle = useCallback((unit: string) => {
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(unit)) next.delete(unit);
      else next.add(unit);
      return next;
    });
  }, []);

  const colLabel = (c: number) =>
    view === 'week' ? (DAY_LABELS[c] as string) : fmtTime(DAY_START_MIN + c * SLOT_MIN);

  const moveTo = useCallback(
    (row: number, col: number) => {
      const r = Math.max(0, Math.min(items.length - 1, row));
      const isGroup = items[r]?.kind === 'group';
      const c = isGroup ? 0 : Math.max(0, Math.min(nCols, col));
      focusPending.current = true;
      setActive({ row: r, col: c });
      rowV.scrollToIndex(r);
      if (c > 0) colV.scrollToIndex(c - 1);
      else if (scrollRef.current) scrollRef.current.scrollLeft = 0;
    },
    [items, nCols, rowV, colV, scrollRef],
  );

  useEffect(() => {
    if (!focusPending.current) return;
    const el = rootRef.current?.querySelector<HTMLElement>(
      `[data-r="${active.row}"][data-c="${active.col}"]`,
    );
    if (el) {
      focusPending.current = false;
      el.focus({ preventScroll: true });
    }
  });

  const onKeyDown = (e: KeyboardEvent) => {
    const { row, col } = active;
    const curItem = items[row];
    const eff = curItem?.kind === 'group' ? 0 : col;
    switch (e.key) {
      case 'ArrowDown':
        moveTo(row + 1, eff);
        break;
      case 'ArrowUp':
        moveTo(row - 1, eff);
        break;
      case 'ArrowRight':
        moveTo(row, eff + 1);
        break;
      case 'ArrowLeft':
        moveTo(row, eff - 1);
        break;
      case 'PageDown':
        moveTo(row + 10, eff);
        break;
      case 'PageUp':
        moveTo(row - 10, eff);
        break;
      case 'Home':
        moveTo(e.ctrlKey ? 0 : row, 0);
        break;
      case 'End':
        moveTo(e.ctrlKey ? items.length - 1 : row, nCols);
        break;
      case 'Enter':
      case ' ':
        if (curItem?.kind === 'group') toggle(curItem.unit);
        break;
      default:
        return;
    }
    e.preventDefault();
  };

  const onFocusCapture = (e: React.FocusEvent) => {
    const t = (e.target as HTMLElement).dataset;
    if (t.r === undefined || t.c === undefined) return;
    const row = Number(t.r);
    const col = Number(t.c);
    if (row !== active.row || col !== active.col) setActive({ row, col });
  };

  return (
    <div
      ref={scrollRef}
      onScroll={onScroll}
      className="relative overflow-auto rounded-md border border-border-strong bg-surface"
      style={{ height: 'clamp(300px, calc(100vh - 24rem), 900px)', contain: 'strict' }}
    >
      <div
        ref={rootRef}
        role="grid"
        aria-label="Rejilla sintética de rendimiento (datos de prueba, no horarios reales)"
        aria-rowcount={items.length + 1}
        aria-colcount={nCols + 1}
        onKeyDown={onKeyDown}
        onFocusCapture={onFocusCapture}
        style={{ width: totalW, minWidth: '100%' }}
      >
        <div
          role="row"
          aria-rowindex={1}
          className="sticky top-0 z-20 flex border-b border-border-strong bg-surface text-xs font-medium"
          style={{ height: HEADER_H, width: totalW }}
        >
          <div
            role="columnheader"
            aria-colindex={1}
            className="sticky left-0 z-30 flex shrink-0 items-center border-r border-border-strong bg-surface px-2"
            style={{ width: NAME_W }}
          >
            Empleado (sintético)
          </div>
          <div className="relative" style={{ width: totalW - NAME_W }}>
            {colV.getVirtualItems().map((c) => (
              <div
                key={c.key}
                role="columnheader"
                aria-colindex={c.index + 2}
                className="absolute top-0 flex h-full items-center justify-center border-r border-border text-center"
                style={{ left: c.start - NAME_W, width: c.size }}
              >
                {view === 'day' && c.index % 4 !== 0 ? (
                  <span aria-label={colLabel(c.index)} />
                ) : (
                  colLabel(c.index)
                )}
              </div>
            ))}
          </div>
        </div>

        <div className="relative" style={{ height: bodyH, width: totalW }}>
          {rowV.getVirtualItems().map((r) => {
            const item = items[r.index];
            if (!item) return null;
            const top = r.start - HEADER_H;
            if (item.kind === 'group') {
              const open = !collapsed.has(item.unit);
              const isActive = active.row === r.index;
              return (
                <div
                  key={r.key}
                  role="row"
                  aria-rowindex={r.index + 2}
                  className="absolute left-0 border-b border-border bg-info-soft"
                  style={{ top, height: r.size, width: totalW }}
                >
                  <div
                    role="gridcell"
                    aria-colindex={1}
                    aria-expanded={open}
                    data-r={r.index}
                    data-c={0}
                    tabIndex={isActive ? 0 : -1}
                    onClick={() => toggle(item.unit)}
                    className="sticky left-0 flex cursor-pointer items-center gap-2 px-2 text-xs font-semibold"
                    style={{ width: NAME_W + 120, height: r.size }}
                  >
                    <span aria-hidden>{open ? '▾' : '▸'}</span>
                    {item.unit} · {item.count}
                  </div>
                </div>
              );
            }
            const emp = item.emp;
            return (
              <div
                key={r.key}
                role="row"
                aria-rowindex={r.index + 2}
                className="absolute left-0 border-b border-border"
                style={{ top, height: r.size, width: totalW }}
              >
                <div
                  role="rowheader"
                  aria-colindex={1}
                  data-r={r.index}
                  data-c={0}
                  tabIndex={active.row === r.index && active.col === 0 ? 0 : -1}
                  className="sticky left-0 z-10 flex items-center overflow-hidden border-r border-border-strong bg-surface px-2 text-xs whitespace-nowrap"
                  style={{ width: NAME_W, height: r.size }}
                >
                  {emp.name}
                </div>
                {colV.getVirtualItems().map((c) => {
                  const shift =
                    view === 'week' ? (emp.days[c.index] ?? null) : (emp.days[day] ?? null);
                  const minute = DAY_START_MIN + c.index * SLOT_MIN;
                  const cat = view === 'day' ? categoryAt(shift, minute) : null;
                  const isActive = active.row === r.index && active.col === c.index + 1;
                  const label =
                    view === 'week'
                      ? `${emp.name}, ${DAY_LABELS[c.index]}: ${describeShift(shift)}`
                      : `${emp.name}, ${DAY_LABELS[day]} ${fmtTime(minute)}: ${cat ?? 'sin actividad'}`;
                  const st = cat ? CATEGORY_STYLE[cat] : null;
                  return (
                    <div
                      key={c.key}
                      role="gridcell"
                      aria-colindex={c.index + 2}
                      aria-label={label}
                      title={label}
                      data-r={r.index}
                      data-c={c.index + 1}
                      tabIndex={isActive ? 0 : -1}
                      className="absolute top-0 flex items-center justify-center border-r border-border px-1 text-xs font-semibold"
                      style={{ left: c.start, width: c.size, height: r.size, ...(st?.style ?? {}) }}
                    >
                      {view === 'week' ? <WeekCell shift={shift} /> : (st?.code ?? '')}
                    </div>
                  );
                })}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
