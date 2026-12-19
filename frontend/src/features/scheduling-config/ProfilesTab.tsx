import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Badge, Button, EmptyState, ErrorState, Input, LoadingState } from '../../shared/ui';
import { Table, TBody, TD, TH, THead, TR } from '../../shared/ui';
import { createWorkProfile, KEYS, listWorkProfiles, updateWorkProfile } from './api';
import { Checkbox, EditorPanel, Field, ReasonField, SaveError, serverFieldErrors } from './form';
import { ListHeader } from './ListHeader';
import { formatHm } from './time';
import type { WorkProfile } from './types';

const FIELDS = new Set(['code', 'name', 'paid_minutes', 'meal_minutes', 'break_minutes']);

function parseMinutes(v: string): number | null {
  return /^\d+$/.test(v.trim()) ? Number(v.trim()) : null;
}

function MinutesField({
  label,
  value,
  onChange,
  error,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  error?: string | null;
}) {
  const n = parseMinutes(value);
  return (
    <Field label={label} error={error} hint={n !== null ? `= ${formatHm(n)}` : undefined}>
      {(p) => (
        <Input
          {...p}
          inputMode="numeric"
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
      )}
    </Field>
  );
}

function ProfileEditor({
  item,
  readOnly,
  onClose,
}: {
  item: WorkProfile | null;
  readOnly: boolean;
  onClose: () => void;
}) {
  const qc = useQueryClient();
  const [code, setCode] = useState(item?.code ?? '');
  const [name, setName] = useState(item?.name ?? '');
  const [paid, setPaid] = useState(String(item?.paid_minutes ?? 480));
  const [meal, setMeal] = useState(String(item?.meal_minutes ?? 0));
  const [brk, setBrk] = useState(String(item?.break_minutes ?? 0));
  const [active, setActive] = useState(item?.active ?? true);
  const [reason, setReason] = useState('');
  const [tried, setTried] = useState(false);

  const m = useMutation({
    mutationFn: () => {
      const common = {
        name: name.trim(),
        paid_minutes: Number(paid),
        meal_minutes: Number(meal),
        break_minutes: Number(brk),
        active,
        reason: reason.trim() || undefined,
      };
      return item
        ? updateWorkProfile(item.id, { ...common, revision: item.revision })
        : createWorkProfile({ ...common, code: code.trim() });
    },
    onSuccess: async () => {
      await qc.invalidateQueries({ queryKey: KEYS.profiles });
      onClose();
    },
  });
  const reload = () => {
    void qc.invalidateQueries({ queryKey: KEYS.profiles });
    onClose();
  };
  const server = serverFieldErrors(m.error, (f) => FIELDS.has(f));
  const p = parseMinutes(paid);
  const e = {
    code: !item && !code.trim() ? 'El código es obligatorio.' : null,
    name: !name.trim() ? 'El nombre es obligatorio.' : null,
    paid: p === null || p <= 0 || p > 1440 ? 'Indica minutos retribuidos entre 1 y 1440.' : null,
    meal: parseMinutes(meal) === null ? 'Indica minutos (0 o más).' : null,
    brk: parseMinutes(brk) === null ? 'Indica minutos (0 o más).' : null,
  };
  const invalid = Object.values(e).some(Boolean);
  const show = (v: string | null) => (tried ? v : null);

  return (
    <EditorPanel
      title={item ? `Perfil: ${item.name}` : 'Nuevo perfil de jornada'}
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
        <MinutesField
          label="Minutos retribuidos"
          value={paid}
          onChange={setPaid}
          error={show(e.paid) ?? server.byField.paid_minutes}
        />
        <MinutesField
          label="Minutos de almuerzo"
          value={meal}
          onChange={setMeal}
          error={show(e.meal) ?? server.byField.meal_minutes}
        />
        <MinutesField
          label="Descanso (informativo, lo toma el gestor)"
          value={brk}
          onChange={setBrk}
          error={show(e.brk) ?? server.byField.break_minutes}
        />
      </div>
      <Checkbox label="Activo" checked={active} onChange={setActive} />
      <ReasonField value={reason} onChange={setReason} />
      <SaveError error={m.error} onReload={reload} rest={server.rest} />
    </EditorPanel>
  );
}

export function ProfilesTab({ canWrite }: { canWrite: boolean }) {
  const q = useQuery({
    queryKey: KEYS.profiles,
    queryFn: ({ signal }) => listWorkProfiles(signal),
  });
  const [editing, setEditing] = useState<WorkProfile | 'new' | null>(null);
  return (
    <div>
      <ListHeader
        title="Perfiles de jornada"
        canWrite={canWrite}
        newLabel="Nuevo perfil"
        onNew={() => setEditing('new')}
      />
      {editing ? (
        <ProfileEditor
          key={editing === 'new' ? 'new' : `${editing.id}-${editing.revision}`}
          item={editing === 'new' ? null : editing}
          readOnly={!canWrite}
          onClose={() => setEditing(null)}
        />
      ) : null}
      {q.isPending ? (
        <LoadingState label="Cargando perfiles…" />
      ) : q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : q.data.length === 0 ? (
        <EmptyState title="Sin perfiles" hint="Aún no hay perfiles de jornada." />
      ) : (
        <Table aria-label="Perfiles de jornada">
          <THead>
            <TR>
              <TH>Código</TH>
              <TH>Nombre</TH>
              <TH>Retribuidos</TH>
              <TH>Almuerzo</TH>
              <TH>Descanso (informativo)</TH>
              <TH>Estado</TH>
              <TH>
                <span className="sr-only">Acciones</span>
              </TH>
            </TR>
          </THead>
          <TBody>
            {q.data.map((w) => (
              <TR key={w.id}>
                <TD>
                  <code>{w.code}</code>
                </TD>
                <TD>{w.name}</TD>
                <TD>{formatHm(w.paid_minutes)}</TD>
                <TD>{formatHm(w.meal_minutes)}</TD>
                <TD>{formatHm(w.break_minutes)}</TD>
                <TD>
                  <Badge tone={w.active ? 'success' : 'neutral'}>
                    {w.active ? 'Activo' : 'Inactivo'}
                  </Badge>
                </TD>
                <TD>
                  <Button
                    size="sm"
                    onClick={() => setEditing(w)}
                    aria-label={`${canWrite ? 'Editar' : 'Ver'} ${w.name}`}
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
