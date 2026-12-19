import { expect, test } from '@playwright/test';
import { loginAs } from './helpers';

// Requieren backend real en 127.0.0.1:8080 con `aquaplan-tools seed --seed 42 --employees 900`
// (vite hace de proxy de /api). Datos exclusivamente sintéticos.

test('Planificación ve la organización y crea una unidad', async ({ page }) => {
  await loginAs(page, 'Planificación');
  await page.getByRole('link', { name: 'Organización' }).click();
  const tree = page.getByRole('tree', { name: 'Unidades organizativas' });
  await expect(tree.getByRole('treeitem').first()).toBeVisible();

  await tree.getByRole('treeitem').first().click();
  await page.getByRole('button', { name: 'Crear unidad hija' }).click();
  const dialog = page.getByRole('dialog');
  const stamp = Date.now().toString(36);
  await dialog.getByLabel('Código').fill(`E2E-${stamp}`);
  await dialog.getByLabel('Nombre').fill(`Unidad E2E ${stamp}`);
  await dialog.getByLabel('Tipo').fill('área');
  await dialog.getByRole('button', { name: 'Crear unidad' }).click();

  await expect(page.getByText('Unidad creada.')).toBeVisible();
  await expect(
    tree.getByRole('treeitem', { name: new RegExp(`Unidad E2E ${stamp}`) }),
  ).toBeVisible();
});

test('Supervisión 1 no ve la Unidad Sintética 2', async ({ page }) => {
  await loginAs(page, 'Supervisión', 0);
  await page.getByRole('link', { name: 'Organización' }).click();
  const tree = page.getByRole('tree', { name: 'Unidades organizativas' });
  await expect(tree.getByRole('treeitem').first()).toBeVisible();
  await expect(tree.getByRole('treeitem', { name: /Unidad Sintética 2\b/ })).toHaveCount(0);
  // Sin org.write: no hay acciones de escritura.
  await tree.getByRole('treeitem').first().click();
  await expect(page.getByRole('button', { name: 'Crear unidad hija' })).toHaveCount(0);
});
