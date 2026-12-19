import { QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import { RouterProvider, createMemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createQueryClient } from './queryClient';
import { routes } from './routes';

const ME = {
  user: { id: 'u1', display_name: 'Persona Demo', employee_id: null },
  grants: [{ role: 'planning', scope_unit_id: null, permissions: ['org.read', 'workforce.read'] }],
  demo: true,
};

function stubApi(handlers: Record<string, () => Response>) {
  vi.stubGlobal(
    'fetch',
    vi.fn((url: string) => {
      const path = url.split('?')[0]!.replace('/api/v1', '');
      const h = handlers[path];
      return Promise.resolve(
        h
          ? h()
          : Response.json(
              { error: { code: 'not_found', message: 'x', correlation_id: 'c' } },
              { status: 404 },
            ),
      );
    }),
  );
}
function renderAt(path: string) {
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return router;
}
afterEach(() => vi.unstubAllGlobals());

describe('guardas de ruta', () => {
  it('redirige a /login sin sesión (401)', async () => {
    stubApi({
      '/me': () =>
        Response.json(
          { error: { code: 'unauthorized', message: 'Sin sesión', correlation_id: 'c1' } },
          { status: 401 },
        ),
      '/auth/demo-users': () =>
        Response.json([{ id: 'u1', display_name: 'Persona Demo', roles: [] }]),
    });
    const router = renderAt('/plantilla');
    expect(await screen.findByLabelText('Usuario de demostración')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/login');
    expect(screen.getByTestId('demo-banner')).toBeVisible();
  });

  it('con sesión muestra el layout con usuario, rol y banner demo', async () => {
    stubApi({
      '/me': () => Response.json(ME),
      '/employees': () => Response.json({ items: [], next_cursor: null }),
    });
    renderAt('/plantilla');
    expect(await screen.findByText('Sin personas visibles')).toBeInTheDocument();
    expect(screen.getByText('Persona Demo')).toBeInTheDocument();
    expect(screen.getByText('Planificación')).toBeInTheDocument();
    expect(screen.getByRole('navigation', { name: 'Principal' })).toBeInTheDocument();
    expect(screen.getByTestId('demo-banner')).toBeVisible();
  });

  it('si el backend no responde muestra error recuperable, no datos', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('down')));
    renderAt('/organizacion');
    expect(await screen.findByRole('alert')).toHaveTextContent(/No se pudo contactar/);
    expect(screen.getByRole('button', { name: /Reintentar/ })).toBeInTheDocument();
  });
});
