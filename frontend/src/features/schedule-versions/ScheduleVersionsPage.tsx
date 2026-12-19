import { useQuery } from '@tanstack/react-query';
import { Plus } from 'lucide-react';
import { useState } from 'react';
import { Link } from 'react-router';
import { listUnits } from '../../shared/api/endpoints';
import { formatDate, formatDateTime, todayIso } from '../../shared/lib/dates';
import {
  Badge,
  Banner,
  Button,
  EmptyState,
  ErrorState,
  Input,
  Label,
  LoadingState,
  Select,
  Table,
  TBody,
  TD,
  TH,
  THead,
  TR,
} from '../../shared/ui';
import { hasPermission, useMe } from '../auth/useMe';
import { listSchedules, SCHEDULES_KEY } from './api';
import { CreateDraftDialog } from './CreateDraftDialog';
import { DiscardDialog } from './DiscardDialog';
import { KIND_LABELS, lastDay, STATUS_LABELS, STATUS_TONES } from './labels';
import type { ScheduleFilters, ScheduleVersionSummary, VersionKind, VersionStatus } from './types';

export function ScheduleVersionsPage() {
  const me = useMe();
  const canWrite = hasPermission(me.data, 'schedule.write');
  const [filters, setFilters] = useState<ScheduleFilters>({});
  const [creating, setCreating] = useState(false);
  const [discarding, setDiscarding] = useState<ScheduleVersionSummary | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const units = useQuery({
    queryKey: ['org-units', todayIso()],
    queryFn: ({ signal }) => listUnits(todayIso(), signal),
  });
  const versions = useQuery({
    queryKey: [...SCHEDULES_KEY, filters],
    queryFn: ({ signal }) => listSchedules(filters, signal),
  });
  const set = (p: Partial<ScheduleFilters>) => setFilters((f) => ({ ...f, ...p }));

  return (
    <section aria-labelledby="t-sv">
      <div className="mb-4 flex flex-wrap items-center justify-between gap-4">
        <h1 id="t-sv" className="text-xl font-semibold text-primary">
          Horarios
        </h1>
        {canWrite ? (
          <Button variant="primary" onClick={() => setCreating(true)}>
            <Plus aria-hidden="true" className="size-4" />
            Nuevo borrador
          </Button>
        ) : null}
      </div>

      <form
        role="search"
        aria-label="Filtros de versiones"
        onSubmit={(e) => e.preventDefault()}
        className="mb-4 grid gap-3 sm:grid-cols-3 lg:grid-cols-5"
      >
        <div>
          <Label htmlFor="f-unit">Unidad</Label>
          <Select
            id="f-unit"
            value={filters.unit_id ?? ''}
            onChange={(e) => set({ unit_id: e.target.value || undefined })}
          >
            <option value="">Todas</option>
            {(units.data ?? []).map((u) => (
              <option key={u.id} value={u.id}>
                {u.name}
              </option>
            ))}
          </Select>
        </div>
        <div>
          <Label htmlFor="f-from">Desde</Label>
          <Input
            id="f-from"
            type="date"
            value={filters.from ?? ''}
            onChange={(e) => set({ from: e.target.value || undefined })}
          />
        </div>
        <div>
          <Label htmlFor="f-to">Hasta</Label>
          <Input
            id="f-to"
            type="date"
            value={filters.to ?? ''}
            onChange={(e) => set({ to: e.target.value || undefined })}
          />
        </div>
        <div>
          <Label htmlFor="f-status">Estado</Label>
          <Select
            id="f-status"
            value={filters.status ?? ''}
            onChange={(e) => set({ status: e.target.value as VersionStatus | '' })}
          >
            <option value="">Todos</option>
            {(Object.keys(STATUS_LABELS) as VersionStatus[]).map((s) => (
              <option key={s} value={s}>
                {STATUS_LABELS[s]}
              </option>
            ))}
          </Select>
        </div>
        <div>
          <Label htmlFor="f-kind">Tipo</Label>
          <Select
            id="f-kind"
            value={filters.kind ?? ''}
            onChange={(e) => set({ kind: e.target.value as VersionKind | '' })}
          >
            <option value="">Todos</option>
            {(Object.keys(KIND_LABELS) as VersionKind[]).map((k) => (
              <option key={k} value={k}>
                {KIND_LABELS[k]}
              </option>
            ))}
          </Select>
        </div>
      </form>

      {notice ? (
        <Banner tone="success" className="mb-4 rounded-md">
          {notice}
        </Banner>
      ) : null}

      {versions.isPending ? (
        <LoadingState label="Cargando versiones…" />
      ) : versions.isError ? (
        <ErrorState error={versions.error} onRetry={() => void versions.refetch()} />
      ) : versions.data.length === 0 ? (
        <EmptyState
          title="Sin versiones de horario"
          hint="No hay versiones con estos filtros en tu ámbito."
          action={
            canWrite ? (
              <Button variant="primary" onClick={() => setCreating(true)}>
                Crear un borrador
              </Button>
            ) : undefined
          }
        />
      ) : (
        <Table aria-label="Versiones de horario">
          <THead>
            <TR>
              <TH>Unidad</TH>
              <TH>Periodo</TH>
              <TH>Tipo</TH>
              <TH>Estado</TH>
              <TH>Etiqueta</TH>
              <TH className="text-right">Turnos</TH>
              <TH>Creado</TH>
              <TH>
                <span className="sr-only">Acciones</span>
              </TH>
            </TR>
          </THead>
          <TBody>
            {versions.data.map((v) => (
              <TR key={v.id}>
                <TD>{v.unit.name}</TD>
                <TD>
                  {formatDate(v.period_start)} – {formatDate(lastDay(v.period_end_exclusive))}
                </TD>
                <TD>{KIND_LABELS[v.kind] ?? v.kind}</TD>
                <TD>
                  <Badge tone={STATUS_TONES[v.status] ?? 'neutral'}>
                    {STATUS_LABELS[v.status] ?? v.status}
                  </Badge>
                </TD>
                <TD>{v.label}</TD>
                <TD className="text-right">{v.shift_count}</TD>
                <TD>
                  {v.created_by_name}
                  <span className="block text-sm text-muted">{formatDateTime(v.created_at)}</span>
                </TD>
                <TD>
                  <div className="flex gap-2">
                    <Button asChild size="sm">
                      <Link
                        to={`/horarios/${v.id}`}
                        aria-label={`Abrir ${v.label} (${v.unit.name})`}
                      >
                        Abrir
                      </Link>
                    </Button>
                    {canWrite && v.status === 'draft' ? (
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => setDiscarding(v)}
                        aria-label={`Descartar ${v.label} (${v.unit.name})`}
                      >
                        Descartar
                      </Button>
                    ) : null}
                  </div>
                </TD>
              </TR>
            ))}
          </TBody>
        </Table>
      )}

      {creating ? (
        <CreateDraftDialog
          units={units.data ?? []}
          defaultUnitId={filters.unit_id}
          onOpenChange={(o) => {
            if (!o) setCreating(false);
          }}
        />
      ) : null}
      {discarding ? (
        <DiscardDialog
          version={discarding}
          onOpenChange={(o) => {
            if (!o) setDiscarding(null);
          }}
          onDone={(msg) => {
            setDiscarding(null);
            setNotice(msg);
          }}
        />
      ) : null}
    </section>
  );
}

export default ScheduleVersionsPage;
