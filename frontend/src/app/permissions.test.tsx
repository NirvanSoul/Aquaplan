import { QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { RouterProvider, createMemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createQueryClient } from './queryClient';
import { routes } from './routes';

const me = (permissions: string[], role = 'supervisor') => ({
  user: { id: 'u1', display_name: 'Persona Demo', employee_id: null },
  grants: [{ role, scope_unit_id: null, permissions }],
  demo: true,
});
const UNITS = [
  {
    id: 'r',
    code: 'R',
    name: 'Unidad Sintética 1',
    kind: 'área',
    parent_id: null,
    valid_from: '2026-01-01',
    valid_to: null,
    revision: 3,
  },
];

function stub(meBody: unknown, extra: Record<string, unknown> = {}) {
  vi.stubGlobal(
    'fetch',
    vi.fn((url: string) => {
      const path = url.split('?')[0]!.replace('/api/v1', '');
      const body = path === '/me' ? meBody : extra[path];
      return Promise.resolve(
        body === undefined
          ? Response.json(
              { error: { code: 'not_found', message: 'x', correlation_id: 'c' } },
              { status: 404 },
            )
          : Response.json(body),
      );
    }),
  );
}
function renderAt(path: string) {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={createMemoryRouter(routes, { initialEntries: [path] })} />
    </QueryClientProvider>,
  );
}
afterEach(() => vi.unstubAllGlobals());

describe('navegación y acciones según permisos', () => {
  it('oculta Plantilla y Auditoría sin permiso de lectura y muestra Sin acceso en la ruta', async () => {
    stub(me(['org.read']), { '/org/units': UNITS, '/org/teams': [] });
    renderAt('/auditoria');
    expect(await screen.findByText('Sin acceso')).toBeInTheDocument();
    const nav = screen.getByRole('navigation', { name: 'Principal' });
    expect(nav).toHaveTextContent('Organización');
    expect(nav).not.toHaveTextContent('Plantilla');
    expect(nav).not.toHaveTextContent('Auditoría');
    expect(screen.getByText('Supervisión')).toBeInTheDocument();
  });

  it('sin ningún permiso de lectura la raíz muestra Sin acceso', async () => {
    stub(me([], 'agent'));
    renderAt('/');
    expect(await screen.findByText('Sin acceso')).toBeInTheDocument();
    expect(screen.getByText('Gestor')).toBeInTheDocument();
  });

  it('solo con org.write aparecen las acciones de escritura', async () => {
    const user = userEvent.setup();
    stub(me(['org.read']), { '/org/units': UNITS, '/org/teams': [] });
    renderAt('/organizacion');
    await user.click(await screen.findByRole('treeitem', { name: /Unidad Sintética 1/ }));
    expect(await screen.findByText('Esta unidad no tiene equipos')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Crear unidad hija/ })).toBeNull();
    expect(screen.queryByRole('button', { name: /Archivar/ })).toBeNull();
  });

  it('con org.write un 409 revision_conflict se muestra junto al formulario', async () => {
    const user = userEvent.setup();
    stub(me(['org.read', 'org.write'], 'planning'), { '/org/units': UNITS, '/org/teams': [] });
    const base = globalThis.fetch as (url: string, init?: RequestInit) => Promise<Response>;
    vi.stubGlobal(
      'fetch',
      vi.fn((url: string, init?: RequestInit) =>
        init?.method === 'PATCH'
          ? Promise.resolve(
              Response.json(
                { error: { code: 'revision_conflict', message: 'x', correlation_id: 'c9' } },
                { status: 409 },
              ),
            )
          : base(url, init),
      ),
    );
    renderAt('/organizacion');
    await user.click(await screen.findByRole('treeitem', { name: /Unidad Sintética 1/ }));
    await user.click(await screen.findByRole('button', { name: /Editar/ }));
    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));
    expect(await screen.findByText(/Otra persona modificó esta unidad/)).toBeInTheDocument();
  });
});
