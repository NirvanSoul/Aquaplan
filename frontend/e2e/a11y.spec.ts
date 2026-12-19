import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';
import { loginAs } from './helpers';

async function serious(page: Page) {
  // Deja terminar las transiciones de color del menú antes de medir contraste.
  await page.waitForTimeout(400);
  const r = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'])
    .analyze();
  return r.violations
    .filter((v) => v.impact === 'serious' || v.impact === 'critical')
    .map(
      (v) =>
        `${v.id} (${v.impact}): ${v.nodes.map((n) => n.target.join(' ') + ' => ' + n.html.slice(0, 160) + ' ' + (n.any[0]?.message ?? '')).join(' | ')}`,
    );
}

test('axe: login sin violaciones serious/critical', async ({ page }) => {
  await page.goto('/login');
  await expect(page.getByLabel('Usuario de demostración')).toBeVisible();
  expect(await serious(page)).toEqual([]);
});

test('axe: organización, plantilla y auditoría', async ({ page }) => {
  // Sin transiciones de color en curso (axe medía colores intermedios); respeta prefers-reduced-motion.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await loginAs(page, 'Planificación');
  await page.getByRole('link', { name: 'Organización' }).click();
  const tree = page.getByRole('tree', { name: 'Unidades organizativas' });
  await tree.getByRole('treeitem').first().click();
  await expect(page.getByRole('button', { name: 'Crear unidad hija' })).toBeVisible();
  expect(await serious(page), 'organización').toEqual([]);

  await page.getByRole('link', { name: 'Plantilla' }).click();
  await expect(page.getByRole('status').filter({ hasText: /\d+ personas/ })).toHaveText(/900/);
  expect(await serious(page), 'plantilla').toEqual([]);

  await page.getByRole('link', { name: 'Auditoría' }).click();
  await expect(page.getByRole('heading', { name: 'Auditoría' })).toBeVisible();
  await expect(page.getByRole('table', { name: 'Registro de auditoría' })).toBeVisible();
  expect(await serious(page), 'auditoría').toEqual([]);
});
