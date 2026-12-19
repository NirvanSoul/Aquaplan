import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';
import {
  Badge,
  Button,
  EmptyState,
  ErrorState,
  Input,
  LoadingState,
  Select,
} from '../../shared/ui';
import { Table, TBody, TD, TH, THead, TR } from '../../shared/ui';
import {
  createShiftTemplate,
  KEYS,
  listActivities,
  listShiftTemplates,
  listWorkProfiles,
  updateShiftTemplate,
} from './api';
import { Checkbox, EditorPanel, Field, ReasonField, SaveError, serverFieldErrors } from './form';
import { MODALITY_LABELS } from './labels';
import { ListHeader } from './ListHeader';
import { checkActivityRows } from './time';
import type { Activity, Modality, ShiftTemplate, WorkProfile } from './types';

const FIELDS = new Set(['code', 'name', 'start_time', 'end_time', 'work_profile_id', 'modality']);
const ROW_RE = /^activities\[(\d+)\]/;

interface Row {
  key: number;
  activity_id: string;
  start: string;
  end: string;
}

function TemplateEditor({
  item,
  readOnly,
  onClose,
  activities,
  profiles,
}: {
  item: ShiftTemplate | null;
  readOnly: boolean;
  onClose: () => void;
  activities: Activity[];
  profiles: WorkProfile[];
}) {
  const qc = useQueryClient();
  const [code, setCode] = useState(item?.code ?? '');
  const [name, setName] = useState(item?.name ?? '');
  const [start, setStart] = useState(item?.start_time ?? '08:30');
  const [end, setEnd] = useState(item?.end_time ?? '17:30');
  const [profile, setProfile] = useState(item?.work_profile_id ?? '');
  const [modality, setModality] = useState<string>(item?.modality ?? '');
  const [active, setActive] = useState(item?.active ?? true);
  const [nextKey, setNextKey] = useState(item?.activities.length ?? 0);
  const [rows, setRows] = useState<Row[]>(
    (item?.activities ?? []).map((a, i) => ({
      key: i,
      activity_id: a.activity_id,
      start: a.start_time,
      end: a.end_time,
    })),
  );
  const [reason, setReason] = useState('');
  const [tried, setTried] = useState(false);

  const m = useMutation({
    mutationFn: () => {
      const common = {
        name: name.trim(),
        start_time: start,
        end_time: end,
        work_profile_id: profile || null,
        modality: (modality || null) as Modality | null,
        active,
        activities: rows.map((r) => ({
          activity_id: r.activity_id,
          start_time: r.start,
          end_time: r.end,
        })),
        reason: reason.trim() || undefined,
      };
      return item
        ? updateShiftTemplate(item.id, { ...common, revision: item.revision })
        : createShiftTemplate({ ...common, code: code.trim() });
    },
    onSuccess: async () => {
      await qc.invalidateQueries({ queryKey: KEYS.templates });
      onClose();
    },
  });
  const reload = () => {
    void qc.invalidateQueries({ queryKey: KEYS.templates });
    onClose();
  };
  const server = serverFieldErrors(m.error, (f) => FIELDS.has(f) || ROW_RE.test(f));
  const check = checkActivityRows(
    { start, end },
    rows.map((r) => ({ start: r.start, end: r.end })),
  );
  const serverRow = (i: number) =>
    Object.entries(server.byField)
      .filter(([f]) => ROW_RE.exec(f)?.[1] === String(i))
      .map(([, msg]) => msg)[0] ?? null;
  const e = {
    code: !item && !code.trim() ? 'El código es obligatorio.' : null,
    name: !name.trim() ? 'El nombre es obligatorio.' : null,
  };
  const rowMissing = rows.some((r) => !r.activity_id);
  const invalid =
    !!e.code || !!e.name || !!check.container || check.rows.some(Boolean) || rowMissing;
  const show = (v: string | null) => (tried ? v : null);
  // Los errores de solape/rango se muestran en vivo: son estructurales y se corrigen al editar.
  const liveRowErr = (i: number) =>
    check.rows[i] ?? (tried && !rows[i]?.activity_id ? 'Elige una actividad.' : null);

  const setRow = (i: number, patch: Partial<Row>) =>
    setRows((rs) => rs.map((r, k) => (k === i ? { ...r, ...patch } : r)));

  return (
    <EditorPanel
      title={item ? `Plantilla: ${item.name}` : 'Nueva plantilla de turno'}
      readOnly={readOnly}
      pending={m.isPending}
      onCancel={onClose}
      onSubmit={() => {
        setTried(true);
        if (!invalid) m.mutate();
      }}
    >
      <div className="grid gap-4 sm:grid-cols-2">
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
        <Field label="Hora de inicio" error={check.container ?? server.byField.start_time}>
          {(c) => (
            <Input {...c} type="time" value={start} onChange={(ev) => setStart(ev.target.value)} />
          )}
        </Field>
        <Field label="Hora de fin" error={server.byField.end_time}>
          {(c) => (
            <Input {...c} type="time" value={end} onChange={(ev) => setEnd(ev.target.value)} />
          )}
        </Field>
        <Field label="Perfil de jornada (opcional)" error={server.byField.work_profile_id}>
          {(c) => (
            <Select {...c} value={profile} onChange={(ev) => setProfile(ev.target.value)}>
              <option value="">Sin perfil</option>
              {profiles.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </Select>
          )}
        </Field>
        <Field label="Modalidad (opcional)" error={server.byField.modality}>
          {(c) => (
            <Select {...c} value={modality} onChange={(ev) => setModality(ev.target.value)}>
              <option value="">Sin modalidad</option>
              {(Object.keys(MODALITY_LABELS) as Modality[]).map((k) => (
                <option key={k} value={k}>
                  {MODALITY_LABELS[k]}
                </option>
              ))}
            </Select>
          )}
        </Field>
      </div>

      <fieldset className="space-y-2 rounded-md border border-border p-3">
        <legend className="px-1 text-sm font-semibold">Actividades de la plantilla</legend>
        {rows.length === 0 ? (
          <p className="text-sm text-muted">
            Sin actividades: el tiempo del turno cuenta como trabajo sin especificar.
          </p>
        ) : null}
        {rows.map((r, i) => {
          const err = liveRowErr(i) ?? serverRow(i);
          return (
            <div
              key={r.key}
              role="group"
              aria-label={`Fila de actividad ${i + 1}`}
              className="grid items-start gap-2 sm:grid-cols-[1fr_8rem_8rem_auto]"
            >
              <Field label={`Actividad ${i + 1}`} error={err}>
                {(c) => (
                  <Select
                    {...c}
                    value={r.activity_id}
                    onChange={(ev) => setRow(i, { activity_id: ev.target.value })}
                  >
                    <option value="">Elegir…</option>
                    {activities
                      .filter((a) => a.active || a.id === r.activity_id)
                      .map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.name}
                        </option>
                      ))}
                  </Select>
                )}
              </Field>
              <Field label={`Inicio ${i + 1}`}>
                {(c) => (
                  <Input
                    {...c}
                    type="time"
                    value={r.start}
                    onChange={(ev) => setRow(i, { start: ev.target.value })}
                  />
                )}
              </Field>
              <Field label={`Fin ${i + 1}`}>
                {(c) => (
                  <Input
                    {...c}
                    type="time"
                    value={r.end}
                    onChange={(ev) => setRow(i, { end: ev.target.value })}
                  />
                )}
              </Field>
              <Button
                className="mt-6"
                size="icon"
                aria-label={`Quitar actividad ${i + 1}`}
                onClick={() => setRows((rs) => rs.filter((_, k) => k !== i))}
              >
                <Trash2 aria-hidden="true" className="size-4" />
              </Button>
            </div>
          );
        })}
        <Button
          size="sm"
          onClick={() => {
            setRows((rs) => [...rs, { key: nextKey, activity_id: '', start, end }]);
            setNextKey((k) => k + 1);
          }}
        >
          <Plus aria-hidden="true" className="size-4" />
          Añadir actividad
        </Button>
      </fieldset>

      <Checkbox label="Activa" checked={active} onChange={setActive} />
      <ReasonField value={reason} onChange={setReason} />
      <SaveError error={m.error} onReload={reload} rest={server.rest} />
    </EditorPanel>
  );
}

