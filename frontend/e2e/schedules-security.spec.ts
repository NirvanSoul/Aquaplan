import { expect, test, type Browser, type APIRequestContext } from '@playwright/test';
import { API, CSRF, loginAs, seededDraftId } from './helpers';

const BASE = process.env.AQUAPLAN_BASE_URL ?? 'http://127.0.0.1:8080';

/** Sesión demo con el rol indicado; devuelve el cliente HTTP con su cookie y cierra con `close()`. */
async function session(browser: Browser, role: string, nth = 0) {
  const ctx = await browser.newContext({ baseURL: BASE });
  const page = await ctx.newPage();
  await loginAs(page, role, nth);
  return { api: ctx.request as APIRequestContext, page, close: () => ctx.close() };
}

test.describe('seguridad de horarios (S2-09)', () => {
  test.describe.configure({ mode: 'serial' });

  test('CSRF: mutaciones de horarios y catálogos sin cabecera -> 403 csrf_header_missing', async ({
    browser,
  }) => {
    const s = await session(browser, 'Planificación');
    const id = await seededDraftId(s.page);
    const body = { reason: 'x' };
    const calls: [string, string][] = [
      ['post', `${API}/schedules`],
      ['post', `${API}/schedules/${id}/shifts`],
      ['put', `${API}/schedules/${id}/shifts/00000000-0000-0000-0000-000000000000`],
      ['delete', `${API}/schedules/${id}/shifts/00000000-0000-0000-0000-000000000000?revision=1`],
      ['post', `${API}/schedules/${id}/shifts/bulk`],
      ['post', `${API}/schedules/${id}/discard`],
      ['post', `${API}/scheduling/activities`],
      ['patch', `${API}/scheduling/activities/00000000-0000-0000-0000-000000000000`],
      ['post', `${API}/scheduling/work-profiles`],
      ['post', `${API}/scheduling/shift-templates`],
      ['post', `${API}/scheduling/calendars`],
    ];
    for (const [m, url] of calls) {
      const r = await s.api.fetch(url, { method: m.toUpperCase(), data: body });
      expect(r.status(), `${m} ${url}`).toBe(403);
      expect((await r.json()).error.code, `${m} ${url}`).toBe('csrf_header_missing');
    }
    // El borrador sigue editable (ninguna de las llamadas lo tocó)
    const list = (await (await s.api.get(`${API}/schedules`)).json()) as {
      id: string;
      status: string;
    }[];
    expect(list.find((v) => v.id === id)?.status).toBe('draft');
    await s.close();
  });

  test('ámbito: un supervisor no ve versiones fuera de su unidad (404) y no puede mutarlas', async ({
    browser,
  }) => {
    const plan = await session(browser, 'Planificación');
    const id = await seededDraftId(plan.page);
    const sup = await session(browser, 'Supervisión', 0);
    const lista = await sup.api.get(`${API}/schedules`);
    expect(lista.status()).toBe(200);
    expect((await lista.json()).some((v: { id: string }) => v.id === id)).toBe(false);
    for (const p of [
      '',
      '/findings',
      '/coverage?date=2026-12-14&block_minutes=30',
      '/export.csv',
    ]) {
      const r = await sup.api.get(`${API}/schedules/${id}${p}`);
      expect(r.status(), `GET ${p}`).toBe(404);
    }
    // Cuerpos válidos: la autorización debe rechazar (con `{}` el extractor JSON responde 400 antes; ver informe).
    const det = await (await plan.api.get(`${API}/schedules/${id}`)).json();
    const sh = det.shifts[0];
    const shiftBody = {
      employee_id: sh.employee_id,
      work_date: sh.work_date,
      start_time: '08:30',
      end_time: '09:30',
      modality: 'onsite',
      activities: [],
    };
    const tpl = (await (await plan.api.get(`${API}/scheduling/shift-templates`)).json())[0];
    for (const [m, p, data] of [
      ['post', '/shifts', shiftBody],
      ['put', `/shifts/${sh.id}`, { ...shiftBody, revision: sh.revision }],
      ['delete', `/shifts/${sh.id}?revision=${sh.revision}`, undefined],
      [
        'post',
        '/shifts/bulk',
        {
          template_id: tpl.id,
          employee_ids: [sh.employee_id],
          dates: [sh.work_date],
          on_existing: 'skip',
        },
      ],
      ['post', '/discard', { revision: 1 }],
    ] as const) {
      const r = await sup.api.fetch(`${API}/schedules/${id}${p}`, {
        method: m,
        headers: CSRF,
        data,
      });
      expect([403, 404], `${m} ${p}`).toContain(r.status());
    }
    // Sin permiso de escritura en su propia unidad: crear -> 403
    const units = (await (await plan.api.get(`${API}/org/units?on=2026-12-19`)).json()) as {
      id: string;
      name: string;
    }[];
    const u1 = units.find((u) => u.name === 'Unidad Sintética 1')!;
    const crear = await sup.api.post(`${API}/schedules`, {
      headers: CSRF,
      data: {
        unit_id: u1.id,
        period_start: '2026-12-14',
        days: 7,
        kind: 'plan',
        label: 'no debe crearse',
      },
    });
    expect(crear.status()).toBe(403);
    // Catálogos: escribir -> 403
    const cat = await sup.api.post(`${API}/scheduling/activities`, {
      headers: CSRF,
      data: {
        code: 'NOPE',
        name: 'x',
        kind: 'work',
        is_paid: true,
        counts_toward_capacity: false,
        color_token: 'primary',
        active: true,
      },
    });
    expect(cat.status()).toBe(403);
    await sup.close();
    await plan.close();
  });

  test('agente: GET /schedules -> 403 y la versión no es accesible', async ({ browser }) => {
    const plan = await session(browser, 'Planificación');
    const id = await seededDraftId(plan.page);
    const ag = await session(browser, 'Agente', 0);
    expect((await ag.api.get(`${API}/schedules`)).status()).toBe(403);
    expect([403, 404]).toContain((await ag.api.get(`${API}/schedules/${id}`)).status());
    expect((await ag.api.get(`${API}/scheduling/activities`)).status()).toBe(403);
    await ag.close();
    await plan.close();
  });

  test('CSV: celdas que empiezan por = + - @ se prefijan con comilla simple', async ({
    browser,
  }) => {
    const plan = await session(browser, 'Planificación');
    const id = await seededDraftId(plan.page);
    const det = await (await plan.api.get(`${API}/schedules/${id}`)).json();
    const emp = det.employees.find(
      (e: { display_name: string }) => e.display_name === 'Persona 0030',
    );
    const payloads = ['=1+1', '+SUM(A1)', '-2+3', '@cmd'];
    const shifts = det.shifts.filter((s: { employee_id: string }) => s.employee_id === emp.id);
    expect(shifts.length).toBeGreaterThanOrEqual(payloads.length);
    for (let i = 0; i < payloads.length; i++) {
      const s = shifts[i];
      const r = await plan.api.put(`${API}/schedules/${id}/shifts/${s.id}`, {
        headers: CSRF,
        data: {
          employee_id: s.employee_id,
          work_date: s.work_date,
          start_time: s.start_time,
          end_time: s.end_time,
          modality: s.modality,
          note: payloads[i],
          template_id: s.template_id,
          revision: s.revision,
          activities: s.activities.map(
            (a: { activity_id: string; start_time: string; end_time: string }) => ({
              activity_id: a.activity_id,
              start_time: a.start_time,
              end_time: a.end_time,
            }),
          ),
        },
      });
      expect(r.status(), `PUT nota ${payloads[i]}`).toBe(200);
    }
    const csv = await (await plan.api.get(`${API}/schedules/${id}/export.csv`)).text();
    expect(csv.charCodeAt(0)).toBe(0xfeff); // BOM
    expect(csv).toContain('DATOS SINTÉTICOS');
    for (const p of payloads) {
      expect(csv, `crudo ${p}`).toContain(`;'${p};`.replace(/;$/, ''));
      // ninguna celda empieza con el payload sin prefijar
      const raw = new RegExp(`(^|;|\\n)"?${p.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`, 'm');
      expect(raw.test(csv), `celda sin prefijo ${p}`).toBe(false);
    }
    await plan.close();
  });

  test('errores: ruta mal formada y cuerpos inválidos no filtran trazas ni detalles internos', async ({
    browser,
  }) => {
    const plan = await session(browser, 'Planificación');
    const id = await seededDraftId(plan.page);
    const leaks =
      /panicked|backtrace|stack trace|\bat [\w:]+::|\.rs:\d+|sqlx|postgres|SELECT |relation "|thread '/i;
    const probes: [string, string, unknown?][] = [
      ['get', `${API}/schedules/not-a-uuid`],
      ['get', `${API}/schedules/${id}/shifts/zzz`],
      ['get', `${API}/schedules/not-a-uuid/findings`],
      ['get', `${API}/schedules/${id}/coverage?date=garbage&block_minutes=-5`],
      ['get', `${API}/schedules/${id}/coverage?date=2026-12-14&block_minutes=0`],
      ['get', `${API}/schedules?from=nope&to=nope&status=%27%3BDROP%20TABLE%20x`],
      ['post', `${API}/schedules`, { unit_id: 'x', period_start: 'y', days: 99999 }],
      [
        'post',
        `${API}/schedules/${id}/shifts/bulk`,
        { template_id: '1', employee_ids: [], dates: [], on_existing: 'boom' },
      ],
    ];
    const resumen: string[] = [];
    for (const [m, url, data] of probes) {
      const r = await plan.api.fetch(url, {
        method: m.toUpperCase(),
        headers: m === 'get' ? {} : CSRF,
        data,
      });
      const text = await r.text();
      resumen.push(`${m} ${url.replace(API, '')} -> ${r.status()} ${r.headers()['content-type']}`);
      expect(r.status(), `${m} ${url}`).toBeLessThan(500);
      expect(text, `fuga en ${url}: ${text.slice(0, 200)}`).not.toMatch(leaks);
    }
    console.log(resumen.join('\n'));
    await plan.close();
  });
});
