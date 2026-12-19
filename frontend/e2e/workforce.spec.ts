import { expect, test } from '@playwright/test';
import { loginAs } from './helpers';

test('la plantilla muestra 900 personas y la búsqueda filtra', async ({ page }) => {
  await loginAs(page, 'Planificación');
  await page.getByRole('link', { name: 'Plantilla' }).click();
  await expect(page.getByRole('status').filter({ hasText: /\d+ personas/ })).toHaveText(
    /900 personas/,
  );
  await page.getByLabel('Buscar por nombre').fill('Persona 04');
  await expect(page.getByRole('status').filter({ hasText: /persona/ })).not.toHaveText(
    /900 personas/,
  );
  await expect(page.getByRole('status').filter({ hasText: /personas/ })).toHaveText(/\d+ personas/);
  const rows = await page.getByRole('table', { name: 'Plantilla' }).getByRole('row').count();
  expect(rows).toBeGreaterThan(1);
  expect(rows).toBeLessThan(200);
});
