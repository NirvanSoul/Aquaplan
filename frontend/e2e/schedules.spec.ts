import { expect, test } from '@playwright/test';
import { API, CSRF, loginAs, openEditor, personCell, seededDraftId } from './helpers';

// Sprint 2 (S2-09): edición de horarios contra el servidor real. Serie: comparten la misma base.
test.describe.configure({ mode: 'serial' });

test('planificación abre /horarios, el borrador sembrado y la rejilla muestra filas', async ({
  page,
}) => {
  await loginAs(page, 'Planificación');
  await page.getByRole('link', { name: 'Horarios' }).click();
  await expect(page).toHaveURL(/\/horarios$/);
  const table = page.getByRole('table', { name: 'Versiones de horario' });
  await expect(table).toBeVisible();
  await page.getByRole('link', { name: /^Abrir Semana actual \(demo, borrador\)/ }).click();
  await expect(page).toHaveURL(/\/horarios\/[0-9a-f-]{36}$/);
  const grid = page.getByRole('grid', { name: 'Rejilla de turnos por empleado y fecha' });
  await expect(grid).toBeVisible();
  // virtualizado: al menos varias filas de datos más la cabecera
  expect(await grid.getByRole('row').count()).toBeGreaterThan(10);
  await expect(page.getByText(/\d+ personas · \d+ turnos/)).toBeVisible();
  await expect(page.getByRole('button', { name: 'Semana' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
});

test('editar turno por teclado (Enter), cambiar el fin y guardar persiste tras recargar', async ({
  page,
}) => {
  await loginAs(page, 'Planificación');
  const id = await seededDraftId(page);
  await openEditor(page, id);
  // Persona 0065: sin perfil de jornada (aviso, no bloqueo) y un solo bloque de llamadas 08:30–14:30.
  const cell = await personCell(page, 'Persona 0065', 0);
  await cell.click();
  await page.keyboard.press('Enter');
  const dlg = page.getByRole('dialog', { name: 'Editar turno' });
  await expect(dlg).toBeVisible();
  await dlg.getByLabel('Fin', { exact: true }).fill('15:00');
  await dlg.getByLabel('Fin act. 1').fill('15:00');
  await dlg.getByRole('button', { name: 'Guardar turno' }).click();
  await expect(page.getByText('Turno guardado.')).toBeVisible();
  await page.getByRole('button', { name: 'Cerrar' }).filter({ hasText: 'Cerrar' }).click();
  await expect(dlg).toHaveCount(0);
  await page.reload();
  const again = await personCell(page, 'Persona 0065', 0);
  await expect(again).toHaveAccessibleName(/turno 08:30-15:00/);
});

test('edición inválida bloqueada: quitar el almuerzo de una persona de 8 h', async ({ page }) => {
  await loginAs(page, 'Planificación');
  const id = await seededDraftId(page);
  await openEditor(page, id);
  const cell = await personCell(page, 'Persona 0020', 1);
  await cell.click();
  await page.keyboard.press('Enter');
  const dlg = page.getByRole('dialog', { name: 'Editar turno' });
  await dlg.getByRole('button', { name: /^Quitar actividad 2 \(Almuerzo/ }).click();
  await dlg.getByRole('button', { name: 'Guardar turno' }).click();
  await expect(
    dlg.getByText('El servidor rechazó el turno por las reglas de validación.'),
  ).toBeVisible();
  await expect(dlg.getByText(/minutos de almuerzo; el perfil indica 60/)).toBeVisible();
  await page.keyboard.press('Escape');
  await page.reload();
  const again = await personCell(page, 'Persona 0020', 1);
  await expect(again).toHaveAccessibleName(/Almuerzo/);
});

test('edición inválida bloqueada: actividad con capacidad fuera de 08:30–18:30', async ({
  page,
}) => {
  await loginAs(page, 'Planificación');
  const id = await seededDraftId(page);
  await openEditor(page, id);
  const cell = await personCell(page, 'Persona 0021', 2);
  await cell.click();
  await page.keyboard.press('Enter');
  const dlg = page.getByRole('dialog', { name: 'Editar turno' });
  await dlg.getByLabel('Fin', { exact: true }).fill('19:00');
  await dlg.getByLabel('Fin act. 3').fill('19:00');
  await dlg.getByRole('button', { name: 'Guardar turno' }).click();
  await expect(
    dlg.getByText('El servidor rechazó el turno por las reglas de validación.'),
  ).toBeVisible();
  await expect(dlg.getByText(/queda fuera del horario de apertura \(08:30–18:30\)/)).toBeVisible();
  await page.keyboard.press('Escape');
  await page.reload();
  await expect(await personCell(page, 'Persona 0021', 2)).toHaveAccessibleName(/turno 08:30-17:30/);
});

test('edición en bloque: aplicar plantilla a unas celdas con reemplazo', async ({ page }) => {
  await loginAs(page, 'Planificación');
  const id = await seededDraftId(page);
  await openEditor(page, id);
  const first = await personCell(page, 'Persona 0023', 0);
  await first.click();
  await page.keyboard.press('Space');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Space');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Space');
  const bar = page.getByRole('region', { name: 'Edición en bloque' });
  await expect(bar).toContainText('3 celdas seleccionadas');
  await bar
    .getByLabel('Plantilla a aplicar')
    .selectOption({ label: 'Turno 8 h (demo, ventana de almuerzo pendiente de confirmar)' });
  await bar.getByLabel('Reemplazar').check();
  await bar.getByRole('button', { name: 'Aplicar plantilla…' }).click();
  const confirm = page.getByRole('dialog', { name: 'Confirmar edición en bloque' });
  await expect(confirm).toContainText('3 turnos');
  await confirm.getByRole('button', { name: 'Aplicar a 3 turnos' }).click();
  const res = page.getByRole('dialog', { name: 'Resultado de la edición en bloque' });
  await expect(res).toContainText('Reemplazados: 3');
  await expect(res).toContainText('Creados: 0');
  await res.getByRole('button', { name: 'Cerrar' }).filter({ hasText: 'Cerrar' }).click();
});

// Regresión QA-S2-01: en una compilación anterior, filtrar por una persona de las primeras filas y hacer clic
// en una celda lanzaba "Unexpected Application Error ... reading 'index'" (ScheduleGrid). Ya no se reproduce.
test('regresión QA-S2-01: filtrar por una persona de las primeras filas y hacer clic no rompe la rejilla', async ({
  page,
}) => {
  await loginAs(page, 'Planificación');
  await openEditor(page, await seededDraftId(page));
  const cell = await personCell(page, 'Persona 0002', 0);
  await cell.click();
  await expect(page.getByText('Unexpected Application Error!')).toHaveCount(0);
  await expect(
    page.getByRole('grid', { name: 'Rejilla de turnos por empleado y fecha' }),
  ).toBeVisible();
});

test('vista de día muestra números de cobertura', async ({ page }) => {
  await loginAs(page, 'Planificación');
  const id = await seededDraftId(page);
  await openEditor(page, id);
  await page.getByRole('button', { name: 'Día', exact: true }).click();
  const grid = page.getByRole('grid', { name: /^Vista de día/ });
  await expect(grid).toBeVisible();
  const cov = grid.getByRole('row', { name: 'Cobertura' });
  const first = cov.getByRole('gridcell').first();
  await expect(first).toHaveAccessibleName(
    /08:30–09:00: \d+ personas cubren el bloque, \d+ parciales/,
  );
  const n = Number((await first.getAttribute('aria-label'))!.match(/: (\d+) personas/)![1]);
  expect(n).toBeGreaterThan(100);
  expect(await cov.getByRole('gridcell').count()).toBe(20); // 20 bloques de 30 min (08:30–18:30)
});

test('el panel de hallazgos lista avisos no_work_profile', async ({ page }) => {
  await loginAs(page, 'Planificación');
  const id = await seededDraftId(page);
  await openEditor(page, id);
  const panel = page.getByRole('complementary', { name: 'Hallazgos de la versión' });
  const warnings = panel.getByRole('region', { name: 'Avisos' });
  await expect(warnings).toBeVisible();
  await expect(warnings.getByText(/no tiene perfil de jornada vigente/).first()).toBeVisible();
  await expect(warnings.getByRole('button').first()).toContainText(/Persona 00\d\d/);
  // La API confirma el código estable
  const f = await (await page.request.get(`${API}/schedules/${id}/findings`)).json();
  expect(f.findings.some((x: { code: string }) => x.code === 'no_work_profile')).toBe(true);
});

test('exportar CSV descarga un fichero con DATOS SINTÉTICOS', async ({ page }) => {
  await loginAs(page, 'Planificación');
  const id = await seededDraftId(page);
  await openEditor(page, id);
  const [dl] = await Promise.all([
    page.waitForEvent('download'),
    page.getByRole('link', { name: 'Exportar CSV' }).click(),
  ]);
  expect(dl.suggestedFilename()).toMatch(/\.csv$/i);
  const path = await dl.path();
  const fs = await import('node:fs/promises');
  const text = await fs.readFile(path, 'utf8');
  expect(text).toContain('DATOS SINTÉTICOS');
  expect(text.split('\n').length).toBeGreaterThan(100);
});

test('crear un borrador copiando y descartarlo', async ({ page }) => {
  await loginAs(page, 'Planificación');
  await page.goto('/horarios');
  const label = `E2E copia ${Date.now()}`;
  await page.getByRole('button', { name: 'Nuevo borrador' }).first().click();
  const dlg = page.getByRole('dialog', { name: 'Nuevo borrador de horario' });
  await dlg.getByLabel('Unidad').selectOption({ label: 'Organización Sintética' });
  await dlg.getByLabel('Primer día').fill('2026-12-28');
  await dlg.getByLabel('Días (1–42)').fill('7');
  await dlg.getByLabel('Etiqueta').fill(label);
  await dlg.getByLabel('Copiar de (opcional)').selectOption({ index: 1 });
  await dlg.getByRole('button', { name: 'Crear borrador' }).click();
  const done = page.getByRole('dialog', { name: 'Borrador creado' });
  await expect(done).toContainText(label);
  await done.getByRole('button', { name: 'Cerrar' }).filter({ hasText: 'Cerrar' }).click();
  const row = page.getByRole('row').filter({ hasText: label });
  await expect(row).toBeVisible();
  await expect(row).toContainText(/\d{3,}/); // número de turnos copiados
  await row.getByRole('button', { name: new RegExp(`^Descartar ${label}`) }).click();
  await page
    .getByRole('dialog', { name: 'Descartar borrador' })
    .getByRole('button', { name: 'Descartar borrador' })
    .click();
  await expect(page.getByText(`Borrador «${label}» descartado.`)).toBeVisible();
  await expect(row).toContainText('Descartado');
  await expect(row.getByRole('button', { name: /^Descartar/ })).toHaveCount(0);
});

test('catálogo: crear actividad, editar con revisión, detectar conflicto y desactivar', async ({
  page,
}) => {
  await loginAs(page, 'Planificación');
  await page.goto('/configuracion/planificacion');
  await expect(
    page.getByRole('heading', { name: 'Configuración de planificación', level: 1 }),
  ).toBeVisible();
  const code = `E2E${Date.now()}`;
  const name = `Actividad ${code} (demo)`;
  await page.getByRole('button', { name: 'Nueva actividad' }).click();
  let form = page.getByRole('form', { name: 'Nueva actividad' });
  await form.getByLabel('Código').fill(code);
  await form.getByLabel('Nombre').fill(name);
  await form.getByRole('button', { name: 'Guardar' }).click();
  const row = page.getByRole('row').filter({ hasText: code });
  await expect(row).toContainText('Activa');

  // Primera edición (revisión 1 -> 2)
  await row.getByRole('button', { name: `Editar ${name}` }).click();
  form = page.getByRole('form', { name: `Actividad: ${name}` });
  await form.getByLabel('Nombre').fill(`${name} v2`);
  await form.getByRole('button', { name: 'Guardar' }).click();
  await expect(page.getByRole('row').filter({ hasText: `${name} v2` })).toBeVisible();

  // Conflicto: otra sesión modifica antes de guardar
  const list = (await (await page.request.get(`${API}/scheduling/activities`)).json()) as {
    id: string;
    code: string;
    revision: number;
  }[];
  const act = list.find((a) => a.code === code)!;
  await page
    .getByRole('row')
    .filter({ hasText: code })
    .getByRole('button', { name: `Editar ${name} v2` })
    .click();
  const patch = await page.request.patch(`${API}/scheduling/activities/${act.id}`, {
    headers: CSRF,
    data: { name: `${name} v3`, revision: act.revision, reason: 'e2e conflicto' },
  });
  expect(patch.ok()).toBeTruthy();
  form = page.getByRole('form', { name: `Actividad: ${name} v2` });
  await form.getByLabel('Nombre').fill(`${name} v2b`);
  await form.getByRole('button', { name: 'Guardar' }).click();
  await expect(form.getByText(/Otra persona modificó este elemento/)).toBeVisible();
  await form.getByRole('button', { name: 'Recargar datos' }).click();

  // Desactivar (nunca borrar)
  await page
    .getByRole('row')
    .filter({ hasText: code })
    .getByRole('button', { name: `Editar ${name} v3` })
    .click();
  form = page.getByRole('form', { name: `Actividad: ${name} v3` });
  await form.getByLabel('Activa').uncheck();
  await form.getByRole('button', { name: 'Guardar' }).click();
  await expect(page.getByRole('row').filter({ hasText: code })).toContainText('Inactiva');
});

test('supervisor: editor en solo lectura, sin botones de escritura', async ({ browser }) => {
  // Planificación prepara un borrador en la unidad del supervisor 1.
  const pctx = await browser.newContext({
    baseURL: process.env.AQUAPLAN_BASE_URL ?? 'http://127.0.0.1:8080',
  });
  const plan = await pctx.newPage();
  await loginAs(plan, 'Planificación');
  const units = (await (await plan.request.get(`${API}/org/units?on=2026-12-19`)).json()) as {
    id: string;
    name: string;
  }[];
  const u1 = units.find((u) => u.name === 'Unidad Sintética 1')!;
  const label = `E2E supervisor ${Date.now()}`;
  const created = await plan.request.post(`${API}/schedules`, {
    headers: CSRF,
    data: { unit_id: u1.id, period_start: '2026-12-14', days: 7, kind: 'plan', label },
  });
  expect(created.status()).toBe(201);
  await pctx.close();

  const sctx = await browser.newContext({
    baseURL: process.env.AQUAPLAN_BASE_URL ?? 'http://127.0.0.1:8080',
  });
  const page = await sctx.newPage();
  await loginAs(page, 'Supervisión', 0);
  await page.goto('/horarios');
  await expect(page.getByRole('button', { name: 'Nuevo borrador' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: /^Descartar/ })).toHaveCount(0);
  await page.getByRole('link', { name: new RegExp(`^Abrir ${label}`) }).click();
  await expect(page.getByText(/Modo solo lectura/)).toBeVisible();
  await expect(page.getByRole('region', { name: 'Edición en bloque' })).toHaveCount(0);
  await expect(page.getByRole('link', { name: 'Exportar CSV' })).toBeVisible();
  await sctx.close();
});

test('agente: sin acceso a /horarios', async ({ page }) => {
  await loginAs(page, 'Agente', 0);
  await expect(
    page.getByRole('navigation', { name: 'Principal' }).getByRole('link', { name: 'Horarios' }),
  ).toHaveCount(0);
  await page.goto('/horarios');
  await expect(page.getByText(/Sin acceso/i).first()).toBeVisible();
  expect((await page.request.get(`${API}/schedules`)).status()).toBe(403);
});

test('concurrencia: dos contextos editan el mismo turno, el segundo guardado ve el conflicto de revisión', async ({
  browser,
}) => {
  const base = process.env.AQUAPLAN_BASE_URL ?? 'http://127.0.0.1:8080';
  const [ca, cb] = [
    await browser.newContext({ baseURL: base }),
    await browser.newContext({ baseURL: base }),
  ];
  const [a, b] = [await ca.newPage(), await cb.newPage()];
  await loginAs(a, 'Planificación');
  await loginAs(b, 'Planificación');
  const id = await seededDraftId(a);
  const open = async (p: typeof a) => {
    await openEditor(p, id);
    const cell = await personCell(p, 'Persona 0022', 3);
    await cell.click();
    await p.keyboard.press('Enter');
    const d = p.getByRole('dialog', { name: 'Editar turno' });
    await expect(d).toBeVisible();
    return d;
  };
  const da = await open(a);
  const db = await open(b);
  await da.getByLabel('Nota').fill('cambio de A');
  await da.getByRole('button', { name: 'Guardar turno' }).click();
  await expect(da).toHaveCount(0);
  await db.getByLabel('Nota').fill('cambio de B');
  await db.getByRole('button', { name: 'Guardar turno' }).click();
  await expect(db.getByText(/Otra persona modificó este turno/)).toBeVisible();
  await db.getByRole('button', { name: 'Recargar turno' }).click();
  await ca.close();
  await cb.close();
});
