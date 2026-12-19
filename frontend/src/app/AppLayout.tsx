import { useMutation, useQueryClient } from '@tanstack/react-query';
import { LogOut, PanelLeftClose, PanelLeftOpen } from 'lucide-react';
import { useState } from 'react';
import { NavLink, Outlet, useNavigate } from 'react-router';
import { useMe } from '../features/auth/useMe';
import { logout } from '../shared/api/endpoints';
import { cn } from '../shared/lib/cn';
import { Button } from '../shared/ui';
import { roleLabel } from '../shared/lib/roles';
import { DemoBanner } from './DemoBanner';
import { visibleNav } from './navigation';

export function AppLayout() {
  const [collapsed, setCollapsed] = useState(false);
  const me = useMe();
  const qc = useQueryClient();
  const navigate = useNavigate();
  const out = useMutation({
    mutationFn: logout,
    onSettled: async () => {
      qc.clear();
      void navigate('/login', { replace: true });
    },
  });
  const roles = [...new Set(me.data?.grants.map((g) => g.role) ?? [])].map(roleLabel).join(', ');
  const nav = visibleNav(me.data);

  return (
    <div className="flex min-h-screen flex-col">
      <DemoBanner />
      <div className="flex min-h-0 flex-1">
        <aside
          className={cn(
            'motion-sidebar shrink-0 border-r border-border bg-surface',
            collapsed ? 'w-14' : 'w-56',
          )}
        >
          <nav aria-label="Principal" className="flex flex-col gap-1 p-2">
            {nav.map(({ to, label, Icon }) => (
              <NavLink
                key={to}
                to={to}
                title={collapsed ? label : undefined}
                className={({ isActive }) =>
                  cn(
                    'motion-color flex h-9 items-center gap-3 rounded-md px-3 font-medium',
                    isActive ? 'bg-primary text-white' : 'text-text hover:bg-info-soft',
                  )
                }
              >
                <Icon aria-hidden="true" className="size-4 shrink-0" />
                <span className={collapsed ? 'sr-only' : undefined}>{label}</span>
              </NavLink>
            ))}
          </nav>
          <div className="p-2">
            <Button
              variant="ghost"
              className="w-full justify-start"
              aria-expanded={!collapsed}
              aria-label={collapsed ? 'Expandir menú lateral' : 'Plegar menú lateral'}
              onClick={() => setCollapsed((c) => !c)}
            >
              {collapsed ? (
                <PanelLeftOpen aria-hidden="true" className="size-4" />
              ) : (
                <>
                  <PanelLeftClose aria-hidden="true" className="size-4" />
                  <span>Plegar</span>
                </>
              )}
            </Button>
          </div>
        </aside>
        <div className="flex min-w-0 flex-1 flex-col">
          <header className="flex h-12 items-center justify-between border-b border-border bg-surface px-4">
            <span className="font-semibold text-primary">AquaPlan</span>
            <div className="flex items-center gap-3">
              <div className="text-right leading-tight">
                <div className="font-medium">{me.data?.user.display_name ?? '—'}</div>
                {roles ? <div className="text-xs text-muted">{roles}</div> : null}
              </div>
              <Button size="sm" onClick={() => out.mutate()} disabled={out.isPending}>
                <LogOut aria-hidden="true" className="size-4" />
                Salir
              </Button>
            </div>
          </header>
          <main id="contenido" tabIndex={-1} className="min-w-0 flex-1 p-6">
            <Outlet />
          </main>
        </div>
      </div>
    </div>
  );
}
