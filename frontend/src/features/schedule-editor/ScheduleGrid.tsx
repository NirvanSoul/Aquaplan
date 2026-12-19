import { defaultRangeExtractor, useVirtualizer } from '@tanstack/react-virtual';
import type { Range } from '@tanstack/react-virtual';
import { AlertTriangle, Building2, Laptop, Minus, OctagonAlert } from 'lucide-react';
import { memo, useCallback, useEffect, useRef, useState } from 'react';
import type { KeyboardEvent, MouseEvent } from 'react';
import { cn } from '../../shared/lib/cn';
import { activityStyle } from './activityStyle';
import { cellKey, describeCell } from './cells';
import { dayLabel, hhmm, toMin } from './time';
import type { Activity, Finding, ScheduleEmployee, Shift } from './types';

export const ROW_H = 40;
export const HEADER_H = 32;
export const NAME_W = 220;
export const COL_W = 132;

export interface FocusTarget {
  employeeId: string;
  date: string | null;
  nonce: number;
}

export interface ScheduleGridProps {
  employees: ScheduleEmployee[];
  dates: string[];
  shiftsByCell: ReadonlyMap<string, Shift>;
  findingsByCell: ReadonlyMap<string, Finding[]>;
  activities: ReadonlyMap<string, Activity>;
  selected: ReadonlySet<string>;
  onSelectionChange: (next: Set<string>) => void;
  onOpen: (employeeId: string, date: string) => void;
  onDelete: (shift: Shift) => void;
  canWrite: boolean;
  focusTarget?: FocusTarget | null;
}

const ShiftCell = memo(function ShiftCell({
  shift,
  findings,
  acts,
}: {
  shift: Shift | undefined;
  findings: Finding[] | undefined;
  acts: ReadonlyMap<string, Activity>;
}) {
  if (!shift) return <Minus aria-hidden="true" className="size-3 text-muted" />;
  const s0 = toMin(shift.start_time);
  const span = Math.max(1, toMin(shift.end_time) - s0);
  const hasErr = findings?.some((f) => f.severity === 'error');
  return (
    <div className="flex w-full flex-col gap-0.5" aria-hidden="true">
      <div className="flex items-center justify-between text-xs leading-none">
        <span className="font-medium">{`${hhmm(shift.start_time)}-${hhmm(shift.end_time)}`}</span>
        <span className="flex items-center gap-0.5 text-muted">
          {shift.modality === 'remote' ? (
            <Laptop className="size-3.5" />
          ) : (
            <Building2 className="size-3.5" />
          )}
          {findings && findings.length > 0 ? (
            hasErr ? (
              <OctagonAlert className="size-3.5 text-danger-text" />
            ) : (
              <AlertTriangle className="size-3.5 text-warning-text" />
            )
          ) : null}
        </span>
      </div>
      <div className="relative h-3 w-full overflow-hidden rounded-sm bg-bg ring-1 ring-border">
        {shift.activities.map((a, i) => (
          <span
            key={a.id ?? i}
            className="absolute top-0 h-full"
            style={{
              left: `${((toMin(a.start_time) - s0) / span) * 100}%`,
              width: `${((toMin(a.end_time) - toMin(a.start_time)) / span) * 100}%`,
              ...activityStyle(acts.get(a.activity_id)),
            }}
            title={acts.get(a.activity_id)?.name}
          ></span>
        ))}
      </div>
    </div>
  );
});

