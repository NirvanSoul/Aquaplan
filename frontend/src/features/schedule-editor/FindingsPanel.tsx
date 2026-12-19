import { useVirtualizer } from '@tanstack/react-virtual';
import { memo, useMemo, useRef } from 'react';
import { FindingLine } from './FindingList';
import { dayLabel } from './time';
import type { Finding, ScheduleEmployee, Shift } from './types';

interface Props {
  findings: Finding[];
  employees: ReadonlyMap<string, ScheduleEmployee>;
  shiftsById: ReadonlyMap<string, Shift>;
  onGo: (employeeId: string, date: string | null) => void;
  loading: boolean;
}

const EST_H = 58;

/** Lista virtualizada: con miles de hallazgos solo se pintan los visibles. */
function VirtualFindings({
  list,
  employees,
  shiftsById,
  onGo,
}: { list: Finding[] } & Pick<Props, 'employees' | 'shiftsById' | 'onGo'>) {
  const ref = useRef<HTMLDivElement>(null);
  // eslint-disable-next-line react-hooks/incompatible-library -- TanStack Virtual no es memoizable por el compilador
  const v = useVirtualizer({
    count: list.length,
    getScrollElement: () => ref.current,
    estimateSize: () => EST_H,
    overscan: 6,
  });
  return (
    <div
      ref={ref}
      className="max-h-72 overflow-auto"
      style={{ contain: 'strict', height: Math.min(288, list.length * EST_H) }}
    >
      <ul className="relative" style={{ height: v.getTotalSize() }}>
        {v.getVirtualItems().map((it) => {
          const f = list[it.index] as Finding;
          const shift = f.shift_id ? shiftsById.get(f.shift_id) : undefined;
          const empId = f.employee_id ?? shift?.employee_id ?? null;
          const emp = empId ? employees.get(empId) : undefined;
          const date = shift?.work_date ?? f.work_date ?? null;
          return (
            <li
              key={it.key}
              data-index={it.index}
              ref={v.measureElement}
              className="absolute top-0 left-0 w-full pb-1"
              style={{ transform: `translateY(${it.start}px)` }}
            >
              <button
                type="button"
                disabled={!empId}
                onClick={() => empId && onGo(empId, date)}
                className="motion-color w-full cursor-pointer rounded-sm border border-border px-2 py-1 text-left hover:bg-info-soft disabled:cursor-default"
              >
                <FindingLine f={f} />
                {emp ? (
                  <span className="block pl-5 text-xs text-muted">
                    {emp.display_name}
                    {date ? `, ${dayLabel(date)}` : ''} — ir a la celda
                  </span>
                ) : null}
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

export const FindingsPanel = memo(function FindingsPanel({
  findings,
  employees,
  shiftsById,
  onGo,
  loading,
}: Props) {
  const groups = useMemo(() => {
    const errors: Finding[] = [];
    const warnings: Finding[] = [];
    for (const f of findings) (f.severity === 'error' ? errors : warnings).push(f);
    return [
      { title: 'Errores', list: errors },
      { title: 'Avisos', list: warnings },
    ];
  }, [findings]);
  return (
    <aside aria-label="Hallazgos de la versión" className="w-72 shrink-0 space-y-3 text-sm">
      <h2 className="font-semibold text-primary">
        Hallazgos <span className="font-normal text-muted">({findings.length})</span>
      </h2>
      {loading ? <p className="text-muted">Cargando hallazgos…</p> : null}
      {!loading && findings.length === 0 ? <p className="text-muted">Sin hallazgos.</p> : null}
      {groups.map((g) =>
        g.list.length ? (
          <section key={g.title} aria-label={g.title}>
            <h3 className="mb-1 font-medium">
              {g.title} ({g.list.length})
            </h3>
            <VirtualFindings
              list={g.list}
              employees={employees}
              shiftsById={shiftsById}
              onGo={onGo}
            />
          </section>
        ) : null,
      )}
    </aside>
  );
});
