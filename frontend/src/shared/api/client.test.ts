import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError, api } from './client';

function mockFetch(res: Response) {
  const fn = vi.fn().mockResolvedValue(res);
  vi.stubGlobal('fetch', fn);
  return fn;
}
afterEach(() => vi.unstubAllGlobals());

describe('cliente API', () => {
  it('añade X-AquaPlan-Request en mutaciones y credentials same-origin', async () => {
    const fn = mockFetch(new Response(null, { status: 204 }));
    await api.post('/auth/demo-login', { user_id: 'u1' });
    const [url, init] = fn.mock.calls[0] as [string, RequestInit];
    expect(url).toBe('/api/v1/auth/demo-login');
    expect((init.headers as Record<string, string>)['X-AquaPlan-Request']).toBe('1');
    expect(init.credentials).toBe('same-origin');
    expect(init.body).toBe('{"user_id":"u1"}');
  });

  it('no añade la cabecera CSRF en lecturas y serializa la query', async () => {
    const fn = mockFetch(Response.json([]));
    await api.get('/employees', { limit: 10, q: undefined });
    const [url, init] = fn.mock.calls[0] as [string, RequestInit];
    expect(url).toBe('/api/v1/employees?limit=10');
    expect((init.headers as Record<string, string>)['X-AquaPlan-Request']).toBeUndefined();
  });

  it('parsea el error del contrato con message y correlation_id', async () => {
    mockFetch(
      Response.json(
        {
          error: {
            code: 'revision_conflict',
            message: 'La unidad fue modificada por otra persona.',
            correlation_id: 'abc-123',
            fields: [{ field: 'name', code: 'required', message: 'Obligatorio' }],
          },
        },
        { status: 409 },
      ),
    );
    const err = await api.patch('/org/units/1', {}).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ApiError);
    const e = err as ApiError;
    expect(e.status).toBe(409);
    expect(e.code).toBe('revision_conflict');
    expect(e.message).toBe('La unidad fue modificada por otra persona.');
    expect(e.correlationId).toBe('abc-123');
    expect(e.fields[0]?.field).toBe('name');
  });

  it('respuesta de error no JSON usa x-request-id y mensaje genérico', async () => {
    mockFetch(new Response('boom', { status: 502, headers: { 'x-request-id': 'rid-9' } }));
    const e = (await api.get('/me').catch((x: unknown) => x)) as ApiError;
    expect(e.code).toBe('unexpected_response');
    expect(e.correlationId).toBe('rid-9');
  });

  it('fallo de red produce error recuperable status 0', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('fail')));
    const e = (await api.get('/me').catch((x: unknown) => x)) as ApiError;
    expect(e.isNetwork).toBe(true);
    expect(e.message).toMatch(/servidor/);
  });
});