export function ScheduleGrid(props: ScheduleGridProps) {
  const { employees, dates, shiftsByCell, findingsByCell, activities, selected, canWrite } = props;
  const { onSelectionChange, onOpen, onDelete, focusTarget } = props;
  const scrollRef = useRef<HTMLDivElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState({ row: 0, col: 0 }); // col 0 = nombre; 1..n = fechas
  const anchor = useRef({ row: 0, col: 1 });
  const focusPending = useRef<{ row: number; col: number } | null>(null);
  const nCols = dates.length;

  const rowExtractor = useCallback(
    (range: Range) => {
      const base = defaultRangeExtractor(range);
      const r = active.row;
      // Acotado: tras filtrar, `active.row` puede quedar fuera de la lista.
      return r < 0 || r >= employees.length || base.includes(r)
        ? base
        : [...base, r].sort((a, b) => a - b);
    },
    [active.row, employees.length],
  );
  const colExtractor = useCallback(
    (range: Range) => {
      const base = defaultRangeExtractor(range);
      const c = active.col - 1;
      return c < 0 || c >= nCols || base.includes(c) ? base : [...base, c].sort((a, b) => a - b);
    },
    [active.col, nCols],
  );

  // eslint-disable-next-line react-hooks/incompatible-library -- TanStack Virtual no es memoizable por el compilador
  const rowV = useVirtualizer({
    count: employees.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_H,
    overscan: 8,
    scrollMargin: HEADER_H,
    scrollPaddingStart: HEADER_H,
    rangeExtractor: rowExtractor,
  });
  const colV = useVirtualizer({
    horizontal: true,
    count: nCols,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => COL_W,
    overscan: 3,
    scrollMargin: NAME_W,
    scrollPaddingStart: NAME_W,
    rangeExtractor: colExtractor,
  });
  useEffect(() => {
    rowV.measure();
  }, [rowV, employees]);
  useEffect(() => {
    colV.measure();
  }, [colV, dates]);

  // Mantener el cursor dentro del rango si cambian los filtros.
  useEffect(() => {
    setActive((a) =>
      a.row >= employees.length ? { row: Math.max(0, employees.length - 1), col: a.col } : a,
    );
  }, [employees.length]);

  const totalW = NAME_W + colV.getTotalSize();

  const select = useCallback(
    (r1: number, c1: number, r2: number, c2: number, base: ReadonlySet<string> = new Set()) => {
      const next = new Set(base);
      for (let r = Math.min(r1, r2); r <= Math.max(r1, r2); r++)
        for (let c = Math.min(c1, c2); c <= Math.max(c1, c2); c++) {
          const e = employees[r];
          const d = dates[c - 1];
          if (e && d) next.add(cellKey(e.id, d));
        }
      onSelectionChange(next);
    },
    [employees, dates, onSelectionChange],
  );

  const moveTo = useCallback(
    (row: number, col: number, extend = false) => {
      const r = Math.max(0, Math.min(employees.length - 1, row));
      const c = Math.max(0, Math.min(nCols, col));
      focusPending.current = { row: r, col: c };
      setActive({ row: r, col: c });
      rowV.scrollToIndex(r);
      if (c > 0) colV.scrollToIndex(c - 1);
      else if (scrollRef.current) scrollRef.current.scrollLeft = 0;
      if (extend && c > 0) select(anchor.current.row, anchor.current.col, r, c);
      else if (c > 0) anchor.current = { row: r, col: c };
    },
    [employees.length, nCols, rowV, colV, select],
  );

  // Navegación desde el panel de hallazgos.
  useEffect(() => {
    if (!focusTarget) return;
    const r = employees.findIndex((e) => e.id === focusTarget.employeeId);
    if (r < 0) return;
    const c = focusTarget.date ? dates.indexOf(focusTarget.date) + 1 : 0;
    moveTo(r, Math.max(c, 0));
    // eslint-disable-next-line react-hooks/exhaustive-deps -- solo al cambiar la petición
  }, [focusTarget?.nonce]);

  useEffect(() => {
    const p = focusPending.current;
    if (!p) return;
    const el = rootRef.current?.querySelector<HTMLElement>(
      `[data-r="${p.row}"][data-c="${p.col}"]`,
    );
    if (el) {
      focusPending.current = null;
      el.focus({ preventScroll: true });
    }
  });

  const cellAt = (row: number, col: number) => {
    const e = employees[row];
    const d = dates[col - 1];
    return e && d ? { e, d, key: cellKey(e.id, d) } : null;
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if ((e.target as HTMLElement).tagName === 'INPUT') return; // checkbox de fila
    const { row, col } = active;
    const ext = e.shiftKey;
    const c1 = Math.max(col, 1);
    switch (e.key) {
      case 'ArrowDown':
        moveTo(row + 1, col, ext);
        break;
      case 'ArrowUp':
        moveTo(row - 1, col, ext);
        break;
      case 'ArrowRight':
        moveTo(row, col + 1, ext);
        break;
      case 'ArrowLeft':
        moveTo(row, col - 1, ext);
        break;
      case 'PageDown':
        moveTo(row + 10, col, ext);
        break;
      case 'PageUp':
        moveTo(row - 10, col, ext);
        break;
      case 'Home':
        moveTo(e.ctrlKey ? 0 : row, e.ctrlKey ? 0 : 0, ext);
        break;
      case 'End':
        moveTo(e.ctrlKey ? employees.length - 1 : row, nCols, ext);
        break;
      case 'Enter': {
        const c = cellAt(row, c1);
        if (c && col > 0) onOpen(c.e.id, c.d);
        break;
      }
      case ' ': {
        const c = cellAt(row, c1);
        if (!c || col === 0) return;
        const next = new Set(selected);
        if (next.has(c.key)) next.delete(c.key);
        else next.add(c.key);
        onSelectionChange(next);
        break;
      }
      case 'Delete': {
        const c = cellAt(row, c1);
        const sh = c && col > 0 ? shiftsByCell.get(c.key) : undefined;
        if (sh && canWrite) onDelete(sh);
        break;
      }
      case 'Escape':
        if (selected.size) onSelectionChange(new Set());
        else return;
        break;
      default:
        return;
    }
    e.preventDefault();
  };

  const onCellClick = (e: MouseEvent, row: number, col: number) => {
    setActive({ row, col });
    if (e.shiftKey) select(anchor.current.row, anchor.current.col, row, col);
    else if (e.ctrlKey || e.metaKey) {
      const c = cellAt(row, col);
      if (!c) return;
      const next = new Set(selected);
      if (next.has(c.key)) next.delete(c.key);
      else next.add(c.key);
      onSelectionChange(next);
      anchor.current = { row, col };
    } else {
      anchor.current = { row, col };
      if (selected.size) onSelectionChange(new Set());
    }
  };

  const toggleRow = (empId: string, checked: boolean) => {
    const next = new Set(selected);
    for (const d of dates) {
      if (checked) next.add(cellKey(empId, d));
      else next.delete(cellKey(empId, d));
    }
    onSelectionChange(next);
  };

  const onFocusCapture = (e: React.FocusEvent) => {
    const t = (e.target as HTMLElement).dataset;
    if (t.r === undefined || t.c === undefined) return;
    const row = Number(t.r);
    const col = Number(t.c);
    if (row !== active.row || col !== active.col) setActive({ row, col });
  };

  const colItems = colV.getVirtualItems();

  return (
    <div
      ref={scrollRef}
      className="relative overflow-auto rounded-md border border-border-strong bg-surface"
      style={{ height: 'clamp(300px, calc(100vh - 22rem), 900px)', contain: 'strict' }}
    >
      <div
        ref={rootRef}
        role="grid"
        aria-label="Rejilla de turnos por empleado y fecha"
        aria-rowcount={employees.length + 1}
        aria-colcount={nCols + 1}
        aria-multiselectable="true"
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
            Empleado
          </div>
          <div className="relative" style={{ width: totalW - NAME_W }}>
            {colItems.map((c) => (
              <div
                key={c.key}
                role="columnheader"
                aria-colindex={c.index + 2}
                className="absolute top-0 flex h-full items-center justify-center border-r border-border text-center"
                style={{ left: c.start - NAME_W, width: c.size }}
              >
                {dayLabel(dates[c.index] as string)}
              </div>
            ))}
          </div>
        </div>

        <div className="relative" style={{ height: rowV.getTotalSize(), width: totalW }}>
          {rowV.getVirtualItems().map((r) => {
            const emp = employees[r.index];
            if (!emp) return null;
            const rowSel = dates.length > 0 && dates.every((d) => selected.has(cellKey(emp.id, d)));
            return (
              <div
                key={r.key}
                role="row"
                aria-rowindex={r.index + 2}
                className="absolute left-0 border-b border-border"
                style={{ top: r.start - HEADER_H, height: r.size, width: totalW }}
              >
                <div
                  role="rowheader"
                  aria-colindex={1}
                  data-r={r.index}
                  data-c={0}
                  tabIndex={active.row === r.index && active.col === 0 ? 0 : -1}
                  className="sticky left-0 z-10 flex items-center gap-2 overflow-hidden border-r border-border-strong bg-surface px-2 text-xs whitespace-nowrap"
                  style={{ width: NAME_W, height: r.size }}
                >
                  <input
                    type="checkbox"
                    checked={rowSel}
                    onChange={(e) => toggleRow(emp.id, e.target.checked)}
                    aria-label={`Seleccionar todos los días de ${emp.display_name}`}
                    className="size-4 shrink-0"
                  />
                  <span className="truncate">
                    {emp.display_name}
                    {emp.is_supervisor ? <span className="text-muted"> (sup.)</span> : null}
                  </span>
                  {!emp.in_unit ? (
                    <span className="shrink-0 rounded-sm border border-warning-text px-1 text-[10px] text-warning-text">
                      fuera de unidad
                    </span>
                  ) : null}
                </div>
                {colItems.map((c) => {
                  const date = dates[c.index] as string;
                  const key = cellKey(emp.id, date);
                  const shift = shiftsByCell.get(key);
                  const fs = findingsByCell.get(key);
                  const isSel = selected.has(key);
                  const isActive = active.row === r.index && active.col === c.index + 1;
                  const hasErr = fs?.some((f) => f.severity === 'error');
                  return (
                    <div
                      key={c.key}
                      role="gridcell"
                      aria-colindex={c.index + 2}
                      aria-selected={isSel}
                      aria-label={describeCell(
                        emp.display_name,
                        date,
                        shift,
                        fs,
                        activities,
                        isSel,
                      )}
                      data-r={r.index}
                      data-c={c.index + 1}
                      tabIndex={isActive ? 0 : -1}
                      onClick={(e) => onCellClick(e, r.index, c.index + 1)}
                      onDoubleClick={() => onOpen(emp.id, date)}
                      className={cn(
                        'motion-color absolute top-0 flex cursor-pointer items-center border-r border-border px-1.5',
                        isSel &&
                          'bg-info-soft outline outline-2 -outline-offset-2 outline-sky-strong',
                        !isSel && hasErr && 'bg-danger-soft',
                      )}
                      style={{ left: c.start, width: c.size, height: r.size }}
                    >
                      <ShiftCell shift={shift} findings={fs} acts={activities} />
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
