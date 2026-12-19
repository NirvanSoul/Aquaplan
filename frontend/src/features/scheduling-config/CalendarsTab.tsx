import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { Button, EmptyState, ErrorState, Input, LoadingState } from '../../shared/ui';
import { Table, TBody, TD, TH, THead, TR } from '../../shared/ui';
import { formatDate, formatValidity, todayIso } from '../../shared/lib/dates';
import { createCalendar, KEYS, listCalendars, updateCalendar } from './api';
import { Checkbox, EditorPanel, Field, ReasonField, SaveError, serverFieldErrors } from './form';
import { WEEKDAYS } from './labels';
import { ListHeader } from './ListHeader';
import { toMinutes } from './time';
import type {
  Calendar,
  CalendarException,
  CalendarHourInput as CalendarHour,
  CalendarHourRow,
} from './types';

const FIELDS = new Set(['code', 'name', 'timezone', 'effective_from']);
const HOURS_RE = /^hours\[(\d+)\]/;
const EXC_RE = /^exceptions\[(\d+)\]/;

interface DayState {
  open: boolean;
  opens: string;
  closes: string;
}
interface ExcRow {
  key: number;
  on_date: string;
  is_closed: boolean;
  opens: string;
  closes: string;
  note: string;
}

/** Filas vigentes (sin fin de vigencia) en forma de entrada; el resto es histórico de solo lectura. */
function currentHours(rows: CalendarHourRow[]): CalendarHour[] {
  return rows
    .filter((h) => !h.valid_to)
    .map((h) => ({ weekday: h.weekday, opens_at: h.opens_at, closes_at: h.closes_at }));
}

function initialDays(hours: CalendarHour[]): DayState[] {
  return WEEKDAYS.map((d) => {
    const h = hours.find((x) => x.weekday === d.iso);
    return { open: !!h, opens: h?.opens_at ?? '08:30', closes: h?.closes_at ?? '18:30' };
  });
}
function daysToHours(days: DayState[]): CalendarHour[] {
  return days.flatMap((d, i) =>
    d.open ? [{ weekday: WEEKDAYS[i]!.iso, opens_at: d.opens, closes_at: d.closes }] : [],
  );
}
const sameHours = (a: CalendarHour[], b: CalendarHour[]) => JSON.stringify(a) === JSON.stringify(b);
const sortHours = (h: CalendarHour[]) => [...h].sort((a, b) => a.weekday - b.weekday);

