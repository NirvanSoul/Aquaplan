import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { ApiError } from '../../shared/api/client';
import {
  archiveTeam,
  archiveUnit,
  createTeam,
  createUnit,
  moveUnit,
  updateUnit,
} from '../../shared/api/endpoints';
import type { OrgTeam, OrgUnit } from '../../shared/api/types';
import { todayIso } from '../../shared/lib/dates';
import { Button, Input, Label, Select } from '../../shared/ui';
import { FormDialog } from './FormDialog';

interface Common {
  open: boolean;
  onOpenChange: (o: boolean) => void;
  onDone: (message: string) => void;
}

/** Tras mutar se invalida todo lo derivado; no hay actualizaciones optimistas. */
function useInvalidate() {
  const qc = useQueryClient();
  return () =>
    Promise.all(
      ['org-units', 'org-teams', 'audit', 'employees', 'employee'].map((k) =>
        qc.invalidateQueries({ queryKey: [k] }),
      ),
    );
}

function useMut<V>(fn: (v: V) => Promise<unknown>, done: () => void) {
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: fn,
    onSuccess: async () => {
      await invalidate();
      done();
    },
  });
}

export function CreateUnitDialog({
  parent,
  kinds,
  ...c
}: Common & { parent: OrgUnit | null; kinds: string[] }) {
  const [code, setCode] = useState('');
  const [name, setName] = useState('');
  const [kind, setKind] = useState('');
  const [from, setFrom] = useState(todayIso());
  const [reason, setReason] = useState('');
  const m = useMut(
    () =>
      createUnit({
        code: code.trim(),
        name: name.trim(),
        kind: kind.trim(),
        parent_id: parent?.id ?? null,
        valid_from: from,
        reason: reason.trim() || undefined,
      }),
    () => c.onDone('Unidad creada.'),
  );
  return (
    <FormDialog
      {...c}
      title={parent ? `Nueva unidad dentro de ${parent.name}` : 'Nueva unidad raíz'}
      submitLabel="Crear unidad"
      pending={m.isPending}
      error={m.error}
      canSubmit={!!code.trim() && !!name.trim() && !!kind.trim() && !!from}
      onSubmit={() => m.mutate()}
      reason={reason}
      onReasonChange={setReason}
    >
      <div>
        <Label htmlFor="u-code">Código</Label>
        <Input id="u-code" value={code} onChange={(e) => setCode(e.target.value)} required />
      </div>
      <div>
        <Label htmlFor="u-name">Nombre</Label>
        <Input id="u-name" value={name} onChange={(e) => setName(e.target.value)} required />
      </div>
      <div>
        <Label htmlFor="u-kind">Tipo</Label>
        <Input
          id="u-kind"
          list="u-kinds"
          value={kind}
          onChange={(e) => setKind(e.target.value)}
          required
        />
        <datalist id="u-kinds">
          {kinds.map((k) => (
            <option key={k} value={k} />
          ))}
        </datalist>
      </div>
      <div>
        <Label htmlFor="u-from">Vigente desde</Label>
        <Input id="u-from" type="date" value={from} onChange={(e) => setFrom(e.target.value)} />
      </div>
    </FormDialog>
  );
}

export function EditUnitDialog({
  unit,
  kinds,
  onReload,
  ...c
}: Common & { unit: OrgUnit; kinds: string[]; onReload: () => void }) {
  const [name, setName] = useState(unit.name);
  const [kind, setKind] = useState(unit.kind);
  const [reason, setReason] = useState('');
  const m = useMut(
    () =>
      updateUnit(unit.id, {
        name: name.trim(),
        kind: kind.trim(),
        revision: unit.revision,
        reason: reason.trim() || undefined,
      }),
    () => c.onDone('Unidad actualizada.'),
  );
  const conflict = m.error instanceof ApiError && m.error.code === 'revision_conflict';
  return (
    <FormDialog
      {...c}
      title={`Editar ${unit.name}`}
      submitLabel="Guardar cambios"
      pending={m.isPending}
      error={m.error}
      canSubmit={!!name.trim() && !!kind.trim()}
      onSubmit={() => m.mutate()}
      reason={reason}
      onReasonChange={setReason}
    >
      <div>
        <Label htmlFor="e-name">Nombre</Label>
        <Input id="e-name" value={name} onChange={(e) => setName(e.target.value)} required />
      </div>
      <div>
        <Label htmlFor="e-kind">Tipo</Label>
        <Input
          id="e-kind"
          list="e-kinds"
          value={kind}
          onChange={(e) => setKind(e.target.value)}
          required
        />
        <datalist id="e-kinds">
          {kinds.map((k) => (
            <option key={k} value={k} />
          ))}
        </datalist>
      </div>
      {conflict ? (
        <Button
          onClick={() => {
            onReload();
            c.onOpenChange(false);
          }}
        >
          Recargar datos
        </Button>
      ) : null}
    </FormDialog>
  );
}

const ROOT = '__root__';

