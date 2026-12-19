import { expect, test } from '@playwright/test';
import { loginAs } from './helpers';

test('1366×768: sin scroll horizontal de página en cada pantalla', async ({ page }) => {
  await page.setViewportSize({ width: 1366, height: 768 });
  await loginAs(page, 'Planificación');
  for (const [link, ready] of [
    ['Organización', page.getByRole('tree', { name: 'Unidades organizativas' })],
    ['Plantilla', page.getByRole('table', { name: 'Plantilla' })],
    ['Auditoría', page.getByRole('table', { name: 'Registro de auditoría' })],
  ] as const) {
    await page.getByRole('link', { name: link }).click();
    await expect(ready).toBeVisible();
    const overflow = await page.evaluate<number>(
      'document.documentElement.scrollWidth - document.documentElement.clientWidth',
    );
    expect(overflow, `${link}: desbordamiento horizontal`).toBeLessThanOrEqual(0);
  }
});
