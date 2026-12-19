import { expect, test, type Page } from '@playwright/test';
import { loginAs } from './helpers';

const iso = (d: Date) => d.toISOString().slice(0, 10);
const daysAgo = (n: number) => iso(new Date(Date.now() - n * 86_400_000));

async function createUnit(
  page: Page,
  parentName: RegExp,
  code: string,
  name: string,
  from: string,
) {
  const tree = page.getByRole('tree', { name: 'Unidades organizativas' });
  await tree.getByRole('treeitem', { name: parentName }).first().click();
  await page.getByRole('button', { name: 'Crear unidad hija' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('Código').fill(code);
  await dialog.getByLabel('Nombre').fill(name);
  await dialog.getByLabel('Tipo').fill('área');
  await dialog.getByLabel('Vigente desde').fill(from);
  await dialog.getByRole('button', { name: 'Crear unidad' }).click();
  await expect(page.getByText('Unidad creada.')).toBeVisible();
  await expect(tree.getByRole('treeitem', { name: new RegExp(name) })).toBeVisible();
}

test('crear → mover → ciclo rechazado → archivar → ver a fecha anterior → auditoría', async ({
  page,
}) => {
  const stamp = Date.now().toString(36);
  const nameX = `E2E-X ${stamp}`;
  const nameY = `E2E-Y ${stamp}`;
  const from = daysAgo(10);
  const moveFrom = daysAgo(5);
  const archiveFrom = daysAgo(2);
  const before = daysAgo(8);

  await loginAs(page, 'Planificación');
  await page.getByRole('link', { name: 'Organización' }).click();
  const tree = page.getByRole('tree', { name: 'Unidades organizativas' });
  await expect(tree.getByRole('treeitem').first()).toBeVisible();

  const rootName = (await tree.getByRole('treeitem').first().innerText()).split('\n')[0]!.trim();
  const rootRe = new RegExp(rootName.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  await createUnit(page, rootRe, `X-${stamp}`, nameX, from);
  await createUnit(page, rootRe, `Y-${stamp}`, nameY, from);

  // Mover X dentro de Y desde moveFrom.
  await tree.getByRole('treeitem', { name: new RegExp(nameX) }).click();
  await page.getByRole('button', { name: 'Mover', exact: true }).click();
  let dialog = page.getByRole('dialog');
  await dialog.getByLabel('Nuevo padre').selectOption({ label: `${nameY} (Y-${stamp})` });
  await dialog.getByLabel('Fecha efectiva').fill(moveFrom);
  await dialog.getByRole('button', { name: 'Mover unidad' }).click();
  await expect(page.getByText('Unidad movida.')).toBeVisible();

  // Ciclo: mover Y dentro de X (X ya es hija de Y) debe rechazarse con mensaje.
  await tree
    .getByRole('treeitem', { name: new RegExp(nameY) })
    .first()
    .click();
  await page.getByRole('button', { name: 'Mover', exact: true }).click();
  dialog = page.getByRole('dialog');
  await dialog.getByLabel('Nuevo padre').selectOption({ label: `${nameX} (X-${stamp})` });
  await dialog.getByLabel('Fecha efectiva').fill(archiveFrom);
  await dialog.getByRole('button', { name: 'Mover unidad' }).click();
  await expect(dialog.getByRole('alert')).toBeVisible();
  await expect(dialog.getByRole('alert')).toContainText(/ciclo/i);
  await dialog
    .getByRole('button', { name: /Cancelar|Cerrar/ })
    .first()
    .click();

  // Archivar X.
  await tree
    .getByRole('treeitem', { name: new RegExp(nameX) })
    .first()
    .click();
  await page.getByRole('button', { name: 'Archivar', exact: true }).click();
  dialog = page.getByRole('dialog');
  await dialog.getByLabel('Fecha de archivado').fill(archiveFrom);
  await dialog.getByRole('checkbox').check();
  await dialog.getByRole('button', { name: 'Archivar', exact: true }).click();
  await expect(page.getByText('Unidad archivada.')).toBeVisible();

  // Hoy X ya no está vigente...
  await expect(tree.getByRole('treeitem', { name: new RegExp(nameX) })).toHaveCount(0);
  // ...pero a una fecha anterior a mover y archivar, X existe colgando de la raíz y Y sin hijos.
  await page.getByLabel('Ver organización a fecha').fill(before);
  await expect(tree.getByRole('treeitem', { name: new RegExp(nameX) })).toBeVisible();
  const itemX = tree.getByRole('treeitem', { name: new RegExp(nameX) });
  const itemY = tree.getByRole('treeitem', { name: new RegExp(nameY) }).first();
  expect(await itemX.getAttribute('aria-level')).toBe(await itemY.getAttribute('aria-level'));

  // Auditoría: create x2, move, archive y el intento de ciclo no deja traza.
  await page.getByRole('link', { name: 'Auditoría' }).click();
  const table = page.getByRole('table', { name: 'Registro de auditoría' });
  await expect(table).toBeVisible();
  const actions = (await table.getByRole('row').allInnerTexts()).join('\n');
  for (const frag of [/create/i, /move/i, /archive/i]) expect(actions).toMatch(frag);
});
