import { expect, test } from '@playwright/test';
import { loginAs } from './helpers';

test('Planificación ve todas las pantallas y la navegación completa', async ({ page }) => {
  await loginAs(page, 'Planificación');
  const nav = page.getByRole('navigation', { name: 'Principal' });
  for (const l of ['Organización', 'Plantilla', 'Auditoría', 'Prototipo rejilla (sintético)'])
    await expect(nav.getByRole('link', { name: l })).toBeVisible();
  await page.getByRole('link', { name: 'Organización' }).click();
  const tree = page.getByRole('tree', { name: 'Unidades organizativas' });
  await expect(tree.getByRole('treeitem', { name: /Unidad Sintética 2\b/ })).toBeVisible();
});

test('Supervisión 1 no ve la Unidad Sintética 2 ni la auditoría', async ({ page }) => {
  await loginAs(page, 'Supervisión', 0);
  await page.getByRole('link', { name: 'Organización' }).click();
  const tree = page.getByRole('tree', { name: 'Unidades organizativas' });
  await expect(tree.getByRole('treeitem').first()).toBeVisible();
  await expect(tree.getByRole('treeitem', { name: /Unidad Sintética 2\b/ })).toHaveCount(0);
  await expect(
    page.getByRole('navigation', { name: 'Principal' }).getByRole('link', { name: 'Auditoría' }),
  ).toHaveCount(0);
});

test('Gestor ve "Sin acceso"', async ({ page }) => {
  await loginAs(page, 'Gestor');
  await expect(page.getByText(/Sin acceso/i).first()).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Principal' }).getByRole('link')).toHaveCount(
    0,
  );
});

test('el prototipo de rejilla carga en su ruta', async ({ page }) => {
  await loginAs(page, 'Planificación');
  await page.getByRole('link', { name: 'Prototipo rejilla (sintético)' }).click();
  await expect(page).toHaveURL(/\/prototipo-rejilla$/);
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
});
