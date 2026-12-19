import { useVirtualizer } from '@tanstack/react-virtual';
import { AlertTriangle, OctagonAlert } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { activityAbbr, activityStyle } from './activityStyle';
import { cellKey, describeCell } from './cells';
import { dayLabelLong, hhmm, toMin } from './time';
import type { Activity, Coverage, CoverageBlock, Finding, ScheduleEmployee, Shift } from './types';

const ROW_H = 32;
const HEAD_H = 28;
const COV_H = 44;
const NAME_W = 200;
const BLOCK_W = 44;

export function DayView({
  date,
  employees,
  shiftsByCell,
  findingsByCell,
  activities,
  coverage,
  coverageState,
  onOpen,
}: {
  date: string;
  employees: ScheduleEmployee[];
  shiftsByCell: ReadonlyMap<string, Shift>;
  findingsByCell: ReadonlyMap<string, Finding[]>;
  activities: ReadonlyMap<string, Activity>;
  coverage: Coverage | undefined;
  coverageState: 'loading' | 'error' | 'ok';
  onOpen: (employeeId: string, date: string) => void;
}) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState(0);
  const pending = useRef(false);
  const blocks = coverage?.blocks ?? [];
  const t0 = blocks.length ? toMin((blocks[0] as CoverageBlock).start) : 0;
  const t1 = blocks.length ? toMin((blocks[blocks.length - 1] as CoverageBlock).end) : 0;
  const pxPerMin = blocks.length ? (blocks.length * BLOCK_W) / Math.max(1, t1 - t0) : 0;
  const timeW = blocks.length * BLOCK_W;
  const maxCap = Math.max(1, ...blocks.map((b) => b.capacity_count));

  // eslint-disable-next-line react-hooks/incompatible-library -- TanStack Virtual no es memoizable por el compilador
  const rowV = useVirtualizer({
    count: employees.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_H,
    overscan: 8,
    scrollMargin: HEAD_H + COV_H,
    scrollPaddingStart: HEAD_H + COV_H,
  });
  useEffect(() => {
    rowV.measure();
  }, [rowV, employees]);
  useEffect(() => {
    if (!pending.current) return;
    const el = rootRef.current?.querySelector<HTMLElement>(`[data-r="${active}"]`);
    if (el) {
      pending.current = false;
      el.focus({ preventScroll: true });
    }
  });

  const move = (r: number) => {
    const n = Math.max(0, Math.min(employees.length - 1, r));
    pending.current = true;
    setActive(n);
    rowV.scrollToIndex(n);
  };
  const onKeyDown = (e: KeyboardEvent) => {
    switch (e.key) {
      case 'ArrowDown':
        move(active + 1);
        break;
      case 'ArrowUp':
        move(active - 1);
        break;
      case 'PageDown':
        move(active + 10);
        break;
      case 'PageUp':
        move(active - 10);
        break;
      case 'Home':
        move(0);
        break;
      case 'End':
        move(employees.length - 1);
        break;
      case 'Enter': {
        const emp = employees[active];
        if (emp) onOpen(emp.id, date);
        break;
      }
      default:
        return;
    }
    e.preventDefault();
  };

  const totalW = NAME_W + timeW;
  return (
    <div className="space-y-2">
      {coverageState === 'error' ? (
        <p role="alert" className="text-sm text-danger-text">
          No se pudo cargar la cobertura de este día.
        </p>
      ) : null}
      {coverageState === 'ok' && blocks.length === 0 ? (
        <p role="status" className="text-sm text-muted">
          El calendario no tiene horario de apertura este día (cerrado): no hay franjas que mostrar.
        </p>
      ) : null}
      <div
        ref={scrollRef}
        className="relative overflow-auto rounded-md border border-border-strong bg-surface"
        style={{ height: 'clamp(300px, calc(100vh - 22rem), 900px)', contain: 'strict' }}
      >
        <div
          ref={rootRef}
          role="grid"
          aria-label={`Vista de día ${dayLabelLong(date)}`}
          aria-rowcount={employees.length + 2}
          onKeyDown={onKeyDown}
          style={{ width: totalW, minWidth: '100%' }}
        >
          <div
            role="row"
            aria-rowindex={1}
            className="sticky top-0 z-20 flex border-b border-border bg-surface text-xs font-medium"
            style={{ height: HEAD_H, width: totalW }}
          >
            <div
              role="columnheader"
              className="sticky left-0 z-30 flex items-center border-r border-border-strong bg-surface px-2"
              style={{ width: NAME_W }}
            >
              Empleado
            </div>
            {blocks.map((b, i) => (
              <div
                key={b.start}
                role="columnheader"
                className="flex items-center justify-center border-r border-border"
                style={{ width: BLOCK_W }}
              >
                {i % 2 === 0 ? hhmm(b.start) : <span className="sr-only">{hhmm(b.start)}</span>}
              </div>
            ))}
          </div>
          <div
            role="row"
            aria-rowindex={2}
            aria-label="Cobertura"
            className="sticky z-20 flex border-b border-border-strong bg-bg"
            style={{ top: HEAD_H, height: COV_H, width: totalW }}
          >
            <div
              role="rowheader"
              className="sticky left-0 z-30 flex flex-col justify-center border-r border-border-strong bg-bg px-2 text-xs"
              style={{ width: NAME_W }}
            >
              <span className="font-medium">Cobertura</span>
              <span className="text-muted">personas (+parciales)</span>
            </div>
            {coverageState === 'loading' ? (
              <span className="px-2 text-xs text-muted">Cargando cobertura…</span>
            ) : null}
            {blocks.map((b) => (
              <div
                key={b.start}
                role="gridcell"
                aria-label={`${hhmm(b.start)}–${hhmm(b.end)}: ${b.capacity_count} personas cubren el bloque, ${b.partial_count} parciales`}
                className="relative flex flex-col items-center justify-end border-r border-border pb-0.5 text-xs leading-tight"
                style={{ width: BLOCK_W }}
              >
                <span
                  aria-hidden="true"
                  className="absolute bottom-0 left-0 w-full bg-sky/40"
                  style={{ height: `${(b.capacity_count / maxCap) * 100}%` }}
                />
                <span className="relative font-semibold" aria-hidden="true">
                  {b.capacity_count}
                </span>
                <span className="relative text-muted" aria-hidden="true">
                  {b.partial_count > 0 ? `+${b.partial_count}` : '\u00a0'}
                </span>
              </div>
            ))}
          </div>

          <div className="relative" style={{ height: rowV.getTotalSize(), width: totalW }}>
            {rowV.getVirtualItems().map((r) => {
              const emp = employees[r.index];
              if (!emp) return null;
              const key = cellKey(emp.id, date);
              const shift = shiftsByCell.get(key);
              const fs = findingsByCell.get(key);
              const hasErr = fs?.some((f) => f.severity === 'error');
              return (
                <div
                  key={r.key}
                  role="row"
                  aria-rowindex={r.index + 3}
                  className="absolute left-0 flex border-b border-border"
                  style={{ top: r.start - HEAD_H - COV_H, height: r.size, width: totalW }}
                >
                  <div
                    role="rowheader"
                    data-r={r.index}
                    tabIndex={active === r.index ? 0 : -1}
                    aria-label={describeCell(emp.display_name, date, shift, fs, activities, false)}
                    onFocus={() => setActive(r.index)}
                    onClick={() => onOpen(emp.id, date)}
                    className="sticky left-0 z-10 flex cursor-pointer items-center gap-1 overflow-hidden border-r border-border-strong bg-surface px-2 text-xs whitespace-nowrap"
                    style={{ width: NAME_W, height: r.size }}
                  >
                    <span className="truncate">{emp.display_name}</span>
                    {!emp.in_unit ? (
                      <span className="shrink-0 rounded-sm border border-warning-text px-1 text-[10px] text-warning-text">
                        fuera de unidad
                      </span>
                    ) : null}
                    {fs?.length ? (
                      hasErr ? (
                        <OctagonAlert
                          aria-hidden="true"
                          className="size-3.5 shrink-0 text-danger-text"
                        />
                      ) : (
                        <AlertTriangle
                          aria-hidden="true"
                          className="size-3.5 shrink-0 text-warning-text"
                        />
                      )
                    ) : null}
                  </div>
                  <div
                    role="gridcell"
                    className="relative"
                    style={{ width: timeW }}
                    aria-hidden="true"
                  >
                    {shift ? (
                      <>
                        <span
                          className="absolute top-1.5 h-[calc(100%-12px)] rounded-sm bg-border ring-1 ring-border-strong"
                          style={{
                            left: (toMin(shift.start_time) - t0) * pxPerMin,
                            width: (toMin(shift.end_time) - toMin(shift.start_time)) * pxPerMin,
                          }}
                        />
                        {shift.activities.map((a, i) => {
                          const act = activities.get(a.activity_id);
                          return (
                            <span
                              key={a.id ?? i}
                              title={`${act?.name ?? ''} ${hhmm(a.start_time)}–${hhmm(a.end_time)}`}
                              className="absolute top-1.5 flex h-[calc(100%-12px)] items-center justify-center overflow-hidden rounded-sm text-[10px] font-semibold text-white"
                              style={{
                                left: (toMin(a.start_time) - t0) * pxPerMin,
                                width: (toMin(a.end_time) - toMin(a.start_time)) * pxPerMin,
                                ...activityStyle(act),
                              }}
                            >
                              {activityAbbr(act)}
                            </span>
                          );
                        })}
                      </>
                    ) : null}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}
