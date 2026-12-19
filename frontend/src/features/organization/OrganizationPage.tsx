import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Archive, History, Move, Pencil, Plus } from 'lucide-react';
import { useMemo, useState } from 'react';
import { Link } from 'react-router';
import { listTeams, listUnits } from '../../shared/api/endpoints';
import type { OrgTeam, OrgUnit } from '../../shared/api/types';
import { formatDate, formatValidity, todayIso } from '../../shared/lib/dates';
import {
  Badge,
  Banner,
  Button,
  EmptyState,
  ErrorState,
  Input,
  Label,
  LoadingState,
} from '../../shared/ui';
import { hasGlobalPermission, hasPermission, useMe } from '../auth/useMe';
import { buildOrgTree } from './buildOrgTree';
import {
  ArchiveDialog,
  CreateTeamDialog,
  CreateUnitDialog,
  EditUnitDialog,
  MoveUnitDialog,
} from './OrgDialogs';
import { OrgTree } from './OrgTree';

type Dlg =
  | { type: 'create-unit'; parent: OrgUnit | null }
  | { type: 'edit-unit' }
  | { type: 'move-unit' }
  | { type: 'archive-unit' }
  | { type: 'create-team' }
  | { type: 'archive-team'; team: OrgTeam };

export function OrganizationPage() {
  const me = useMe();
  const qc = useQueryClient();
  const canWrite = hasPermission(me.data, 'org.write');
  const canAudit = hasPermission(me.data, 'audit.read');
  const [at, setAt] = useState(todayIso());
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [focusedId, setFocusedId] = useState<string | null>(null);
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(new Set());
  const [dlg, setDlg] = useState<Dlg | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const units = useQuery({
    queryKey: ['org-units', at],
    queryFn: ({ signal }) => listUnits(at, signal),
    enabled: !!at,
  });
  const roots = useMemo(() => buildOrgTree(units.data ?? []), [units.data]);
  const selected = units.data?.find((u) => u.id === selectedId) ?? null;
  const kinds = useMemo(
    () => [...new Set((units.data ?? []).map((u) => u.kind))].sort(),
    [units.data],
  );

  const toggle = (id: string) =>
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  const close = () => setDlg(null);
  const done = (message: string) => {
    setDlg(null);
    setNotice(message);
  };
  const common = {
    open: true,
    onOpenChange: (o: boolean) => {
      if (!o) close();
    },
    onDone: done,
  };

  return (
    <section aria-labelledby="t-org">
      <div className="mb-4 flex flex-wrap items-end justify-between gap-4">
        <h1 id="t-org" className="text-xl font-semibold text-primary">
          Organización
        </h1>
        <div>
          <Label htmlFor="org-at">Ver organización a fecha</Label>
          <Input
            id="org-at"
            type="date"
            value={at}
            onChange={(e) => {
              setAt(e.target.value);
              setNotice(null);
            }}
          />
        </div>
      </div>
      {notice ? (
        <Banner tone="success" className="mb-4 rounded-md">
          {notice}
        </Banner>
      ) : null}
      {units.isPending ? (
        <LoadingState label="Cargando unidades…" rows={8} />
      ) : units.isError ? (
        <ErrorState error={units.error} onRetry={() => void units.refetch()} />
      ) : units.data.length === 0 ? (
        <EmptyState
          title="Sin unidades visibles"
          hint="No hay unidades en tu ámbito para esta fecha. Prueba con otra fecha."
          action={
            canWrite ? (
              <Button onClick={() => setDlg({ type: 'create-unit', parent: null })}>
                <Plus aria-hidden="true" className="size-4" />
                Crear unidad raíz
              </Button>
            ) : undefined
          }
        />
      ) : (
        <div className="grid gap-6 lg:grid-cols-[minmax(18rem,26rem)_1fr]">
          <div className="rounded-md border border-border bg-surface p-2">
            <OrgTree
              label="Unidades organizativas"
              roots={roots}
              collapsed={collapsed}
              onToggle={toggle}
              selectedId={selectedId}
              onSelect={setSelectedId}
              focusedId={focusedId}
              onFocusChange={setFocusedId}
            />
          </div>
          <div aria-live="polite">
            {selected ? (
              <UnitDetail
                key={selected.id}
                unit={selected}
                at={at}
                canWrite={canWrite}
                canAudit={canAudit}
                onAction={setDlg}
              />
            ) : (
              <EmptyState
                title="Selecciona una unidad"
                hint="Elige una unidad del árbol para ver sus equipos y acciones."
                action={
                  canWrite ? (
                    <Button onClick={() => setDlg({ type: 'create-unit', parent: null })}>
                      <Plus aria-hidden="true" className="size-4" />
                      Crear unidad raíz
                    </Button>
                  ) : undefined
                }
              />
            )}
          </div>
        </div>
      )}

      {dlg?.type === 'create-unit' ? (
        <CreateUnitDialog {...common} parent={dlg.parent} kinds={kinds} />
      ) : null}
      {dlg?.type === 'edit-unit' && selected ? (
        <EditUnitDialog
          {...common}
          unit={selected}
          kinds={kinds}
          onReload={() => void qc.invalidateQueries({ queryKey: ['org-units'] })}
        />
      ) : null}
      {dlg?.type === 'move-unit' && selected ? (
        <MoveUnitDialog
          {...common}
          unit={selected}
          candidates={units.data ?? []}
          allowRoot={hasGlobalPermission(me.data, 'org.write')}
        />
      ) : null}
      {dlg?.type === 'archive-unit' && selected ? (
        <ArchiveDialog {...common} target={{ kind: 'unit', unit: selected }} />
      ) : null}
      {dlg?.type === 'create-team' && selected ? (
        <CreateTeamDialog {...common} unit={selected} />
      ) : null}
      {dlg?.type === 'archive-team' ? (
        <ArchiveDialog {...common} target={{ kind: 'team', team: dlg.team }} />
      ) : null}
    </section>
  );
}

