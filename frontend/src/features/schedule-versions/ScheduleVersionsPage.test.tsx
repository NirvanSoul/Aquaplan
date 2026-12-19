import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '../../shared/api/client';
import * as endpoints from '../../shared/api/endpoints';
import type { Me, OrgUnit } from '../../shared/api/types';
import { ME_KEY } from '../auth/useMe';
import * as api from './api';
import { lastDay } from './labels';
import { mockVersions } from './mocks';
import { ScheduleVersionsPage } from './ScheduleVersionsPage';

vi.mock('./api', async (orig) => ({
  ...(await orig<typeof api>()),
  listSchedules: vi.fn(),
  createSchedule: vi.fn(),
  discardSchedule: vi.fn(),
}));
vi.mock('../../shared/api/endpoints', () => ({ listUnits: vi.fn() }));
const m = vi.mocked(api);
const units: OrgUnit[] = [
  {
    id: 'u1',
    code: 'A',
    name: 'Atención (demo)',
    kind: 'área',
    parent_id: null,
    valid_from: '2026-01-01',
    revision: 1,
  },
  {
    id: 'u2',
    code: 'S',
    name: 'Soporte (demo)',
    kind: 'área',
    parent_id: null,
    valid_from: '2026-01-01',
    revision: 1,
  },
];

const meWith = (...permissions: string[]) =>
  ({ grants: [{ permissions, role: 'planning', scope_unit_id: null }] }) as unknown as Me;

function renderPage(me: Me) {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  qc.setQueryData(ME_KEY, me);
  return render(
    <QueryClientProvider client={qc}>
      <MemoryRouter>
        <ScheduleVersionsPage />
      </MemoryRouter>
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.resetAllMocks();
  m.listSchedules.mockResolvedValue(mockVersions);
  vi.mocked(endpoints.listUnits).mockResolvedValue(units);
});

