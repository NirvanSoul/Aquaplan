import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError } from '../../shared/api/client';
import type { Me } from '../../shared/api/types';
import { ME_KEY } from '../auth/useMe';
import * as api from './api';
import { mockActivities, mockCalendars, mockProfiles, mockTemplates } from './mocks';
import { SchedulingConfigPage } from './SchedulingConfigPage';

vi.mock('./api', async (orig) => ({
  ...(await orig<typeof api>()),
  listActivities: vi.fn(),
  createActivity: vi.fn(),
  updateActivity: vi.fn(),
  listWorkProfiles: vi.fn(),
  createWorkProfile: vi.fn(),
  updateWorkProfile: vi.fn(),
  listShiftTemplates: vi.fn(),
  createShiftTemplate: vi.fn(),
  updateShiftTemplate: vi.fn(),
  listCalendars: vi.fn(),
  createCalendar: vi.fn(),
  updateCalendar: vi.fn(),
}));
const m = vi.mocked(api);

function meWith(...permissions: string[]): Me {
  return { grants: [{ permissions, role: 'planning', scope_unit_id: null }] } as unknown as Me;
}
function renderPage(me: Me) {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  qc.setQueryData(ME_KEY, me);
  return render(
    <QueryClientProvider client={qc}>
      <SchedulingConfigPage />
    </QueryClientProvider>,
  );
}
const WRITE = meWith('schedule.read', 'catalog.write');
const READ = meWith('schedule.read');

beforeEach(() => {
  vi.resetAllMocks();
  m.listActivities.mockResolvedValue(mockActivities);
  m.listWorkProfiles.mockResolvedValue(mockProfiles);
  m.listShiftTemplates.mockResolvedValue(mockTemplates);
  m.listCalendars.mockResolvedValue(mockCalendars);
});

