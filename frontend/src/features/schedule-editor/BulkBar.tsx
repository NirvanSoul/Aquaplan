import { useId, useMemo, useState } from 'react';
import { ApiError } from '../../shared/api/client';
import { describeMutationError } from '../../shared/api/errorMessages';
import { Banner, Button, Dialog, DialogContent, Label, Select } from '../../shared/ui';
import { useBulkShifts } from './api';
import { cellKey, splitKey } from './cells';
import { dayLabel } from './time';
import type { BulkResult, OnExisting, Shift, ShiftTemplate } from './types';

const SKIP_REASON: Record<string, string> = {
  existing_shift: 'ya tenía turno',
  shift_exists: 'ya tenía turno',
  employee_not_in_unit: 'la persona no pertenece a la unidad en esa fecha',
  date_outside_period: 'fecha fuera del periodo',
  shift_overlap: 'solapa con otro turno',
};
const skipReason = (code: string) => SKIP_REASON[code] ?? `motivo: ${code}`;

/** Expande la selección al producto cartesiano empleados × fechas que exige el contrato. */
export function expandSelection(selected: ReadonlySet<string>) {
  const emps = new Set<string>();
  const dates = new Set<string>();
  for (const k of selected) {
    const [e, d] = splitKey(k);
    emps.add(e);
    dates.add(d);
  }
  return { employeeIds: [...emps].sort(), dates: [...dates].sort() };
}

export function BulkBar({
  scheduleId,
  selected,
  shiftsByCell,
  names,
  templates,
  onClear,
}: {
  scheduleId: string;
  selected: ReadonlySet<string>;
  shiftsByCell: ReadonlyMap<string, Shift>;
  names: ReadonlyMap<string, string>;
  templates: ShiftTemplate[];
  onClear: () => void;
}) {
  const id = useId();
  const [tpl, setTpl] = useState('');
  const [onExisting, setOnExisting] = useState<OnExisting>('skip');
  const [confirm, setConfirm] = useState(false);
  const [result, setResult] = useState<BulkResult | null>(null);
  const bulk = useBulkShifts(scheduleId);

  const { employeeIds, dates } = useMemo(() => expandSelection(selected), [selected]);
  const total = employeeIds.length * dates.length;
  const existing = useMemo(() => {
    let n = 0;
    for (const e of employeeIds) for (const d of dates) if (shiftsByCell.has(cellKey(e, d))) n++;
    return n;
  }, [employeeIds, dates, shiftsByCell]);
  const expanded = total !== selected.size;
  const template = templates.find((t) => t.id === tpl);
  const err = bulk.error instanceof ApiError ? bulk.error : null;

  const run = () =>
    bulk.mutate(
      { template_id: tpl, employee_ids: employeeIds, dates, on_existing: onExisting },
      {
        onSuccess: (r) => {
          setConfirm(false);
          setResult(r);
          onClear();
        },
      },
    );

  return (
    <>
      {selected.size > 0 ? (
        <section
          aria-label="Edición en bloque"
          className="motion-fade-in flex flex-wrap items-end gap-3 rounded-md border border-sky-strong bg-info-soft px-3 py-2"
        >
          <p className="text-sm font-medium" aria-live="polite">
            {selected.size} {selected.size === 1 ? 'celda seleccionada' : 'celdas seleccionadas'}
          </p>
          <div className="w-64">
            <Label htmlFor={`${id}-t`}>Plantilla a aplicar</Label>
            <Select id={`${id}-t`} value={tpl} onChange={(e) => setTpl(e.target.value)}>
              <option value="">Elegir plantilla…</option>
              {templates
                .filter((t) => t.active)
                .map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
            </Select>
          </div>
          <fieldset className="flex gap-3 text-sm">
            <legend className="mb-1 text-sm font-medium">Si ya hay turno</legend>
            <label className="flex items-center gap-1">
              <input
                type="radio"
                name={`${id}-oe`}
                checked={onExisting === 'skip'}
                onChange={() => setOnExisting('skip')}
              />
              Omitir
            </label>
            <label className="flex items-center gap-1">
              <input
                type="radio"
                name={`${id}-oe`}
                checked={onExisting === 'replace'}
                onChange={() => setOnExisting('replace')}
              />
              Reemplazar
            </label>
          </fieldset>
          <Button variant="primary" disabled={!tpl} onClick={() => setConfirm(true)}>
            Aplicar plantilla…
          </Button>
          <Button variant="ghost" onClick={onClear}>
            Limpiar selección
          </Button>
        </section>
      ) : null}

      <Dialog open={confirm} onOpenChange={(o) => !bulk.isPending && setConfirm(o)}>
        <DialogContent
          title="Confirmar edición en bloque"
          description="La operación es atómica: si falla, no se aplica ningún cambio."
        >
          <div className="space-y-3 text-sm">
            <p>
              Se aplicará <strong>{template?.name}</strong> a {employeeIds.length}{' '}
              {employeeIds.length === 1 ? 'persona' : 'personas'} × {dates.length}{' '}
              {dates.length === 1 ? 'fecha' : 'fechas'} (
              {dates.length
                ? `${dayLabel(dates[0] as string)}${dates.length > 1 ? ' … ' + dayLabel(dates[dates.length - 1] as string) : ''}`
                : ''}
              ) = <strong>{total} turnos</strong>.
            </p>
            <p>
              {existing} {existing === 1 ? 'ya tiene' : 'ya tienen'} turno y se{' '}
              <strong>{onExisting === 'replace' ? 'reemplazarán' : 'omitirán'}</strong>;{' '}
              {total - existing} se crearán.
            </p>
            {expanded ? (
              <Banner tone="warning">
                La selección no es rectangular: el contrato aplica todas las combinaciones de
                personas y fechas ({total} frente a {selected.size} celdas marcadas).
              </Banner>
            ) : null}
            {err ? <Banner tone="danger">{describeMutationError(err)}</Banner> : null}
            <div className="flex justify-end gap-2">
              <Button onClick={() => setConfirm(false)} disabled={bulk.isPending}>
                Cancelar
              </Button>
              <Button
                variant={onExisting === 'replace' ? 'danger' : 'primary'}
                onClick={run}
                disabled={bulk.isPending}
              >
                {bulk.isPending ? 'Aplicando…' : `Aplicar a ${total} turnos`}
              </Button>
            </div>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={!!result} onOpenChange={(o) => !o && setResult(null)}>
        <DialogContent title="Resultado de la edición en bloque">
          {result ? (
            <div className="space-y-3 text-sm">
              <ul className="list-disc pl-5">
                <li>Creados: {result.created}</li>
                <li>Reemplazados: {result.replaced}</li>
                <li>Omitidos: {result.skipped.length}</li>
              </ul>
              {result.skipped.length > 0 ? (
                <div className="max-h-48 overflow-auto rounded-md border border-border p-2">
                  <ul className="space-y-0.5">
                    {result.skipped.map((s) => (
                      <li key={`${s.employee_id}${s.work_date}`}>
                        {names.get(s.employee_id) ?? s.employee_id}, {dayLabel(s.work_date)}:{' '}
                        {skipReason(s.code)}
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
              <div className="flex justify-end">
                <Button variant="primary" onClick={() => setResult(null)}>
                  Cerrar
                </Button>
              </div>
            </div>
          ) : null}
        </DialogContent>
      </Dialog>
    </>
  );
}