function CalendarEditor({
  item,
  readOnly,
  onClose,
}: {
  item: Calendar | null;
  readOnly: boolean;
  onClose: () => void;
}) {
  const qc = useQueryClient();
  const originalHours = sortHours(currentHours(item?.hours ?? []));
  const [code, setCode] = useState(item?.code ?? '');
  const [name, setName] = useState(item?.name ?? '');
  const [tz, setTz] = useState(item?.timezone ?? '');
  const [days, setDays] = useState<DayState[]>(initialDays(originalHours));
  const [effective, setEffective] = useState(todayIso());
  const [excs, setExcs] = useState<ExcRow[]>(
    (item?.exceptions ?? []).map((x, i) => ({
      key: i,
      on_date: x.on_date,
      is_closed: x.is_closed,
      opens: x.opens_at ?? '08:30',
      closes: x.closes_at ?? '18:30',
      note: x.note ?? '',
    })),
  );
  const [nextKey, setNextKey] = useState(item?.exceptions.length ?? 0);
  const [reason, setReason] = useState('');
  const [tried, setTried] = useState(false);

  const historyRows = (item?.hours ?? []).filter((h) => !!h.valid_to);
  const hours = daysToHours(days);
  const hoursChanged = !item || !sameHours(hours, originalHours);

  const m = useMutation({
    mutationFn: () => {
      const exceptions: CalendarException[] = excs.map((x) => ({
        on_date: x.on_date,
        is_closed: x.is_closed,
        opens_at: x.is_closed ? null : x.opens,
        closes_at: x.is_closed ? null : x.closes,
        note: x.note.trim() || null,
      }));
      const common = {
        name: name.trim(),
        timezone: tz.trim(),
        exceptions,
        reason: reason.trim() || undefined,
      };
      const withHours = hoursChanged ? { hours, effective_from: effective } : {};
      return item
        ? updateCalendar(item.id, { ...common, ...withHours, revision: item.revision })
        : createCalendar({ ...common, code: code.trim(), hours, effective_from: effective });
    },
    onSuccess: async () => {
      await qc.invalidateQueries({ queryKey: KEYS.calendars });
      onClose();
    },
  });
  const reload = () => {
    void qc.invalidateQueries({ queryKey: KEYS.calendars });
    onClose();
  };
  const server = serverFieldErrors(
    m.error,
    (f) => FIELDS.has(f) || HOURS_RE.test(f) || EXC_RE.test(f),
  );
  const serverIdx = (re: RegExp, i: number) =>
    Object.entries(server.byField)
      .filter(([f]) => re.exec(f)?.[1] === String(i))
      .map(([, v]) => v)[0] ?? null;

  const dayErr = (d: DayState) => {
    if (!d.open) return null;
    const o = toMinutes(d.opens);
    const c = toMinutes(d.closes);
    if (o === null || c === null) return 'Indica apertura y cierre.';
    return c <= o ? 'El cierre debe ser posterior a la apertura.' : null;
  };
  const excErr = (x: ExcRow) => {
    if (!x.on_date) return 'Indica la fecha.';
    if (x.is_closed) return null;
    const o = toMinutes(x.opens);
    const c = toMinutes(x.closes);
    if (o === null || c === null) return 'Indica apertura y cierre.';
    return c <= o ? 'El cierre debe ser posterior a la apertura.' : null;
  };
  const e = {
    code: !item && !code.trim() ? 'El código es obligatorio.' : null,
    name: !name.trim() ? 'El nombre es obligatorio.' : null,
    tz: !tz.trim() ? 'La zona horaria es obligatoria (p. ej. Europe/Madrid).' : null,
    eff: hoursChanged && !effective ? 'Indica desde cuándo rigen las nuevas horas.' : null,
  };
  const invalid =
    Object.values(e).some(Boolean) || days.some((d) => dayErr(d)) || excs.some((x) => excErr(x));
  const show = (v: string | null) => (tried ? v : null);
  const setDay = (i: number, p: Partial<DayState>) =>
    setDays((ds) => ds.map((d, k) => (k === i ? { ...d, ...p } : d)));
  const setExc = (i: number, p: Partial<ExcRow>) =>
    setExcs((xs) => xs.map((x, k) => (k === i ? { ...x, ...p } : x)));

  return (
    <EditorPanel
      title={item ? `Calendario: ${item.name}` : 'Nuevo calendario'}
      readOnly={readOnly}
      pending={m.isPending}
      onCancel={onClose}
      onSubmit={() => {
        setTried(true);
        if (!invalid) m.mutate();
      }}
    >
      <div className="grid gap-4 sm:grid-cols-3">
        <Field label="Código" error={show(e.code) ?? server.byField.code}>
          {(c) => (
            <Input
              {...c}
              value={code}
              disabled={!!item}
              onChange={(ev) => setCode(ev.target.value)}
            />
          )}
        </Field>
        <Field label="Nombre" error={show(e.name) ?? server.byField.name}>
          {(c) => <Input {...c} value={name} onChange={(ev) => setName(ev.target.value)} />}
        </Field>
        <Field
          label="Zona horaria (IANA)"
          error={show(e.tz) ?? server.byField.timezone}
          hint="Ejemplo: Europe/Madrid. El servidor la valida."
        >
          {(c) => <Input {...c} value={tz} onChange={(ev) => setTz(ev.target.value)} />}
        </Field>
      </div>

      <fieldset className="space-y-2 rounded-md border border-border p-3">
        <legend className="px-1 text-sm font-semibold">Horario semanal</legend>
        <p className="text-sm text-muted">Un día sin marcar como abierto se considera cerrado.</p>
        {WEEKDAYS.map((d, i) => {
          const st = days[i]!;
          const err = dayErr(st);
          return (
            <div
              key={d.iso}
              role="group"
              aria-label={d.label}
              className="grid items-start gap-2 sm:grid-cols-[9rem_8rem_8rem]"
            >
              <div className="pt-2">
                <Checkbox
                  label={`${d.label}: abierto`}
                  checked={st.open}
                  onChange={(v) => setDay(i, { open: v })}
                />
              </div>
              <Field
                label={`Apertura ${d.label}`}
                error={(tried ? err : null) ?? serverIdx(HOURS_RE, i)}
              >
                {(c) => (
                  <Input
                    {...c}
                    type="time"
                    disabled={!st.open}
                    value={st.opens}
                    onChange={(ev) => setDay(i, { opens: ev.target.value })}
                  />
                )}
              </Field>
              <Field label={`Cierre ${d.label}`}>
                {(c) => (
                  <Input
                    {...c}
                    type="time"
                    disabled={!st.open}
                    value={st.closes}
                    onChange={(ev) => setDay(i, { closes: ev.target.value })}
                  />
                )}
              </Field>
            </div>
          );
        })}
        {hoursChanged && item ? (
          <p className="text-sm font-medium text-warning-text">
            Has cambiado las horas: se aplicarán desde la fecha indicada y no alteran el histórico.
          </p>
        ) : null}
        {hoursChanged ? (
          <Field
            label="Vigente desde"
            error={show(e.eff) ?? server.byField.effective_from}
            className="max-w-xs"
          >
            {(c) => (
              <Input
                {...c}
                type="date"
                value={effective}
                onChange={(ev) => setEffective(ev.target.value)}
              />
            )}
          </Field>
        ) : null}
      </fieldset>

      {historyRows.length > 0 ? (
        <details className="rounded-md border border-border p-3">
          <summary className="cursor-pointer text-sm font-semibold">
            Histórico de horas (solo lectura)
          </summary>
          <ul className="mt-2 space-y-1 text-sm">
            {historyRows.map((h) => (
              <li key={`${h.weekday}-${h.valid_from}`}>
                {WEEKDAYS[h.weekday - 1]?.label ?? h.weekday} {h.opens_at}–{h.closes_at} ·{' '}
                {formatValidity(h.valid_from, h.valid_to)}
              </li>
            ))}
          </ul>
        </details>
      ) : null}

      <fieldset className="space-y-2 rounded-md border border-border p-3">
        <legend className="px-1 text-sm font-semibold">Excepciones por fecha</legend>
        {excs.length === 0 ? <p className="text-sm text-muted">Sin excepciones.</p> : null}
        {excs.map((x, i) => (
          <div
            key={x.key}
            role="group"
            aria-label={`Excepción ${i + 1}`}
            className="grid items-start gap-2 sm:grid-cols-[9rem_auto_7rem_7rem_1fr_auto]"
          >
            <Field
              label={`Fecha ${i + 1}`}
              error={(tried ? excErr(x) : null) ?? serverIdx(EXC_RE, i)}
            >
              {(c) => (
                <Input
                  {...c}
                  type="date"
                  value={x.on_date}
                  onChange={(ev) => setExc(i, { on_date: ev.target.value })}
                />
              )}
            </Field>
            <div className="pt-7">
              <Checkbox
                label={`Cerrado ${i + 1}`}
                checked={x.is_closed}
                onChange={(v) => setExc(i, { is_closed: v })}
              />
            </div>
            <Field label={`Apertura ${i + 1}`}>
              {(c) => (
                <Input
                  {...c}
                  type="time"
                  disabled={x.is_closed}
                  value={x.opens}
                  onChange={(ev) => setExc(i, { opens: ev.target.value })}
                />
              )}
            </Field>
            <Field label={`Cierre ${i + 1}`}>
              {(c) => (
                <Input
                  {...c}
                  type="time"
                  disabled={x.is_closed}
                  value={x.closes}
                  onChange={(ev) => setExc(i, { closes: ev.target.value })}
                />
              )}
            </Field>
            <Field label={`Nota ${i + 1}`}>
              {(c) => (
                <Input
                  {...c}
                  value={x.note}
                  onChange={(ev) => setExc(i, { note: ev.target.value })}
                />
              )}
            </Field>
            <Button
              className="mt-6"
              size="icon"
              aria-label={`Quitar excepción ${i + 1}`}
              onClick={() => setExcs((xs) => xs.filter((_, k) => k !== i))}
            >
              <Trash2 aria-hidden="true" className="size-4" />
            </Button>
          </div>
        ))}
        <Button
          size="sm"
          onClick={() => {
            setExcs((xs) => [
              ...xs,
              {
                key: nextKey,
                on_date: '',
                is_closed: true,
                opens: '08:30',
                closes: '18:30',
                note: '',
              },
            ]);
            setNextKey((k) => k + 1);
          }}
        >
          <Plus aria-hidden="true" className="size-4" />
          Añadir excepción
        </Button>
      </fieldset>

      <ReasonField value={reason} onChange={setReason} />
      <SaveError error={m.error} onReload={reload} rest={server.rest} />
    </EditorPanel>
  );
}