describe('SchedulingConfigPage', () => {
  it('muestra la nota de datos demo sintéticos y las pestañas', async () => {
    renderPage(WRITE);
    expect(screen.getByText(/«\(demo\)» son datos sintéticos/)).toBeInTheDocument();
    expect(screen.getAllByRole('tab')).toHaveLength(4);
    await screen.findByRole('table', { name: 'Actividades' });
  });

  it('solo lectura sin catalog.write: sin acciones de escritura', async () => {
    const user = userEvent.setup();
    renderPage(READ);
    await screen.findByRole('table', { name: 'Actividades' });
    expect(screen.queryByRole('button', { name: 'Nueva actividad' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Editar/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Ver Llamadas (demo)' }));
    expect(screen.getByText(/Solo lectura/)).toBeInTheDocument();
    expect(screen.getByLabelText('Nombre')).toBeDisabled();
    expect(screen.queryByRole('button', { name: 'Guardar' })).not.toBeInTheDocument();
  });

  it('valida el formulario de actividad antes de enviar y luego crea', async () => {
    const user = userEvent.setup();
    m.createActivity.mockResolvedValue(mockActivities[0]!);
    renderPage(WRITE);
    await screen.findByRole('table', { name: 'Actividades' });
    await user.click(screen.getByRole('button', { name: 'Nueva actividad' }));
    await user.click(screen.getByRole('button', { name: 'Guardar' }));
    const name = screen.getByLabelText('Nombre');
    expect(name).toBeInvalid();
    expect(screen.getByText('El nombre es obligatorio.')).toBeInTheDocument();
    expect(m.createActivity).not.toHaveBeenCalled();
    await user.type(screen.getByLabelText('Código'), 'TRN');
    await user.type(name, 'Formación (demo)');
    await user.selectOptions(screen.getByLabelText('Tipo'), 'training');
    await user.click(screen.getByRole('button', { name: 'Guardar' }));
    await waitFor(() => expect(m.createActivity).toHaveBeenCalledTimes(1));
    expect(m.createActivity.mock.calls[0]![0]).toMatchObject({
      code: 'TRN',
      name: 'Formación (demo)',
      kind: 'training',
      active: true,
    });
  });

  it('vista previa de color con etiqueta de texto', async () => {
    const user = userEvent.setup();
    renderPage(WRITE);
    await screen.findByRole('table', { name: 'Actividades' });
    await user.click(screen.getByRole('button', { name: 'Nueva actividad' }));
    await user.selectOptions(screen.getByLabelText('Color'), 'warning');
    const preview = screen.getByText('Vista previa:').parentElement!;
    expect(within(preview).getByText('Ámbar')).toBeInTheDocument();
  });

  it('409 revision_conflict: aviso de recarga y recarga de datos', async () => {
    const user = userEvent.setup();
    m.updateActivity.mockRejectedValue(
      new ApiError({ status: 409, code: 'revision_conflict', message: 'conflicto' }),
    );
    renderPage(WRITE);
    await screen.findByRole('table', { name: 'Actividades' });
    await user.click(screen.getByRole('button', { name: 'Editar Llamadas (demo)' }));
    await user.click(screen.getByRole('button', { name: 'Guardar' }));
    expect(m.updateActivity).toHaveBeenCalledWith('a1', expect.objectContaining({ revision: 1 }));
    expect(await screen.findByText(/Otra persona modificó este elemento/)).toBeInTheDocument();
    const calls = m.listActivities.mock.calls.length;
    await user.click(screen.getByRole('button', { name: 'Recargar datos' }));
    await waitFor(() => expect(m.listActivities.mock.calls.length).toBeGreaterThan(calls));
    expect(screen.queryByRole('form')).not.toBeInTheDocument();
  });

  it('400: errores por campo asociados al control', async () => {
    const user = userEvent.setup();
    m.updateActivity.mockRejectedValue(
      new ApiError({
        status: 400,
        code: 'validation_failed',
        message: 'Datos no válidos',
        fields: [{ code: 'duplicate', field: 'name', message: 'Nombre duplicado' }],
      }),
    );
    renderPage(WRITE);
    await screen.findByRole('table', { name: 'Actividades' });
    await user.click(screen.getByRole('button', { name: 'Editar Llamadas (demo)' }));
    await user.click(screen.getByRole('button', { name: 'Guardar' }));
    const msg = await screen.findByText('Nombre duplicado');
    const input = screen.getByLabelText('Nombre');
    expect(input).toBeInvalid();
    expect(input.getAttribute('aria-describedby')).toContain(msg.id);
  });

  it('perfiles: ayuda "h min" y validación de minutos', async () => {
    const user = userEvent.setup();
    renderPage(WRITE);
    await user.click(screen.getByRole('tab', { name: 'Perfiles de jornada' }));
    await screen.findByRole('table', { name: 'Perfiles de jornada' });
    await user.click(screen.getByRole('button', { name: 'Nuevo perfil' }));
    expect(screen.getByText('= 8 h 0 min')).toBeInTheDocument();
    const paid = screen.getByLabelText('Minutos retribuidos');
    await user.clear(paid);
    await user.type(paid, '90');
    expect(screen.getByText('= 1 h 30 min')).toBeInTheDocument();
    await user.clear(paid);
    await user.type(paid, '2000');
    await user.type(screen.getByLabelText('Código'), 'X');
    await user.type(screen.getByLabelText('Nombre'), 'X');
    await user.click(screen.getByRole('button', { name: 'Guardar' }));
    expect(screen.getByText(/entre 1 y 1440/)).toBeInTheDocument();
    expect(m.createWorkProfile).not.toHaveBeenCalled();
  });

  it('plantillas: rechaza actividades solapadas y fuera de rango', async () => {
    const user = userEvent.setup();
    renderPage(WRITE);
    await user.click(screen.getByRole('tab', { name: 'Plantillas de turno' }));
    await screen.findByRole('table', { name: 'Plantillas de turno' });
    await user.click(screen.getByRole('button', { name: /^Editar Turno 6 h/ }));
    await user.click(screen.getByRole('button', { name: 'Añadir actividad' }));
    await user.click(screen.getByRole('button', { name: 'Añadir actividad' }));
    await user.selectOptions(screen.getByLabelText('Actividad 1'), 'a1');
    await user.selectOptions(screen.getByLabelText('Actividad 2'), 'a2');
    const set = async (label: string, v: string) => {
      const el = screen.getByLabelText(label);
      await user.clear(el);
      await user.type(el, v);
    };
    await set('Inicio 1', '09:00');
    await set('Fin 1', '11:00');
    await set('Inicio 2', '10:30');
    await set('Fin 2', '12:00');
    expect(screen.getAllByText('Se solapa con otra actividad.')).toHaveLength(2);
    await user.click(screen.getByRole('button', { name: 'Guardar' }));
    expect(m.updateShiftTemplate).not.toHaveBeenCalled();
    await set('Fin 2', '15:00');
    expect(screen.getByText('Debe quedar dentro del rango de la plantilla.')).toBeInTheDocument();
    await set('Inicio 2', '11:00');
    await set('Fin 2', '12:00');
    expect(screen.queryByText(/solapa|dentro del rango/)).not.toBeInTheDocument();
    m.updateShiftTemplate.mockResolvedValue(mockTemplates[1]!);
    await user.click(screen.getByRole('button', { name: 'Guardar' }));
    await waitFor(() => expect(m.updateShiftTemplate).toHaveBeenCalledTimes(1));
    expect(m.updateShiftTemplate.mock.calls[0]![1].activities).toEqual([
      { activity_id: 'a1', start_time: '09:00', end_time: '11:00' },
      { activity_id: 'a2', start_time: '11:00', end_time: '12:00' },
    ]);
  });

  it('calendarios: effective_from solo al cambiar las horas', async () => {
    const user = userEvent.setup();
    m.updateCalendar.mockResolvedValue(mockCalendars[0]!);
    renderPage(WRITE);
    await user.click(screen.getByRole('tab', { name: 'Calendarios' }));
    await screen.findByRole('table', { name: 'Calendarios' });
    await user.click(screen.getByRole('button', { name: /^Editar Calendario general/ }));
    expect(screen.queryByLabelText('Vigente desde')).not.toBeInTheDocument();
    await user.click(screen.getByLabelText('Sábado: abierto'));
    expect(screen.getByLabelText('Vigente desde')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Guardar' }));
    await waitFor(() => expect(m.updateCalendar).toHaveBeenCalledTimes(1));
    const body = m.updateCalendar.mock.calls[0]![1];
    expect(body.revision).toBe(2);
    expect(body.effective_from).toBeTruthy();
    expect(body.hours).toHaveLength(6);
  });

  it('perfiles: el descanso se etiqueta como informativo', async () => {
    const user = userEvent.setup();
    renderPage(WRITE);
    await user.click(screen.getByRole('tab', { name: 'Perfiles de jornada' }));
    await screen.findByRole('table', { name: 'Perfiles de jornada' });
    await user.click(screen.getByRole('button', { name: 'Nuevo perfil' }));
    expect(screen.getByLabelText('Descanso (informativo, lo toma el gestor)')).toBeInTheDocument();
  });

  it('calendarios: el histórico de horas es de solo lectura y no se reenvía', async () => {
    const user = userEvent.setup();
    const cal = {
      ...mockCalendars[0]!,
      hours: [
        ...mockCalendars[0]!.hours,
        {
          weekday: 1,
          opens_at: '09:00',
          closes_at: '17:00',
          valid_from: '2025-01-01',
          valid_to: '2026-01-01',
        },
      ],
    };
    m.listCalendars.mockResolvedValue([cal]);
    m.updateCalendar.mockResolvedValue(cal);
    renderPage(WRITE);
    await user.click(screen.getByRole('tab', { name: 'Calendarios' }));
    await screen.findByRole('table', { name: 'Calendarios' });
    await user.click(screen.getByRole('button', { name: /^Editar Calendario general/ }));
    expect(screen.getByText('Histórico de horas (solo lectura)')).toBeInTheDocument();
    expect(screen.queryByLabelText('Vigente desde')).not.toBeInTheDocument();
    await user.type(screen.getByLabelText('Nombre'), ' x');
    await user.click(screen.getByRole('button', { name: 'Guardar' }));
    await waitFor(() => expect(m.updateCalendar).toHaveBeenCalledTimes(1));
    expect(m.updateCalendar.mock.calls[0]![1].hours).toBeUndefined();
  });

  it('pestañas navegables con flechas', async () => {
    const user = userEvent.setup();
    renderPage(WRITE);
    const first = screen.getByRole('tab', { name: 'Actividades' });
    first.focus();
    await user.keyboard('{ArrowRight}');
    expect(screen.getByRole('tab', { name: 'Perfiles de jornada' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
  });
});