export function MoveUnitDialog({
  unit,
  candidates,
  allowRoot = false,
  ...c
}: Common & { unit: OrgUnit; candidates: OrgUnit[]; allowRoot?: boolean }) {
  const options = candidates.filter((u) => u.id !== unit.id);
  const [parentId, setParentId] = useState('');
  const [from, setFrom] = useState(todayIso());
  const [reason, setReason] = useState('');
  const m = useMut(
    () =>
      moveUnit(unit.id, {
        new_parent_id: parentId === ROOT ? null : parentId,
        effective_from: from,
        reason: reason.trim() || undefined,
      }),
    () => c.onDone('Unidad movida.'),
  );
  return (
    <FormDialog
      {...c}
      title={`Mover ${unit.name}`}
      description="El cambio se aplica desde la fecha efectiva; el servidor rechaza ciclos y cambios futuros ya programados."
      submitLabel="Mover unidad"
      pending={m.isPending}
      error={m.error}
      canSubmit={!!parentId && !!from}
      onSubmit={() => m.mutate()}
      reason={reason}
      onReasonChange={setReason}
    >
      <div>
        <Label htmlFor="m-parent">Nuevo padre</Label>
        <Select id="m-parent" value={parentId} onChange={(e) => setParentId(e.target.value)}>
          <option value="">Selecciona una unidad…</option>
          {allowRoot ? <option value={ROOT}>(Sin padre: convertir en unidad raíz)</option> : null}
          {options.map((u) => (
            <option key={u.id} value={u.id}>
              {u.name} ({u.code})
            </option>
          ))}
        </Select>
      </div>
      <div>
        <Label htmlFor="m-from">Fecha efectiva</Label>
        <Input id="m-from" type="date" value={from} onChange={(e) => setFrom(e.target.value)} />
      </div>
    </FormDialog>
  );
}

/** Archivado de unidad o equipo con confirmación explícita. */
export function ArchiveDialog({
  target,
  ...c
}: Common & { target: { kind: 'unit'; unit: OrgUnit } | { kind: 'team'; team: OrgTeam } }) {
  const [from, setFrom] = useState(todayIso());
  const [reason, setReason] = useState('');
  const [confirm, setConfirm] = useState(false);
  const isUnit = target.kind === 'unit';
  const name = isUnit ? target.unit.name : target.team.name;
  const m = useMut(
    () => {
      const body = { effective_from: from, reason: reason.trim() || undefined };
      return isUnit ? archiveUnit(target.unit.id, body) : archiveTeam(target.team.id, body);
    },
    () => c.onDone(isUnit ? 'Unidad archivada.' : 'Equipo archivado.'),
  );
  return (
    <FormDialog
      {...c}
      title={`Archivar ${isUnit ? 'unidad' : 'equipo'} ${name}`}
      description="Archivar cierra la vigencia en la fecha indicada. El historial se conserva."
      submitLabel="Archivar"
      danger
      pending={m.isPending}
      error={m.error}
      canSubmit={confirm && !!from}
      onSubmit={() => m.mutate()}
      reason={reason}
      onReasonChange={setReason}
    >
      <div>
        <Label htmlFor="a-from">Fecha de archivado</Label>
        <Input id="a-from" type="date" value={from} onChange={(e) => setFrom(e.target.value)} />
      </div>
      <label className="flex items-start gap-2">
        <input
          type="checkbox"
          checked={confirm}
          onChange={(e) => setConfirm(e.target.checked)}
          className="mt-1"
        />
        <span>
          Confirmo que quiero archivar {isUnit ? 'la unidad' : 'el equipo'} <strong>{name}</strong>{' '}
          desde esta fecha.
        </span>
      </label>
    </FormDialog>
  );
}

export function CreateTeamDialog({ unit, ...c }: Common & { unit: OrgUnit }) {
  const [code, setCode] = useState('');
  const [name, setName] = useState('');
  const [from, setFrom] = useState(todayIso());
  const [reason, setReason] = useState('');
  const m = useMut(
    () =>
      createTeam({
        unit_id: unit.id,
        code: code.trim(),
        name: name.trim(),
        valid_from: from,
        reason: reason.trim() || undefined,
      }),
    () => c.onDone('Equipo creado.'),
  );
  return (
    <FormDialog
      {...c}
      title={`Nuevo equipo en ${unit.name}`}
      submitLabel="Crear equipo"
      pending={m.isPending}
      error={m.error}
      canSubmit={!!code.trim() && !!name.trim() && !!from}
      onSubmit={() => m.mutate()}
      reason={reason}
      onReasonChange={setReason}
    >
      <div>
        <Label htmlFor="t-code">Código</Label>
        <Input id="t-code" value={code} onChange={(e) => setCode(e.target.value)} required />
      </div>
      <div>
        <Label htmlFor="t-name">Nombre</Label>
        <Input id="t-name" value={name} onChange={(e) => setName(e.target.value)} required />
      </div>
      <div>
        <Label htmlFor="t-from">Vigente desde</Label>
        <Input id="t-from" type="date" value={from} onChange={(e) => setFrom(e.target.value)} />
      </div>
    </FormDialog>
  );
}
