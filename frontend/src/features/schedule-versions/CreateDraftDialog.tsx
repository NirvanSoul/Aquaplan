import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import type { FormEvent } from 'react';
import { Link } from 'react-router';
import { describeMutationError, fieldErrors } from '../../shared/api/errorMessages';
import type { OrgUnit } from '../../shared/api/types';
import { formatDate, todayIso } from '../../shared/lib/dates';
import {
  Banner,
  Button,
  Dialog,
  DialogClose,
  DialogContent,
  Input,
  Label,
  Select,
} from '../../shared/ui';
import { createSchedule, listSchedules, SCHEDULES_KEY } from './api';
import { KIND_LABELS, lastDay, SKIP_LABELS, STATUS_LABELS } from './labels';
import type { CreateScheduleResponse, VersionKind } from './types';

function FieldError({ id, msg }: { id: string; msg?: string | null }) {
  return msg ? (
    <p id={id} className="mt-1 text-sm font-medium text-danger-text">
      {msg}
    </p>
  ) : null;
}

export function CreateDraftDialog({
  units,
  defaultUnitId,
  onOpenChange,
}: {
  units: OrgUnit[];
  defaultUnitId?: string;
  onOpenChange: (open: boolean) => void;
}) {
  const qc = useQueryClient();
  const [unitId, setUnitId] = useState(defaultUnitId ?? '');
  const [start, setStart] = useState(todayIso());
  const [days, setDays] = useState('7');
  const [kind, setKind] = useState<VersionKind>('plan');
  const [label, setLabel] = useState('');
  const [copyFrom, setCopyFrom] = useState('');
  const [reason, setReason] = useState('');
  const [tried, setTried] = useState(false);
  const [result, setResult] = useState<CreateScheduleResponse | null>(null);

  const candidates = useQuery({
    queryKey: [...SCHEDULES_KEY, 'copy-candidates', unitId],
    queryFn: ({ signal }) => listSchedules({ unit_id: unitId }, signal),
    enabled: !!unitId,
  });
  const copyOptions = (candidates.data ?? []).filter((v) => v.status !== 'discarded');

  const daysN = /^\d+$/.test(days.trim()) ? Number(days) : NaN;
  const errors = {
    unit: !unitId ? 'Elige una unidad.' : null,
    start: !start ? 'Indica el primer día.' : null,
    days: !(daysN >= 1 && daysN <= 42) ? 'Indica entre 1 y 42 días.' : null,
    label: !label.trim() ? 'La etiqueta es obligatoria.' : null,
  };
  const invalid = Object.values(errors).some(Boolean);
  const mut = useMutation({
    mutationFn: () =>
      createSchedule({
        unit_id: unitId,
        period_start: start,
        days: daysN,
        kind,
        label: label.trim(),
        copy_from_version_id: copyFrom || undefined,
        reason: reason.trim() || undefined,
      }),
    onSuccess: async (res) => {
      await qc.invalidateQueries({ queryKey: SCHEDULES_KEY });
      setResult({ ...res, skipped: res.skipped ?? [] });
    },
  });
  const server = fieldErrors(mut.error);
  const srv = (f: string) => server.find((x) => x.field === f)?.message;
  const shown = (k: keyof typeof errors, f: string) => (tried ? errors[k] : null) ?? srv(f);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    setTried(true);
    if (!invalid && !mut.isPending) mut.mutate();
  };

  const err = (id: string, msg: string | null | undefined) =>
    msg ? { 'aria-invalid': true as const, 'aria-describedby': id } : {};

  if (result) {
    const groups = new Map<string, number>();
    for (const s of result.skipped) groups.set(s.code, (groups.get(s.code) ?? 0) + 1);
    return (
      <Dialog open onOpenChange={onOpenChange}>
        <DialogContent title="Borrador creado">
          <div className="space-y-4">
            <Banner tone="success" className="rounded-md">
              Borrador «{result.version.label}» creado ({formatDate(result.version.period_start)} –{' '}
              {formatDate(lastDay(result.version.period_end_exclusive))}).
            </Banner>
            {result.skipped.length > 0 ? (
              <Banner tone="warning" className="rounded-md">
                <p className="font-medium">
                  Copia parcial: se omitieron {result.skipped.length} turnos.
                </p>
                <ul className="mt-1 list-disc pl-4 text-sm">
                  {[...groups].map(([code, n]) => (
                    <li key={code}>
                      {SKIP_LABELS[code] ?? code}: {n}
                    </li>
                  ))}
                </ul>
              </Banner>
            ) : copyFrom ? (
              <p className="text-sm text-muted">Copia completa: no se omitió ningún turno.</p>
            ) : null}
            <div className="flex justify-end gap-2">
              <DialogClose asChild>
                <Button>Cerrar</Button>
              </DialogClose>
              <Button asChild variant="primary">
                <Link to={`/horarios/${result.version.id}`}>Abrir en el editor</Link>
              </Button>
            </div>
          </div>
        </DialogContent>
      </Dialog>
    );
  }

  return (
    <Dialog open onOpenChange={onOpenChange}>
      <DialogContent
        title="Nuevo borrador de horario"
        description="Crea un borrador para una unidad y un periodo, opcionalmente copiando otra versión."
      >
        <form onSubmit={submit} noValidate className="space-y-3">
          <div>
            <Label htmlFor="cd-unit">Unidad</Label>
            <Select
              id="cd-unit"
              value={unitId}
              onChange={(e) => {
                setUnitId(e.target.value);
                setCopyFrom('');
              }}
              {...err('cd-unit-e', shown('unit', 'unit_id'))}
            >
              <option value="">Elegir…</option>
              {units.map((u) => (
                <option key={u.id} value={u.id}>
                  {u.name}
                </option>
              ))}
            </Select>
            <FieldError id="cd-unit-e" msg={shown('unit', 'unit_id')} />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <Label htmlFor="cd-start">Primer día</Label>
              <Input
                id="cd-start"
                type="date"
                value={start}
                onChange={(e) => setStart(e.target.value)}
                {...err('cd-start-e', shown('start', 'period_start'))}
              />
              <FieldError id="cd-start-e" msg={shown('start', 'period_start')} />
            </div>
            <div>
              <Label htmlFor="cd-days">Días (1–42)</Label>
              <Input
                id="cd-days"
                inputMode="numeric"
                value={days}
                onChange={(e) => setDays(e.target.value)}
                {...err('cd-days-e', shown('days', 'days'))}
              />
              <FieldError id="cd-days-e" msg={shown('days', 'days')} />
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <Label htmlFor="cd-kind">Tipo</Label>
              <Select
                id="cd-kind"
                value={kind}
                onChange={(e) => setKind(e.target.value as VersionKind)}
              >
                {(Object.keys(KIND_LABELS) as VersionKind[]).map((k) => (
                  <option key={k} value={k}>
                    {KIND_LABELS[k]}
                  </option>
                ))}
              </Select>
            </div>
            <div>
              <Label htmlFor="cd-label">Etiqueta</Label>
              <Input
                id="cd-label"
                value={label}
                onChange={(e) => setLabel(e.target.value)}
                {...err('cd-label-e', shown('label', 'label'))}
              />
              <FieldError id="cd-label-e" msg={shown('label', 'label')} />
            </div>
          </div>
          <div>
            <Label htmlFor="cd-copy">Copiar de (opcional)</Label>
            <Select
              id="cd-copy"
              value={copyFrom}
              disabled={!unitId}
              onChange={(e) => setCopyFrom(e.target.value)}
            >
              <option value="">Sin copia (borrador vacío)</option>
              {copyOptions.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.label} · {formatDate(v.period_start)} · {STATUS_LABELS[v.status]}
                </option>
              ))}
            </Select>
            <p className="mt-1 text-sm text-muted">
              Las fechas se desplazan al nuevo inicio; se omiten personas fuera de la unidad y
              fechas fuera del periodo.
            </p>
          </div>
          <div>
            <Label htmlFor="cd-reason">Motivo (opcional)</Label>
            <Input
              id="cd-reason"
              value={reason}
              maxLength={500}
              onChange={(e) => setReason(e.target.value)}
            />
          </div>
          {mut.error ? (
            <Banner tone="danger" className="rounded-md">
              <p className="font-medium">{describeMutationError(mut.error)}</p>
              {server.filter((f) => !['unit_id', 'period_start', 'days', 'label'].includes(f.field))
                .length ? (
                <ul className="mt-1 list-disc pl-4 text-sm">
                  {server
                    .filter((f) => !['unit_id', 'period_start', 'days', 'label'].includes(f.field))
                    .map((f) => (
                      <li key={f.field + f.message}>
                        {f.field}: {f.message}
                      </li>
                    ))}
                </ul>
              ) : null}
            </Banner>
          ) : null}
          <div className="flex justify-end gap-2">
            <DialogClose asChild>
              <Button>Cancelar</Button>
            </DialogClose>
            <Button type="submit" variant="primary" disabled={mut.isPending}>
              {mut.isPending ? 'Creando…' : 'Crear borrador'}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
