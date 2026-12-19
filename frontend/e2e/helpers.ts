import { expect, type Page } from '@playwright/test';

/** Entra con la primera identidad demo cuyo texto contiene `roleLabel` (p. ej. "Planificación"). */
export async function loginAs(page: Page, roleLabel: string, nth = 0) {
  await page.goto('/login');
  const select = page.getByLabel('Usuario de demostración');
  const options = select.locator('option').filter({ hasText: roleLabel });
  await expect(options.first()).toBeAttached();
  const value = await options.nth(nth).getAttribute('value');
  await select.selectOption(value!);
  await page.getByRole('button', { name: 'Entrar' }).click();
  await expect(page.getByRole('navigation', { name: 'Principal' })).toBeVisible();
}
