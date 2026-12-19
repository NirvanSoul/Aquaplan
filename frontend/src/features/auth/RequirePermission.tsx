import { ShieldOff } from 'lucide-react';
import type { ReactNode } from 'react';
import { EmptyState } from '../../shared/ui';
import { hasPermission, useMe } from './useMe';

export function NoAccess({ what }: { what?: string }) {
  return (
    <div role="status">
      <EmptyState
        title="Sin acceso"
        hint={
          what
            ? `Tu identidad no tiene permiso para ver ${what}. Si lo necesitas, solicítalo a Administración.`
            : 'Tu identidad no tiene permisos de lectura sobre ninguna sección. Solicita acceso a Administración.'
        }
        action={<ShieldOff aria-hidden="true" className="size-5 text-muted" />}
      />
    </div>
  );
}

/** Orientación de UI; el backend autoriza siempre. */
export function RequirePermission({
  permission,
  alsoAllowed = [],
  what,
  children,
}: {
  permission: string;
  /** Permisos alternativos que también dan acceso (basta con uno). */
  alsoAllowed?: readonly string[];
  what: string;
  children: ReactNode;
}) {
  const me = useMe();
  if (![permission, ...alsoAllowed].some((p) => hasPermission(me.data, p)))
    return <NoAccess what={what} />;
  return <>{children}</>;
}
