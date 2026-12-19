import { Inbox, RotateCw } from 'lucide-react';
import type { ReactNode } from 'react';
import { ApiError } from '../api/client';
import { Banner } from './Banner';
import { Button } from './Button';
import { Skeleton } from './Skeleton';

export function LoadingState({ label = 'Cargando…', rows = 5 }: { label?: string; rows?: number }) {
  return (
    <div role="status" aria-busy="true" aria-live="polite" className="space-y-2">
      <span className="sr-only">{label}</span>
      {Array.from({ length: rows }, (_, i) => (
        <Skeleton key={i} className="h-9 w-full" />
      ))}
    </div>
  );
}

export function EmptyState({
  title,
  hint,
  action,
}: {
  title: string;
  hint?: string;
  action?: ReactNode;
}) {
  return (
    <div className="flex flex-col items-center gap-2 rounded-md border border-dashed border-border-strong bg-surface px-6 py-10 text-center">
      <Inbox aria-hidden="true" className="size-6 text-muted" />
      <p className="font-medium">{title}</p>
      {hint ? <p className="text-muted">{hint}</p> : null}
      {action}
    </div>
  );
}

/** Error recuperable: muestra mensaje del contrato y correlation_id; nunca datos inventados. */
export function ErrorState({ error, onRetry }: { error: unknown; onRetry?: () => void }) {
  const api = error instanceof ApiError ? error : null;
  const message = api?.message ?? 'Se ha producido un error inesperado.';
  return (
    <Banner
      tone="danger"
      className="rounded-md"
      action={
        onRetry ? (
          <Button size="sm" onClick={onRetry}>
            <RotateCw aria-hidden="true" className="size-4" />
            Reintentar
          </Button>
        ) : undefined
      }
    >
      <p className="font-medium">{message}</p>
      {api?.correlationId ? (
        <p className="text-sm text-muted">
          Código de seguimiento: <code>{api.correlationId}</code>
        </p>
      ) : null}
    </Banner>
  );
}
