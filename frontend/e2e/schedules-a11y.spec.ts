import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { loginAs, openEditor, personCell, seededDraftId } from './helpers';

/** axe WCAG 2.0/2.1 A+AA: devuelve las violaciones serious/critical en texto legible. */
async function serious(page: Page, scope?: string) {
  await page.waitForTimeout(400); // deja terminar transiciones antes de medir contraste
  let b = new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']);
  if (scope) b = b.include(scope);
  const r = await b.analyze();
  return r.violations
    .filter((v) => v.impact === 'serious' || v.impact === 'critical')
    .map(
      (v) =>
        `${v.id} (${v.impact}, ${v.nodes.length} nodos): ` +
        v.nodes
          .slice(0, 3)
          .map(
            (n) =>
              n.target.join(' ') + ' => ' + n.html.slice(0, 140) + ' ' + (n.any[0]?.message ?? ''),
          )
          .join(' | '),
    );
}

test.describe('axe: horarios y catálogos (S2-09)', () => {
  test.beforeEach(async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await loginAs(page, 'Planificación');
  });

  test('axe: /horarios (lista de versiones) y diálogo de nuevo borrador', async ({ page }) => {
    await page.goto('/horarios');
    await expect(page.getByRole('table', { name: 'Versiones de horario' })).toBeVisible();
    expect.soft(await serious(page), 'lista').toEqual([]);
    await page.getByRole('button', { name: 'Nuevo borrador' }).click();
    await expect(page.getByRole('dialog', { name: 'Nuevo borrador de horario' })).toBeVisible();
    expect.soft(await serious(page), 'diálogo nuevo borrador').toEqual([]);
  });

  test('axe: editor semana, panel de edición abierto y vista de día', async ({ page }) => {
    await openEditor(page, await seededDraftId(page));
    await expect(
      page.getByRole('complementary', { name: 'Hallazgos de la versión' }),
    ).toBeVisible();
    expect.soft(await serious(page), 'editor semana').toEqual([]);

    const cell = await personCell(page, 'Persona 0030', 0);
    await cell.click();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('dialog', { name: 'Editar turno' })).toBeVisible();
    expect.soft(await serious(page), 'panel de edición abierto').toEqual([]);
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog', { name: 'Editar turno' })).toHaveCount(0);

    await page.getByLabel('Buscar persona').fill('');
    await page.getByRole('button', { name: 'Día', exact: true }).click();
    await expect(page.getByRole('grid', { name: /^Vista de día/ })).toBeVisible();
    await expect(
      page.getByRole('row', { name: 'Cobertura' }).getByRole('gridcell').first(),
    ).toBeVisible();
    expect.soft(await serious(page), 'editor día').toEqual([]);
  });

  test('axe: edición en bloque con selección', async ({ page }) => {
    await openEditor(page, await seededDraftId(page));
    const cell = await personCell(page, 'Persona 0031', 0);
    await cell.click();
    await page.keyboard.press('Space');
    await expect(page.getByRole('region', { name: 'Edición en bloque' })).toBeVisible();
    expect.soft(await serious(page), 'barra de bloque').toEqual([]);
  });

  test('axe: /configuracion/planificacion (cuatro pestañas y panel de edición)', async ({
    page,
  }) => {
    await page.goto('/configuracion/planificacion');
    await expect(
      page.getByRole('heading', { name: 'Configuración de planificación', level: 1 }),
    ).toBeVisible();
    for (const tab of [
      'Actividades',
      'Perfiles de jornada',
      'Plantillas de turno',
      'Calendarios',
    ]) {
      await page.getByRole('tab', { name: tab }).click();
      await expect(page.getByRole('tab', { name: tab })).toHaveAttribute('aria-selected', 'true');
      await expect(page.getByRole('tabpanel')).toBeVisible();
      await expect(page.getByText(/Cargando/)).toHaveCount(0);
      expect.soft(await serious(page), `pestaña ${tab}`).toEqual([]);
    }
    await page.getByRole('tab', { name: 'Actividades' }).click();
    await page.getByRole('button', { name: 'Nueva actividad' }).click();
    await expect(page.getByRole('form', { name: 'Nueva actividad' })).toBeVisible();
    expect.soft(await serious(page), 'formulario de actividad').toEqual([]);
  });
});
