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

export const API = '/api/v1';
export const CSRF = { 'X-AquaPlan-Request': '1' };
export const SEED_DRAFT_LABEL = 'Semana actual (demo, borrador)';

/** Identificador del borrador sembrado (unidad raíz, semana actual). Requiere sesión en `page`. */
export async function seededDraftId(page: Page): Promise<string> {
  const res = await page.request.get(`${API}/schedules`);
  expect(res.ok()).toBeTruthy();
  const list = (await res.json()) as { id: string; label: string; status: string }[];
  const v = list.find((x) => x.label === SEED_DRAFT_LABEL && x.status === 'draft');
  expect(v, 'borrador sembrado').toBeTruthy();
  return v!.id;
}

/** Abre el editor de una versión y espera a la rejilla. */
export async function openEditor(page: Page, versionId: string) {
  await page.goto(`/horarios/${versionId}`);
  await expect(
    page.getByRole('grid', { name: 'Rejilla de turnos por empleado y fecha' }),
  ).toBeVisible();
}

/** Filtra la rejilla a una persona y devuelve su celda del día `nth` (0 = primer día). */
export async function personCell(page: Page, person: string, nth = 0) {
  await page.getByLabel('Buscar persona').fill(person);
  const cells = page.getByRole('gridcell', { name: new RegExp(`^${person},`) });
  await expect(cells.first()).toBeVisible();
  await expect(
    page
      .getByRole('row')
      .filter({ has: page.getByRole('rowheader', { name: new RegExp(person) }) }),
  ).toHaveCount(1);
  return cells.nth(nth);
}
