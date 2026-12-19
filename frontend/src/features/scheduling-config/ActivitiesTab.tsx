import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';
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
import { createActivity, KEYS, listActivities, updateActivity } from './api';
import { ColorSwatch } from './ColorSwatch';
import { Checkbox, EditorPanel, Field, ReasonField, SaveError, serverFieldErrors } from './form';
import { COLOR_TOKENS, KIND_LABELS } from './labels';
import { ListHeader } from './ListHeader';
import type { Activity, ActivityKind } from './types';
import { ACTIVITY_KINDS } from './types';

const FIELDS = new Set([
  'code',
  'name',
  'kind',
  'is_paid',
  'counts_toward_capacity',
  'color_token',
]);

function ActivityEditor({
  item,
  readOnly,
  onClose,
}: {
  item: Activity | null;
  readOnly: boolean;
  onClose: () => void;
}) {
  const qc = useQueryClient();
  const [code, setCode] = useState(item?.code ?? '');
  const [name, setName] = useState(item?.name ?? '');
  const [kind, setKind] = useState<ActivityKind>(item?.kind ?? 'work');
  const [paid, setPaid] = useState(item?.is_paid ?? true);
  const [capacity, setCapacity] = useState(item?.counts_toward_capacity ?? false);
  const [color, setColor] = useState(item?.color_token ?? COLOR_TOKENS[3]?.token ?? 'primary');
  const [active, setActive] = useState(item?.active ?? true);
  const [reason, setReason] = useState('');
  const [tried, setTried] = useState(false);
  const heading = useRef<HTMLHeadingElement>(null);

  const m = useMutation({
    mutationFn: () => {
      const r = reason.trim() || undefined;
      const common = {
        name: name.trim(),
        kind,
        is_paid: paid,
        counts_toward_capacity: capacity,
        color_token: color,
        active,
        reason: r,
      };
      return item
        ? updateActivity(item.id, { ...common, revision: item.revision })
        : createActivity({ ...common, code: code.trim() });
    },
    onSuccess: async () => {
      await qc.invalidateQueries({ queryKey: KEYS.activities });
      onClose();
    },
  });
  const reload = () => {
    void qc.invalidateQueries({ queryKey: KEYS.activities });
    onClose();
  };
  const server = serverFieldErrors(m.error, (f) => FIELDS.has(f));
  const errors = {
    code: tried && !item && !code.trim() ? 'El código es obligatorio.' : null,
    name: tried && !name.trim() ? 'El nombre es obligatorio.' : null,
  };
  const invalid = !!errors.code || !!errors.name || (!item && !code.trim()) || !name.trim();
  const letter = (code || name).trim().charAt(0).toUpperCase();

  return (
    <EditorPanel
      title={item ? `Actividad: ${item.name}` : 'Nueva actividad'}
      readOnly={readOnly}
      pending={m.isPending}
      headingRef={heading}
      onCancel={onClose}
      onSubmit={() => {
        setTried(true);
        if (!invalid) m.mutate();
      }}
    >
      <div className="grid gap-4 sm:grid-cols-2">
        <Field
          label="Código"
          error={errors.code ?? server.byField.code}
          hint={item ? 'El código no se puede cambiar.' : undefined}
        >
          {(p) => (
            <Input
              {...p}
              value={code}
              disabled={!!item}
              onChange={(e) => setCode(e.target.value)}
            />
          )}
        </Field>
        <Field label="Nombre" error={errors.name ?? server.byField.name}>
          {(p) => <Input {...p} value={name} onChange={(e) => setName(e.target.value)} />}
        </Field>
        <Field
          label="Tipo"
          error={server.byField.kind}
          hint="Código estable: no depende del color ni del nombre."
        >
          {(p) => (
            <Select {...p} value={kind} onChange={(e) => setKind(e.target.value as ActivityKind)}>
              {ACTIVITY_KINDS.map((k) => (
                <option key={k} value={k}>
                  {KIND_LABELS[k]}
                </option>
              ))}
            </Select>
          )}
        </Field>
        <Field label="Color" error={server.byField.color_token}>
          {(p) => (
            <Select {...p} value={color} onChange={(e) => setColor(e.target.value)}>
              {COLOR_TOKENS.map((c) => (
                <option key={c.token} value={c.token}>
                  {c.label}
                </option>
              ))}
            </Select>
          )}
        </Field>
      </div>
      <p className="flex items-center gap-2 text-sm">
        <span className="text-muted">Vista previa:</span>
        <ColorSwatch token={color} letter={letter} />
      </p>
      <div className="space-y-2">
        <Checkbox label="Retribuida" checked={paid} onChange={setPaid} />
        <Checkbox
          label="Cuenta para la capacidad"
          checked={capacity}
          onChange={setCapacity}
          hint="Se computa como persona disponible en la cobertura."
        />
        <Checkbox
          label="Activa"
          checked={active}
          onChange={setActive}
          hint="Las actividades no se borran: se desactivan."
        />
      </div>
      <ReasonField value={reason} onChange={setReason} />
      <SaveError error={m.error} onReload={reload} rest={server.rest} />
    </EditorPanel>
  );
}

export function ActivitiesTab({ canWrite }: { canWrite: boolean }) {
  const q = useQuery({
    queryKey: KEYS.activities,
    queryFn: ({ signal }) => listActivities(signal),
  });
  const [editing, setEditing] = useState<Activity | 'new' | null>(null);
  return (
    <div>
      <ListHeader
        title="Actividades"
        canWrite={canWrite}
        newLabel="Nueva actividad"
        onNew={() => setEditing('new')}
      />
      {editing ? (
        <ActivityEditor
          key={editing === 'new' ? 'new' : `${editing.id}-${editing.revision}`}
          item={editing === 'new' ? null : editing}
          readOnly={!canWrite}
          onClose={() => setEditing(null)}
        />
      ) : null}
      {q.isPending ? (
        <LoadingState label="Cargando actividades…" />
      ) : q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : q.data.length === 0 ? (
        <EmptyState title="Sin actividades" hint="Aún no hay actividades en el catálogo." />
      ) : (
        <Table aria-label="Actividades">
          <THead>
            <TR>
              <TH>Código</TH>
              <TH>Nombre</TH>
              <TH>Tipo</TH>
              <TH>Retribuida</TH>
              <TH>Capacidad</TH>
              <TH>Color</TH>
              <TH>Estado</TH>
              <TH>
                <span className="sr-only">Acciones</span>
              </TH>
            </TR>
          </THead>
          <TBody>
            {q.data.map((a) => (
              <TR key={a.id}>
                <TD>
                  <code>{a.code}</code>
                </TD>
                <TD>{a.name}</TD>
                <TD>{KIND_LABELS[a.kind] ?? a.kind}</TD>
                <TD>{a.is_paid ? 'Sí' : 'No'}</TD>
                <TD>{a.counts_toward_capacity ? 'Sí' : 'No'}</TD>
                <TD>
                  <ColorSwatch token={a.color_token} letter={a.code.charAt(0)} />
                </TD>
                <TD>
                  <Badge tone={a.active ? 'success' : 'neutral'}>
                    {a.active ? 'Activa' : 'Inactiva'}
                  </Badge>
                </TD>
                <TD>
                  <Button
                    size="sm"
                    onClick={() => setEditing(a)}
                    aria-label={`${canWrite ? 'Editar' : 'Ver'} ${a.name}`}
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
