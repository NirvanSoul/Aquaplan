import { useInfiniteQuery } from '@tanstack/react-query';
import { X } from 'lucide-react';
import { useState } from 'react';
import { Link, useSearchParams } from 'react-router';
import { listAudit } from '../../shared/api/endpoints';
import type { AuditEntry } from '../../shared/api/types';
import { formatDateTime } from '../../shared/lib/dates';
import {
  Button,
  EmptyState,
  ErrorState,
  LoadingState,
  TBody,
  TD,
  TH,
  THead,
  TR,
  Table,
} from '../../shared/ui';

export function AuditPage() {
  const [params] = useSearchParams();
  const entityId = params.get('entity_id') ?? undefined;
  const entityType = params.get('entity_type') ?? undefined;
  const [selected, setSelected] = useState<AuditEntry | null>(null);

  const q = useInfiniteQuery({
    queryKey: ['audit', { entityId, entityType }],
    initialPageParam: null as string | null,
    queryFn: ({ pageParam, signal }) =>
      listAudit({ entity_id: entityId, entity_type: entityType, cursor: pageParam }, signal),
    getNextPageParam: (last) => last.next_cursor,
  });
  const nextError = q.isFetchNextPageError ? q.error : null;
  const items = q.data?.pages.flatMap((p) => p.items) ?? [];

  return (
    <section aria-labelledby="t-aud">
      <h1 id="t-aud" className="mb-4 text-xl font-semibold text-primary">
        Auditoría
      </h1>
      {entityId ? (
        <p className="mb-4 flex flex-wrap items-center gap-2">
          Filtrado por entidad <code>{entityId}</code>
          <Button asChild size="sm">
            <Link to="/auditoria">
              <X aria-hidden="true" className="size-4" />
              Quitar filtro
            </Link>
          </Button>
        </p>
      ) : null}
      {q.isPending ? (
        <LoadingState label="Cargando auditoría…" rows={8} />
      ) : q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : items.length === 0 ? (
        <EmptyState
          title="Sin entradas de auditoría"
          hint={
            entityId
              ? 'Esta entidad no tiene cambios registrados en tu ámbito.'
              : 'Aún no hay cambios registrados en tu ámbito.'
          }
        />
      ) : (
        <div className="flex flex-col gap-4 lg:flex-row">
          <div className="min-w-0 flex-1 space-y-3">
            <Table aria-label="Registro de auditoría">
              <THead>
                <TR>
                  <TH>Fecha</TH>
                  <TH>Actor</TH>
                  <TH>Acción</TH>
                  <TH>Entidad</TH>
                  <TH>Motivo</TH>
                </TR>
              </THead>
              <TBody>
                {items.map((a) => (
                  <TR
                    key={a.id}
                    aria-selected={selected?.id === a.id}
                    className={selected?.id === a.id ? 'bg-info-soft' : undefined}
                  >
                    <TD>
                      <button
                        type="button"
                        className="cursor-pointer text-left font-medium text-sky-text underline"
                        onClick={() => setSelected(a)}
                        aria-label={`Ver detalle de ${a.action} del ${formatDateTime(a.occurred_at)}`}
                      >
                        {formatDateTime(a.occurred_at)}
                      </button>
                    </TD>
                    <TD>{actorLabel(a)}</TD>
                    <TD>{a.action}</TD>
                    <TD>{a.entity_type}</TD>
                    <TD>{a.reason ?? '—'}</TD>
                  </TR>
                ))}
              </TBody>
            </Table>
            <div className="flex items-center gap-3">
              <span className="text-muted">{items.length} entradas cargadas</span>
              {q.hasNextPage ? (
                <Button onClick={() => void q.fetchNextPage()} disabled={q.isFetchingNextPage}>
                  {q.isFetchingNextPage ? 'Cargando…' : 'Cargar más'}
                </Button>
              ) : (
                <span className="text-muted">No hay más entradas.</span>
              )}
            </div>
            {nextError ? <ErrorState error={nextError} /> : null}
          </div>
          {selected ? <AuditDetail entry={selected} onClose={() => setSelected(null)} /> : null}
        </div>
      )}
    </section>
  );
}

function actorLabel(a: AuditEntry): string {
  if (a.actor_user_id) return `Usuario ${a.actor_user_id.slice(0, 8)}`;
  return 'Sistema';
}

const json = (v: unknown) => (v === null || v === undefined ? '—' : JSON.stringify(v, null, 2));

function AuditDetail({ entry, onClose }: { entry: AuditEntry; onClose: () => void }) {
  return (
    <aside
      aria-label="Detalle de auditoría"
      className="motion-fade-in w-full shrink-0 rounded-md border border-border bg-surface p-4 lg:w-[28rem]"
    >
      <div className="mb-3 flex items-start justify-between gap-2">
        <h2 className="text-lg font-semibold">
          {entry.action} · {entry.entity_type}
        </h2>
        <Button variant="ghost" size="icon" aria-label="Cerrar detalle" onClick={onClose}>
          <X aria-hidden="true" className="size-4" />
        </Button>
      </div>
      <p className="mb-3 text-sm text-muted">
        Código de seguimiento: <code>{entry.correlation_id}</code>
      </p>
      <h3 className="mb-1 font-semibold">Antes</h3>
      <pre className="mb-3 max-h-64 overflow-auto rounded-md bg-bg p-3 text-sm">
        {json(entry.before)}
      </pre>
      <h3 className="mb-1 font-semibold">Después</h3>
      <pre className="max-h-64 overflow-auto rounded-md bg-bg p-3 text-sm">{json(entry.after)}</pre>
    </aside>
  );
}
