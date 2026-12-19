import { useQuery } from '@tanstack/react-query';
import { ApiError } from '../../shared/api/client';
import { getMe } from '../../shared/api/endpoints';
import type { Me } from '../../shared/api/types';

export const ME_KEY = ['me'] as const;

/** Sesión actual. `data === null` significa sin sesión (401); otros errores se propagan. */
export function useMe() {
  return useQuery<Me | null>({
    queryKey: ME_KEY,
    queryFn: async ({ signal }) => {
      try {
        return await getMe(signal);
      } catch (e) {
        if (e instanceof ApiError && e.isUnauthorized) return null;
        throw e;
      }
    },
    retry: false,
    staleTime: 60_000,
  });
}

/** Permiso con ámbito global (`scope_unit_id` nulo); necesario p. ej. para mover una unidad a la raíz. */
export function hasGlobalPermission(me: Me | null | undefined, permission: string): boolean {
  return !!me?.grants.some((g) => g.scope_unit_id == null && g.permissions.includes(permission));
}

export function hasPermission(me: Me | null | undefined, permission: string): boolean {
  return !!me?.grants.some((g) => g.permissions.includes(permission));
}
