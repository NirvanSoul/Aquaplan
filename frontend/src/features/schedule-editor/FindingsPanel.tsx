import { useMemo } from 'react';
import { dayLabel } from './time';
import { FindingLine } from './FindingList';
import type { Finding, ScheduleEmployee, Shift } from './types';

export function FindingsPanel({
  findings,
  employees,
  shiftsById,
  onGo,
  loading,
}: {
  findings: Finding[];
  employees: ReadonlyMap<string, ScheduleEmployee>;
  shiftsById: ReadonlyMap<string, Shift>;
  onGo: (employeeId: string, date: string | null) => void;
  loading: boolean;
}) {
  const groups = useMemo(
    () => [
      { title: 'Errores', list: findings.filter((f) => f.severity === 'error') },
      { title: 'Avisos', list: findings.filter((f) => f.severity === 'warning') },
    ],
    [findings],
  );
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
            <ul className="max-h-64 space-y-1 overflow-auto">
              {g.list.map((f, i) => {
                const shift = f.shift_id ? shiftsById.get(f.shift_id) : undefined;
                const empId = f.employee_id ?? shift?.employee_id ?? null;
                const emp = empId ? employees.get(empId) : undefined;
                const date = shift?.work_date ?? null;
                return (
                  <li key={`${f.code}-${i}`}>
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
          </section>
        ) : null,
      )}
    </aside>
  );
}