export function TemplatesTab({ canWrite }: { canWrite: boolean }) {
  const q = useQuery({
    queryKey: KEYS.templates,
    queryFn: ({ signal }) => listShiftTemplates(signal),
  });
  const acts = useQuery({
    queryKey: KEYS.activities,
    queryFn: ({ signal }) => listActivities(signal),
  });
  const profs = useQuery({
    queryKey: KEYS.profiles,
    queryFn: ({ signal }) => listWorkProfiles(signal),
  });
  const [editing, setEditing] = useState<ShiftTemplate | 'new' | null>(null);
  const profileName = (id: string | null) => profs.data?.find((p) => p.id === id)?.name ?? '—';
  const ready = acts.data && profs.data;
  return (
    <div>
      <ListHeader
        title="Plantillas de turno"
        canWrite={canWrite}
        newLabel="Nueva plantilla"
        onNew={() => setEditing('new')}
      />
      {editing && ready ? (
        <TemplateEditor
          key={editing === 'new' ? 'new' : `${editing.id}-${editing.revision}`}
          item={editing === 'new' ? null : editing}
          readOnly={!canWrite}
          onClose={() => setEditing(null)}
          activities={acts.data!}
          profiles={profs.data!}
        />
      ) : null}
      {q.isPending ? (
        <LoadingState label="Cargando plantillas…" />
      ) : q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : q.data.length === 0 ? (
        <EmptyState title="Sin plantillas" hint="Aún no hay plantillas de turno." />
      ) : (
        <Table aria-label="Plantillas de turno">
          <THead>
            <TR>
              <TH>Código</TH>
              <TH>Nombre</TH>
              <TH>Horario</TH>
              <TH>Perfil</TH>
              <TH>Modalidad</TH>
              <TH>Actividades</TH>
              <TH>Estado</TH>
              <TH>
                <span className="sr-only">Acciones</span>
              </TH>
            </TR>
          </THead>
          <TBody>
            {q.data.map((t) => (
              <TR key={t.id}>
                <TD>
                  <code>{t.code}</code>
                </TD>
                <TD>{t.name}</TD>
                <TD>
                  {t.start_time}–{t.end_time}
                </TD>
                <TD>{profileName(t.work_profile_id ?? null)}</TD>
                <TD>{t.modality ? (MODALITY_LABELS[t.modality] ?? t.modality) : '—'}</TD>
                <TD>{t.activities.length}</TD>
                <TD>
                  <Badge tone={t.active ? 'success' : 'neutral'}>
                    {t.active ? 'Activa' : 'Inactiva'}
                  </Badge>
                </TD>
                <TD>
                  <Button
                    size="sm"
                    disabled={!ready}
                    onClick={() => setEditing(t)}
                    aria-label={`${canWrite ? 'Editar' : 'Ver'} ${t.name}`}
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