function UnitDetail({
  unit,
  at,
  canWrite,
  canAudit,
  onAction,
}: {
  unit: OrgUnit;
  at: string;
  canWrite: boolean;
  canAudit: boolean;
  onAction: (d: Dlg) => void;
}) {
  const teams = useQuery({
    queryKey: ['org-teams', unit.id, at],
    queryFn: ({ signal }) => listTeams(unit.id, at, signal),
  });
  const members = teams.data?.reduce((n, t) => n + t.member_count, 0);
  return (
    <div className="rounded-md border border-border bg-surface p-4">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <h2 className="text-lg font-semibold">{unit.name}</h2>
          <p className="text-muted">
            {unit.code} · {unit.kind} · {formatValidity(unit.valid_from, unit.valid_to)}
          </p>
        </div>
        {unit.valid_to ? (
          <Badge tone="warning">Archivada desde {formatDate(unit.valid_to)}</Badge>
        ) : (
          <Badge tone="success">Vigente</Badge>
        )}
      </div>

      <div className="mt-4 flex flex-wrap gap-2">
        {canAudit ? (
          <Button asChild size="sm">
            <Link to={`/auditoria?entity_id=${unit.id}`}>
              <History aria-hidden="true" className="size-4" />
              Ver historial
            </Link>
          </Button>
        ) : null}
        {canWrite ? (
          <>
            <Button size="sm" onClick={() => onAction({ type: 'create-unit', parent: unit })}>
              <Plus aria-hidden="true" className="size-4" />
              Crear unidad hija
            </Button>
            <Button size="sm" onClick={() => onAction({ type: 'edit-unit' })}>
              <Pencil aria-hidden="true" className="size-4" />
              Editar
            </Button>
            <Button size="sm" onClick={() => onAction({ type: 'move-unit' })}>
              <Move aria-hidden="true" className="size-4" />
              Mover
            </Button>
            <Button size="sm" onClick={() => onAction({ type: 'archive-unit' })}>
              <Archive aria-hidden="true" className="size-4" />
              Archivar
            </Button>
          </>
        ) : null}
      </div>

      <div className="mt-6 flex items-center justify-between">
        <h3 className="font-semibold">
          Equipos{teams.data ? ` (${teams.data.length})` : ''}
          {members !== undefined ? ` · ${members} miembros` : ''}
        </h3>
        {canWrite ? (
          <Button size="sm" onClick={() => onAction({ type: 'create-team' })}>
            <Plus aria-hidden="true" className="size-4" />
            Crear equipo
          </Button>
        ) : null}
      </div>
      <div className="mt-2">
        {teams.isPending ? (
          <LoadingState label="Cargando equipos…" rows={3} />
        ) : teams.isError ? (
          <ErrorState error={teams.error} onRetry={() => void teams.refetch()} />
        ) : teams.data.length === 0 ? (
          <EmptyState
            title="Esta unidad no tiene equipos"
            hint={canWrite ? 'Crea el primer equipo con el botón superior.' : undefined}
          />
        ) : (
          <ul className="divide-y divide-border rounded-md border border-border">
            {teams.data.map((t) => (
              <li key={t.id} className="flex items-center justify-between gap-2 px-3 py-2">
                <div>
                  <span className="font-medium">{t.name}</span>{' '}
                  <span className="text-muted">
                    {t.code} · {t.member_count} {t.member_count === 1 ? 'miembro' : 'miembros'}
                  </span>
                </div>
                {canWrite ? (
                  <Button
                    size="sm"
                    aria-label={`Archivar equipo ${t.name}`}
                    onClick={() => onAction({ type: 'archive-team', team: t })}
                  >
                    <Archive aria-hidden="true" className="size-4" />
                    Archivar
                  </Button>
                ) : null}
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}