describe('ScheduleVersionsPage', () => {
  it('lista versiones con estado en texto y enlace al editor', async () => {
    renderPage(meWith('schedule.read'));
    const table = await screen.findByRole('table', { name: 'Versiones de horario' });
    expect(within(table).getByText('Borrador')).toBeInTheDocument();
    expect(within(table).getByText('Publicado')).toBeInTheDocument();
    expect(within(table).getByText('Descartado')).toBeInTheDocument();
    expect(within(table).getByRole('link', { name: /Abrir Semana 52/ })).toHaveAttribute(
      'href',
      '/horarios/v1',
    );
    expect(within(table).getAllByText(/21\/12\/2026 – 27\/12\/2026/)).toHaveLength(2);
  });

  it('sin schedule.write no hay acciones de escritura', async () => {
    renderPage(meWith('schedule.read'));
    await screen.findByRole('table');
    expect(screen.queryByRole('button', { name: 'Nuevo borrador' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Descartar/ })).not.toBeInTheDocument();
  });

  it('descartar solo en borradores; envía revision y maneja 409', async () => {
    const user = userEvent.setup();
    m.discardSchedule.mockRejectedValueOnce(
      new ApiError({ status: 409, code: 'revision_conflict', message: 'x' }),
    );
    renderPage(meWith('schedule.read', 'schedule.write'));
    await screen.findByRole('table');
    expect(screen.getAllByRole('button', { name: /^Descartar/ })).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: /Descartar Semana 52/ }));
    const dlg = screen.getByRole('dialog');
    await user.click(within(dlg).getByRole('button', { name: 'Descartar borrador' }));
    expect(m.discardSchedule).toHaveBeenCalledWith('v1', { revision: 4, reason: undefined });
    expect(await within(dlg).findByText(/Otra persona modificó este borrador/)).toBeInTheDocument();
    m.discardSchedule.mockResolvedValueOnce(undefined);
    await user.click(within(dlg).getByRole('button', { name: 'Descartar borrador' }));
    expect(await screen.findByText(/Borrador «Semana 52» descartado/)).toBeInTheDocument();
  });

  it('filtros se envían a la API', async () => {
    const user = userEvent.setup();
    renderPage(meWith('schedule.read'));
    await screen.findByRole('table');
    await user.selectOptions(screen.getByLabelText('Estado'), 'draft');
    await waitFor(() =>
      expect(m.listSchedules).toHaveBeenLastCalledWith(
        expect.objectContaining({ status: 'draft' }),
        expect.anything(),
      ),
    );
  });

  it('crear borrador: valida, copia y muestra resumen de omitidos', async () => {
    const user = userEvent.setup();
    m.createSchedule.mockResolvedValue({
      version: { ...mockVersions[0]!, id: 'new1', label: 'Semana 1' },
      skipped: [
        { employee_id: 'e1', employee_name: 'Ana (demo)', code: 'employee_not_in_unit' },
        { employee_id: 'e2', employee_name: 'Beto (demo)', code: 'employee_not_in_unit' },
        {
          employee_id: 'e3',
          employee_name: 'Cris (demo)',
          work_date: '2027-01-09',
          code: 'date_outside_period',
        },
      ],
    });
    renderPage(meWith('schedule.read', 'schedule.write'));
    await screen.findByRole('table');
    await user.click(screen.getByRole('button', { name: 'Nuevo borrador' }));
    const dlg = screen.getByRole('dialog');
    await user.click(within(dlg).getByRole('button', { name: 'Crear borrador' }));
    expect(within(dlg).getByText('Elige una unidad.')).toBeInTheDocument();
    expect(within(dlg).getByText('La etiqueta es obligatoria.')).toBeInTheDocument();
    expect(m.createSchedule).not.toHaveBeenCalled();

    const days = within(dlg).getByLabelText('Días (1–42)');
    await user.clear(days);
    await user.type(days, '50');
    await user.click(within(dlg).getByRole('button', { name: 'Crear borrador' }));
    expect(within(dlg).getByText('Indica entre 1 y 42 días.')).toBeInTheDocument();
    await user.clear(days);
    await user.type(days, '14');

    await user.selectOptions(within(dlg).getByLabelText('Unidad'), 'u1');
    await user.type(within(dlg).getByLabelText('Etiqueta'), 'Semana 1');
    await user.selectOptions(within(dlg).getByLabelText('Tipo'), 'scenario');
    await waitFor(() =>
      expect(within(dlg).getByRole('option', { name: /Semana 51/ })).toBeInTheDocument(),
    );
    expect(within(dlg).queryByRole('option', { name: /Hipótesis/ })).not.toBeInTheDocument();
    await user.selectOptions(within(dlg).getByLabelText('Copiar de (opcional)'), 'v2');
    await user.click(within(dlg).getByRole('button', { name: 'Crear borrador' }));

    await waitFor(() => expect(m.createSchedule).toHaveBeenCalledTimes(1));
    expect(m.createSchedule.mock.calls[0]![0]).toMatchObject({
      unit_id: 'u1',
      days: 14,
      kind: 'scenario',
      label: 'Semana 1',
      copy_from_version_id: 'v2',
    });
    expect(await screen.findByText(/Copia parcial: se omitieron 3 turnos/)).toBeInTheDocument();
    expect(screen.getByText('Persona fuera de la unidad: 2')).toBeInTheDocument();
    expect(screen.getByText('Fecha fuera del periodo: 1')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Abrir en el editor' })).toHaveAttribute(
      'href',
      '/horarios/new1',
    );
  });

  it('crear borrador: error 400 por campo junto al control', async () => {
    const user = userEvent.setup();
    m.createSchedule.mockRejectedValue(
      new ApiError({
        status: 400,
        code: 'validation_failed',
        message: 'Datos no válidos',
        fields: [
          { code: 'invalid', field: 'period_start', message: 'Solapa con otro plan publicado' },
        ],
      }),
    );
    renderPage(meWith('schedule.read', 'schedule.write'));
    await screen.findByRole('table');
    await user.click(screen.getByRole('button', { name: 'Nuevo borrador' }));
    const dlg = screen.getByRole('dialog');
    await user.selectOptions(within(dlg).getByLabelText('Unidad'), 'u2');
    await user.type(within(dlg).getByLabelText('Etiqueta'), 'X');
    await user.click(within(dlg).getByRole('button', { name: 'Crear borrador' }));
    expect(await within(dlg).findByText('Solapa con otro plan publicado')).toBeInTheDocument();
    expect(within(dlg).getByLabelText('Primer día')).toBeInvalid();
  });
});

describe('lastDay', () => {
  it('resta un día al fin exclusivo, también entre meses y años', () => {
    expect(lastDay('2026-12-28')).toBe('2026-12-27');
    expect(lastDay('2027-01-01')).toBe('2026-12-31');
    expect(lastDay('2028-03-01')).toBe('2028-02-29');
  });
});
