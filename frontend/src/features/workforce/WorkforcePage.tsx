import { useQuery } from '@tanstack/react-query';
import { useMemo, useState } from 'react';
import { listAllEmployees, listTeams, listUnits } from '../../shared/api/endpoints';
import { todayIso } from '../../shared/lib/dates';
import { useDebouncedValue } from '../../shared/lib/useDebouncedValue';
import { EmptyState, ErrorState, Input, Label, LoadingState, Select } from '../../shared/ui';
import { hasPermission, useMe } from '../auth/useMe';
import { EmployeeDetailPanel } from './EmployeeDetailPanel';
import { EmployeeTable } from './EmployeeTable';

export function WorkforcePage() {
  const me = useMe();
  const canOrg = hasPermission(me.data, 'org.read');
  const at = todayIso();
  const [search, setSearch] = useState('');
  const q = useDebouncedValue(search.trim(), 250);
  const [unitId, setUnitId] = useState('');
  const [teamId, setTeamId] = useState('');
  const [selectedId, setSelectedId] = useState<string | null>(null);

  const units = useQuery({
    queryKey: ['org-units', at],
    queryFn: ({ signal }) => listUnits(at, signal),
    enabled: canOrg,
  });
  const teams = useQuery({
    queryKey: ['org-teams', unitId, at],
    queryFn: ({ signal }) => listTeams(unitId, at, signal),
    enabled: canOrg && !!unitId,
  });
  const unitOptions = useMemo(
    () =>
      [...(units.data ?? [])].sort((a, b) => a.name.localeCompare(b.name, 'es', { numeric: true })),
    [units.data],
  );

  const list = useQuery({
    queryKey: ['employees', { at, q, unitId, teamId }],
    queryFn: ({ signal }) => listAllEmployees({ at, q, unit_id: unitId, team_id: teamId }, signal),
    placeholderData: (prev) => prev,
  });

  const count = list.data?.length ?? 0;
  const filtered = !!(q || unitId || teamId);
  return (
    <section aria-labelledby="t-wf">
      <h1 id="t-wf" className="mb-4 text-xl font-semibold text-primary">
        Plantilla
      </h1>
      <div className="mb-4 flex flex-wrap items-end gap-4">
        <div className="w-64">
          <Label htmlFor="wf-q">Buscar por nombre</Label>
          <Input
            id="wf-q"
            type="search"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Nombre…"
          />
        </div>
        {canOrg ? (
          <>
            <div className="w-56">
              <Label htmlFor="wf-unit">Unidad</Label>
              <Select
                id="wf-unit"
                value={unitId}
                onChange={(e) => {
                  // El equipo deja de ser válido al cambiar de unidad.
                  setUnitId(e.target.value);
                  setTeamId('');
                }}
              >
                <option value="">Todas las unidades</option>
                {unitOptions.map((u) => (
                  <option key={u.id} value={u.id}>
                    {u.name}
                  </option>
                ))}
              </Select>
            </div>
            <div className="w-56">
              <Label htmlFor="wf-team">Equipo</Label>
              <Select
                id="wf-team"
                value={teamId}
                disabled={!unitId}
                onChange={(e) => setTeamId(e.target.value)}
              >
                <option value="">{unitId ? 'Todos los equipos' : 'Elige una unidad'}</option>
                {(teams.data ?? []).map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
              </Select>
            </div>
          </>
        ) : null}
        <p role="status" aria-live="polite" className="pb-2 text-muted">
          {list.data ? `${count} ${count === 1 ? 'persona' : 'personas'}` : ''}
          {list.isFetching && list.data ? ' · actualizando…' : ''}
        </p>
      </div>

      {list.isPending ? (
        <LoadingState label="Cargando plantilla…" rows={10} />
      ) : list.isError ? (
        <ErrorState error={list.error} onRetry={() => void list.refetch()} />
      ) : count === 0 ? (
        <EmptyState
          title={filtered ? 'Ninguna persona coincide' : 'Sin personas visibles'}
          hint={
            filtered
              ? 'Prueba a quitar filtros o a cambiar la búsqueda.'
              : 'No hay personas en tu ámbito para la fecha actual.'
          }
        />
      ) : (
        <div className="flex flex-col gap-4 lg:flex-row">
          <div className="min-w-0 flex-1">
            <EmployeeTable data={list.data} selectedId={selectedId} onSelect={setSelectedId} />
          </div>
          {selectedId ? (
            <EmployeeDetailPanel id={selectedId} at={at} onClose={() => setSelectedId(null)} />
          ) : null}
        </div>
      )}
    </section>
  );
}
