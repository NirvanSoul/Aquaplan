import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState, type FormEvent } from 'react';
import { Navigate, useLocation, useNavigate } from 'react-router';
import { demoLogin, getDemoUsers } from '../../shared/api/endpoints';
import { roleLabel } from '../../shared/lib/roles';
import { Banner, Button, ErrorState, Label, LoadingState, Select } from '../../shared/ui';
import { DemoBanner } from '../../app/DemoBanner';
import { ME_KEY, useMe } from './useMe';

export function LoginPage() {
  const me = useMe();
  const qc = useQueryClient();
  const navigate = useNavigate();
  const location = useLocation();
  const [userId, setUserId] = useState('');

  const users = useQuery({
    queryKey: ['demo-users'],
    queryFn: ({ signal }) => getDemoUsers(signal),
    retry: false,
  });
  const login = useMutation({
    mutationFn: (id: string) => demoLogin(id),
    onSuccess: async () => {
      await qc.invalidateQueries({ queryKey: ME_KEY });
      const from = (location.state as { from?: string } | null)?.from;
      void navigate(from && from !== '/login' ? from : '/', { replace: true });
    },
  });

  if (me.data) return <Navigate to="/" replace />;

  const selected = userId || users.data?.[0]?.id || '';
  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (selected) login.mutate(selected);
  };

  return (
    <div className="flex min-h-screen flex-col">
      <DemoBanner />
      <main className="flex flex-1 items-start justify-center p-6">
        <div className="w-full max-w-md rounded-md border border-border bg-surface p-6">
          <h1 className="mb-1 text-xl font-semibold text-primary">AquaPlan</h1>
          <p className="mb-4 text-muted">
            Acceso de demostración. Elige una identidad sintética para continuar.
          </p>
          {users.isPending ? (
            <LoadingState label="Cargando usuarios de demostración…" rows={2} />
          ) : users.isError ? (
            <ErrorState error={users.error} onRetry={() => void users.refetch()} />
          ) : users.data.length === 0 ? (
            <Banner tone="warning" className="rounded-md">
              No hay usuarios de demostración. Ejecuta la carga de datos sintéticos.
            </Banner>
          ) : (
            <form onSubmit={onSubmit} className="space-y-4">
              <div>
                <Label htmlFor="demo-user">Usuario de demostración</Label>
                <Select id="demo-user" value={selected} onChange={(e) => setUserId(e.target.value)}>
                  {users.data.map((u) => (
                    <option key={u.id} value={u.id}>
                      {u.display_name}
                      {u.roles.length
                        ? ` — ${u.roles
                            .map((r) =>
                              r.scope_unit_name
                                ? `${roleLabel(r.code)} (${r.scope_unit_name})`
                                : roleLabel(r.code),
                            )
                            .join(', ')}`
                        : ''}
                    </option>
                  ))}
                </Select>
              </div>
              {login.isError ? <ErrorState error={login.error} /> : null}
              <Button type="submit" variant="primary" disabled={login.isPending || !selected}>
                {login.isPending ? 'Entrando…' : 'Entrar'}
              </Button>
            </form>
          )}
        </div>
      </main>
    </div>
  );
}
