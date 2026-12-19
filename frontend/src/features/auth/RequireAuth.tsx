import { Navigate, Outlet, useLocation } from 'react-router';
import { ErrorState, LoadingState } from '../../shared/ui';
import { useMe } from './useMe';

/** Guarda de ruta: la autorización real la hace el backend; esto solo orienta la navegación. */
export function RequireAuth() {
  const me = useMe();
  const location = useLocation();

  if (me.isPending) {
    return (
      <div className="p-6">
        <LoadingState label="Comprobando sesión…" rows={3} />
      </div>
    );
  }
  if (me.isError) {
    return (
      <div className="p-6">
        <ErrorState error={me.error} onRetry={() => void me.refetch()} />
      </div>
    );
  }
  if (me.data === null) {
    return <Navigate to="/login" replace state={{ from: location.pathname }} />;
  }
  return <Outlet />;
}
