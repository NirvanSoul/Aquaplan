import { Plus, Trash2 } from 'lucide-react';
import { useId, useMemo, useState } from 'react';
import { ApiError } from '../../shared/api/client';
import { describeMutationError } from '../../shared/api/errorMessages';
import { Banner, Button, Input, Label, Select } from '../../shared/ui';
import { Sheet, SheetContent } from '../../shared/ui/Sheet';
import { useSaveShift } from './api';
import { FindingList } from './FindingList';
import { dayLabelLong, hhmm, toMin } from './time';
import type {
  Activity,
  Finding,
  Modality,
  ScheduleEmployee,
  Shift,
  ShiftBody,
  ShiftTemplate,
} from './types';

export const NOTE_MAX = 200;

interface Row {
  uid: number;
  activity_id: string;
  start_time: string;
  end_time: string;
}

/** Comprobaciones locales de integridad (el servidor valida siempre; esto solo adelanta el mensaje). */
export function validateLocal(
  start: string,
  end: string,
  note: string,
  rows: Pick<Row, 'activity_id' | 'start_time' | 'end_time'>[],
): string[] {
  const errs: string[] = [];
  if (
    [start, end, ...rows.flatMap((r) => [r.start_time, r.end_time])].some((t) => toMin(t) >= 1440)
  )
    errs.push('La hora 24:00 no es válida: usa 23:59 como máximo.');
  const s = toMin(start);
  const e = toMin(end);
  if (!(e > s)) errs.push('La hora de fin debe ser posterior a la de inicio.');
  if (note.length > NOTE_MAX) errs.push(`La nota supera ${NOTE_MAX} caracteres.`);
  const sorted = [...rows].sort((a, b) => toMin(a.start_time) - toMin(b.start_time));
  sorted.forEach((r, i) => {
    if (!r.activity_id) errs.push('Cada actividad necesita un tipo.');
    if (!(toMin(r.end_time) > toMin(r.start_time)))
      errs.push('Una actividad tiene el fin anterior o igual al inicio.');
    else if (e > s && (toMin(r.start_time) < s || toMin(r.end_time) > e))
      errs.push('Una actividad queda fuera del turno.');
    const next = sorted[i + 1];
    if (next && toMin(next.start_time) < toMin(r.end_time)) errs.push('Hay actividades solapadas.');
  });
  return [...new Set(errs)];
}

let uidSeq = 0;
const toRows = (acts: { activity_id: string; start_time: string; end_time: string }[]): Row[] =>
  acts.map((a) => ({
    uid: ++uidSeq,
    activity_id: a.activity_id,
    start_time: hhmm(a.start_time),
    end_time: hhmm(a.end_time),
  }));

export interface ShiftEditorProps {
  scheduleId: string;
  employee: ScheduleEmployee;
  date: string;
  shift: Shift | undefined;
  activities: Activity[];
  templates: ShiftTemplate[];
  findings: Finding[];
  readOnly: boolean;
  onClose: () => void;
  onReload: () => Promise<unknown>;
  onDelete: (shift: Shift) => void;
}

export function ShiftEditor(props: ShiftEditorProps) {
  const [saved, setSaved] = useState<Finding[] | null>(null);
  const { employee, date, shift, onClose } = props;
  return (
    <Sheet open onOpenChange={(o) => !o && onClose()}>
      <SheetContent
        title={shift ? 'Editar turno' : 'Nuevo turno'}
        description={`${employee.display_name} · ${dayLabelLong(date)}`}
      >
        {saved ? (
          <div className="space-y-3">
            <Banner tone="success">Turno guardado.</Banner>
            <FindingList findings={saved} />
            <Button onClick={onClose}>Cerrar</Button>
          </div>
        ) : (
          <ShiftForm
            key={`${shift?.id ?? 'new'}:${shift?.revision ?? 0}`}
            {...props}
            onSaved={(f) => (f.length ? setSaved(f) : onClose())}
          />
        )}
      </SheetContent>
    </Sheet>
  );
}