function summarize(rows: CalendarHourRow[]): string {
  const hours = currentHours(rows);
  if (hours.length === 0) return 'Cerrado todos los días';
  return sortHours(hours)
    .map(
      (h) =>
        `${WEEKDAYS[h.weekday - 1]?.label.slice(0, 3) ?? h.weekday} ${h.opens_at}–${h.closes_at}`,
    )
    .join(' · ');
}

export function CalendarsTab({ canWrite }: { canWrite: boolean }) {
  const q = useQuery({ queryKey: KEYS.calendars, queryFn: ({ signal }) => listCalendars(signal) });
  const [editing, setEditing] = useState<Calendar | 'new' | null>(null);
  return (
    <div>
      <ListHeader
        title="Calendarios"
        canWrite={canWrite}
        newLabel="Nuevo calendario"
        onNew={() => setEditing('new')}
      />
      {editing ? (
        <CalendarEditor
          key={editing === 'new' ? 'new' : `${editing.id}-${editing.revision}`}
          item={editing === 'new' ? null : editing}
          readOnly={!canWrite}
          onClose={() => setEditing(null)}
        />
      ) : null}
      {q.isPending ? (
        <LoadingState label="Cargando calendarios…" />
      ) : q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : q.data.length === 0 ? (
        <EmptyState title="Sin calendarios" hint="Aún no hay calendarios." />
      ) : (
        <Table aria-label="Calendarios">
          <THead>
            <TR>
              <TH>Código</TH>
              <TH>Nombre</TH>
              <TH>Zona horaria</TH>
              <TH>Horario</TH>
              <TH>Excepciones</TH>
              <TH>
                <span className="sr-only">Acciones</span>
              </TH>
            </TR>
          </THead>
          <TBody>
            {q.data.map((c) => (
              <TR key={c.id}>
                <TD>
                  <code>{c.code}</code>
                </TD>
                <TD>{c.name}</TD>
                <TD>{c.timezone}</TD>
                <TD>{summarize(c.hours)}</TD>
                <TD>
                  {c.exceptions.length
                    ? c.exceptions.map((x) => formatDate(x.on_date)).join(', ')
                    : '—'}
                </TD>
                <TD>
                  <Button
                    size="sm"
                    onClick={() => setEditing(c)}
                    aria-label={`${canWrite ? 'Editar' : 'Ver'} ${c.name}`}
                  >
                    {canWrite ? 'Editar' : 'Ver'}
                  </Button>
                </TD>
              </TR>
            ))}
          </TBody>
        </Table>
      )}
    </div>
  );
}
