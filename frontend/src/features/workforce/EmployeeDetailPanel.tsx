import { useQuery } from '@tanstack/react-query';
import { X } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { getEmployee } from '../../shared/api/endpoints';
import { formatValidity } from '../../shared/lib/dates';
import { Badge, Button, ErrorState, LoadingState } from '../../shared/ui';

export function EmployeeDetailPanel({
  id,
  at,
  onClose,
}: {
  id: string;
  at: string;
  onClose: () => void;
}) {
  const q = useQuery({
    queryKey: ['employee', id, at],
    queryFn: ({ signal }) => getEmployee(id, at, signal),
  });
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), [id]);
  const e = q.data;
  return (
    <aside
      aria-label="Ficha de empleado"
      className="motion-fade-in w-full shrink-0 rounded-md border border-border bg-surface p-4 lg:w-96"
    >
      <div className="mb-3 flex items-start justify-between gap-2">
        <h2 ref={heading} tabIndex={-1} className="text-lg font-semibold">
          {e?.display_name ?? 'Ficha'}
        </h2>
        <Button variant="ghost" size="icon" aria-label="Cerrar ficha" onClick={onClose}>
          <X aria-hidden="true" className="size-4" />
        </Button>
      </div>
      {q.isPending ? (
        <LoadingState label="Cargando ficha…" rows={4} />
      ) : q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : (
        <div className="space-y-4">
          <dl className="grid grid-cols-[7rem_1fr] gap-y-1">
            <dt className="text-muted">Unidad</dt>
            <dd>{e!.unit?.name ?? '—'}</dd>
            <dt className="text-muted">Equipo</dt>
            <dd>{e!.team?.name ?? '—'}</dd>
            <dt className="text-muted">Cargo</dt>
            <dd>{e!.position ?? '—'}</dd>
            <dt className="text-muted">Supervisor</dt>
            <dd>{e!.is_supervisor ? 'Sí' : 'No'}</dd>
            <dt className="text-muted">Estado</dt>
            <dd>{e!.status === 'active' ? 'Activo' : 'Inactivo'}</dd>
          </dl>
          <div>
            <h3 className="mb-1 font-semibold">Historial de pertenencias</h3>
            {e!.memberships.length ? (
              <ul className="divide-y divide-border rounded-md border border-border">
                {e!.memberships.map((m) => (
                  <li key={m.id} className="px-3 py-2">
                    <div className="font-medium">
                      {m.team_name}
                      <span className="text-muted"> · {m.unit_name}</span>
                    </div>
                    <div className="flex flex-wrap items-center gap-2 text-sm text-muted">
                      <span>{formatValidity(m.valid_from, m.valid_to)}</span>
                      {m.membership_role === 'supervisor' ? (
                        <Badge tone="info">Supervisor</Badge>
                      ) : null}
                      {m.is_primary ? <Badge>Principal</Badge> : null}
                    </div>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-muted">Sin historial disponible.</p>
            )}
          </div>
          {e!.positions.length ? (
            <div>
              <h3 className="mb-1 font-semibold">Historial de cargos</h3>
              <ul className="divide-y divide-border rounded-md border border-border">
                {e!.positions.map((p) => (
                  <li key={p.id} className="px-3 py-2">
                    <div className="font-medium">{p.position_name}</div>
                    <div className="text-sm text-muted">
                      {formatValidity(p.valid_from, p.valid_to)}
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          ) : null}
        </div>
      )}
    </aside>
  );
}