function ShiftForm({
  scheduleId,
  employee,
  date,
  shift,
  activities,
  templates,
  findings,
  readOnly,
  onReload,
  onDelete,
  onSaved,
}: ShiftEditorProps & { onSaved: (f: Finding[]) => void }) {
  const id = useId();
  const [start, setStart] = useState(shift ? hhmm(shift.start_time) : '08:30');
  const [end, setEnd] = useState(shift ? hhmm(shift.end_time) : '17:30');
  const [modality, setModality] = useState<Modality>(shift?.modality ?? 'onsite');
  const [note, setNote] = useState(shift?.note ?? '');
  const [rows, setRows] = useState<Row[]>(() => toRows(shift?.activities ?? []));
  const [templateId, setTemplateId] = useState<string | null>(shift?.template_id ?? null);
  const [tplPick, setTplPick] = useState('');
  const [tried, setTried] = useState(false);
  const save = useSaveShift(scheduleId);
  const actMap = useMemo(() => new Map(activities.map((a) => [a.id, a])), [activities]);
  const selectable = activities.filter((a) => a.active || rows.some((r) => r.activity_id === a.id));

  const localErrors = validateLocal(start, end, note, rows);
  const apiErr = save.error instanceof ApiError ? save.error : null;
  const conflict = apiErr?.code === 'revision_conflict';
  const invalid = apiErr?.code === 'validation_failed';
  const rawFindings = apiErr?.details.findings;
  const serverFindings: Finding[] = Array.isArray(rawFindings) ? (rawFindings as Finding[]) : [];

  const applyTemplate = () => {
    const t = templates.find((x) => x.id === tplPick);
    if (!t) return;
    setStart(hhmm(t.start_time));
    setEnd(hhmm(t.end_time));
    if (t.modality) setModality(t.modality);
    setRows(toRows(t.activities));
    setTemplateId(t.id);
  };
  const patchRow = (uid: number, p: Partial<Row>) =>
    setRows((rs) => rs.map((r) => (r.uid === uid ? { ...r, ...p } : r)));

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    setTried(true);
    if (localErrors.length || readOnly) return;
    const body: ShiftBody = {
      employee_id: employee.id,
      work_date: date,
      start_time: start,
      end_time: end,
      modality,
      note: note.trim() === '' ? null : note,
      template_id: templateId,
      activities: rows.map((r) => ({
        activity_id: r.activity_id,
        start_time: r.start_time,
        end_time: r.end_time,
      })),
    };
    save.mutate(
      { shiftId: shift?.id ?? null, body, revision: shift?.revision },
      { onSuccess: (res) => onSaved(res.findings ?? []) },
    );
  };

  const serverErrors = shift ? findings.filter((f) => f.severity === 'error') : [];
  return (
    <form onSubmit={submit} className="flex flex-1 flex-col gap-4" noValidate>
      {readOnly ? (
        <Banner tone="info">Solo lectura: este horario no se puede modificar.</Banner>
      ) : null}
      {conflict ? (
        <Banner
          tone="danger"
          action={
            <Button
              size="sm"
              onClick={() => {
                save.reset();
                void onReload();
              }}
            >
              Recargar turno
            </Button>
          }
        >
          Otra persona modificó este turno. Recarga el turno para ver la versión actual; tus cambios
          no guardados se descartarán.
        </Banner>
      ) : apiErr ? (
        <Banner tone="danger">
          <p className="font-medium">
            {invalid
              ? 'El servidor rechazó el turno por las reglas de validación.'
              : apiErr.code === 'validation_error'
                ? 'Datos del turno no válidos.'
                : describeMutationError(apiErr)}
          </p>
          {invalid ? <FindingList findings={serverFindings} /> : null}
          {apiErr.fields.length > 0 ? (
            <ul className="list-disc pl-5 text-sm">
              {apiErr.fields.map((f, i) => (
                <li key={i}>
                  {f.field ? <code>{f.field}</code> : null} {f.message}
                </li>
              ))}
            </ul>
          ) : null}
        </Banner>
      ) : null}

      <fieldset disabled={readOnly} className="space-y-3">
        <div className="flex items-end gap-2">
          <div className="flex-1">
            <Label htmlFor={`${id}-tpl`}>Plantilla</Label>
            <Select id={`${id}-tpl`} value={tplPick} onChange={(e) => setTplPick(e.target.value)}>
              <option value="">Elegir plantilla…</option>
              {templates
                .filter((t) => t.active)
                .map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name} ({hhmm(t.start_time)}–{hhmm(t.end_time)})
                  </option>
                ))}
            </Select>
          </div>
          <Button onClick={applyTemplate} disabled={!tplPick}>
            Aplicar plantilla
          </Button>
        </div>
        <div className="grid grid-cols-3 gap-3">
          <div>
            <Label htmlFor={`${id}-s`}>Inicio</Label>
            <Input
              id={`${id}-s`}
              type="time"
              value={start}
              onChange={(e) => setStart(e.target.value)}
            />
          </div>
          <div>
            <Label htmlFor={`${id}-e`}>Fin</Label>
            <Input
              id={`${id}-e`}
              type="time"
              value={end}
              onChange={(e) => setEnd(e.target.value)}
            />
          </div>
          <div>
            <Label htmlFor={`${id}-m`}>Modalidad</Label>
            <Select
              id={`${id}-m`}
              value={modality}
              onChange={(e) => setModality(e.target.value as Modality)}
            >
              <option value="onsite">Presencial</option>
              <option value="remote">Remoto</option>
            </Select>
          </div>
        </div>
        <div>
          <Label htmlFor={`${id}-n`}>Nota</Label>
          <Input
            id={`${id}-n`}
            value={note}
            maxLength={NOTE_MAX + 50}
            onChange={(e) => setNote(e.target.value)}
            aria-describedby={`${id}-nh`}
          />
          <p id={`${id}-nh`} className="mt-1 text-xs text-muted">
            {note.length}/{NOTE_MAX}. No incluyas datos sensibles ni médicos.
          </p>
        </div>

        <div>
          <div className="mb-1 flex items-center justify-between">
            <h3 className="text-sm font-medium">Actividades</h3>
            <Button
              size="sm"
              onClick={() =>
                setRows((rs) => [
                  ...rs,
                  {
                    uid: ++uidSeq,
                    activity_id: selectable[0]?.id ?? '',
                    start_time: start,
                    end_time: end,
                  },
                ])
              }
            >
              <Plus aria-hidden="true" className="size-4" /> Añadir actividad
            </Button>
          </div>
          {rows.length === 0 ? (
            <p className="text-sm text-muted">
              Sin actividades: el turno cuenta como trabajo sin especificar.
            </p>
          ) : null}
          <ul className="space-y-2">
            {rows.map((r, i) => (
              <li key={r.uid} className="grid grid-cols-[1fr_6rem_6rem_auto] items-end gap-2">
                <div>
                  <Label htmlFor={`${id}-a${r.uid}`}>Actividad {i + 1}</Label>
                  <Select
                    id={`${id}-a${r.uid}`}
                    value={r.activity_id}
                    onChange={(e) => patchRow(r.uid, { activity_id: e.target.value })}
                  >
                    {selectable.map((a) => (
                      <option key={a.id} value={a.id}>
                        {a.name}
                        {a.active ? '' : ' (inactiva)'}
                      </option>
                    ))}
                  </Select>
                </div>
                <div>
                  <Label htmlFor={`${id}-as${r.uid}`}>Inicio act. {i + 1}</Label>
                  <Input
                    id={`${id}-as${r.uid}`}
                    type="time"
                    value={r.start_time}
                    onChange={(e) => patchRow(r.uid, { start_time: e.target.value })}
                  />
                </div>
                <div>
                  <Label htmlFor={`${id}-ae${r.uid}`}>Fin act. {i + 1}</Label>
                  <Input
                    id={`${id}-ae${r.uid}`}
                    type="time"
                    value={r.end_time}
                    onChange={(e) => patchRow(r.uid, { end_time: e.target.value })}
                  />
                </div>
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={`Quitar actividad ${i + 1} (${actMap.get(r.activity_id)?.name ?? 'sin tipo'})`}
                  onClick={() => setRows((rs) => rs.filter((x) => x.uid !== r.uid))}
                >
                  <Trash2 aria-hidden="true" className="size-4" />
                </Button>
              </li>
            ))}
          </ul>
        </div>
      </fieldset>

      {tried && localErrors.length > 0 ? (
        <div
          role="alert"
          className="rounded-md border border-danger-text bg-danger-soft p-2 text-sm"
        >
          <ul className="list-disc pl-5">
            {localErrors.map((e) => (
              <li key={e}>{e}</li>
            ))}
          </ul>
        </div>
      ) : null}

      {findings.length > 0 ? (
        <section aria-label="Hallazgos del turno" className="space-y-1">
          <h3 className="text-sm font-medium">Hallazgos del servidor</h3>
          <FindingList findings={findings} />
          {serverErrors.length > 0 ? (
            <p className="text-xs text-muted">
              Los errores bloquean el guardado; los avisos son informativos.
            </p>
          ) : null}
        </section>
      ) : null}

      {!readOnly ? (
        <div className="mt-auto flex justify-between gap-2 border-t border-border pt-3">
          {shift ? (
            <Button variant="danger" onClick={() => onDelete(shift)}>
              Eliminar turno
            </Button>
          ) : (
            <span />
          )}
          <Button type="submit" variant="primary" disabled={save.isPending}>
            {save.isPending ? 'Guardando…' : 'Guardar turno'}
          </Button>
        </div>
      ) : null}
    </form>
  );
}
