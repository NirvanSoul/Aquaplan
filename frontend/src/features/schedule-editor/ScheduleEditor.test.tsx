import { QueryClientProvider } from '@tanstack/react-query';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { createQueryClient } from '../../app/queryClient';
import { createMockServer, makeMockSchedule } from './mocks';
import type { MockServerOptions } from './mocks';
import { ScheduleEditor } from './ScheduleEditorPage';
import { validateLocal } from './ShiftEditor';

// jsdom no hace layout: se simula un viewport de 1000x600.
beforeAll(() => {
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', { configurable: true, value: 600 });
  Object.defineProperty(HTMLElement.prototype, 'clientWidth', { configurable: true, value: 1000 });
  Object.defineProperty(HTMLElement.prototype, 'offsetHeight', { configurable: true, value: 600 });
  Object.defineProperty(HTMLElement.prototype, 'offsetWidth', { configurable: true, value: 1000 });
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  Element.prototype.scrollIntoView ??= () => {};
});
afterEach(() => vi.unstubAllGlobals());

function setup(n: number, options: MockServerOptions = {}, status?: 'draft' | 'published') {
  const server = createMockServer(makeMockSchedule(n, { status }), options);
  vi.stubGlobal('fetch', vi.fn(server.handler));
  render(
    <QueryClientProvider client={createQueryClient()}>
      <ScheduleEditor versionId="ver-1" />
    </QueryClientProvider>,
  );
  return server;
}
const calls = (s: ReturnType<typeof setup>, method: string) =>
  s.state.calls.filter((c) => c.method === method);

async function openFirstCell(user: ReturnType<typeof userEvent.setup>) {
  const cell = await screen.findByRole('gridcell', {
    name: /Persona 0001, lunes 21\/12\/2026: turno/,
  });
  await user.dblClick(cell);
  return await screen.findByRole('dialog', { name: 'Editar turno' });
}

describe('rejilla del editor', () => {
  it('900 empleados: aria-rowcount real y filas renderizadas acotadas (virtualización)', async () => {
    setup(900);
    const grid = await screen.findByRole('grid', { name: /Rejilla de turnos/ });
    expect(grid).toHaveAttribute('aria-rowcount', '901');
    expect(grid).toHaveAttribute('aria-colcount', '8');
    const rows = screen.getAllByRole('row').length;
    expect(rows).toBeGreaterThan(5);
    expect(rows).toBeLessThan(60);
  });

  it('nombres accesibles: celda con persona, fecha, turno y actividades; checkbox de fila', async () => {
    setup(5, {
      findings: [
        {
          code: 'paid_minutes_mismatch',
          severity: 'warning',
          message: 'Minutos distintos',
          shift_id: 'sh-emp-0001-2026-12-21',
        },
        {
          code: 'shift_overlap',
          severity: 'error',
          message: 'Solape',
          shift_id: 'sh-emp-0002-2026-12-21',
        },
      ],
    });
    const cell = await screen.findByRole('gridcell', { name: /Persona 0001, lunes 21\/12\/2026/ });
    expect(cell).toHaveAccessibleName(
      /turno 08:30-17:30, presencial, actividades: Llamadas \(demo\) 08:30-12:30/,
    );
    await waitFor(() => expect(cell).toHaveAccessibleName(/Hallazgos: 1 aviso/));
    expect(
      screen.getByRole('gridcell', { name: /Persona 0002, lunes.*Hallazgos: 1 error/ }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole('checkbox', { name: 'Seleccionar todos los días de Persona 0001' }),
    ).toBeInTheDocument();
    // Sábado: sin turno
    expect(
      screen.getByRole('gridcell', { name: /Persona 0001, sábado.*sin turno/ }),
    ).toBeInTheDocument();
  });

  it('navegación por teclado: flechas, Home/End, Enter abre el editor, Delete pide confirmación', async () => {
    const user = userEvent.setup();
    setup(5);
    const first = await screen.findByRole('gridcell', { name: /Persona 0001, lunes/ });
    first.focus();
    await user.keyboard('{ArrowRight}');
    const second = screen.getByRole('gridcell', { name: /Persona 0001, martes/ });
    await waitFor(() => expect(second).toHaveFocus());
    expect(document.querySelectorAll('[role="gridcell"][tabindex="0"]')).toHaveLength(1);
    await user.keyboard('{ArrowDown}');
    await waitFor(() =>
      expect(screen.getByRole('gridcell', { name: /Persona 0002, martes/ })).toHaveFocus(),
    );
    await user.keyboard('{End}');
    await waitFor(() =>
      expect(screen.getByRole('gridcell', { name: /Persona 0002, domingo/ })).toHaveFocus(),
    );
    await user.keyboard('{Home}');
    await waitFor(() =>
      expect(screen.getByRole('rowheader', { name: /Persona 0002/ })).toHaveFocus(),
    );
    await user.keyboard('{ArrowRight}{Enter}');
    expect(await screen.findByRole('dialog', { name: 'Editar turno' })).toBeInTheDocument();
    await user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await user.keyboard('{Delete}');
    expect(await screen.findByRole('dialog', { name: 'Eliminar turno' })).toBeInTheDocument();
  });

  it('modo solo lectura sin schedule.write o con versión publicada', async () => {
    setup(3, { permissions: ['schedule.read'] });
    expect(await screen.findByText(/Modo solo lectura/)).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Edición en bloque' })).toBeNull();
    expect(screen.getByRole('link', { name: /Exportar CSV/ })).toHaveAttribute(
      'href',
      '/api/v1/schedules/ver-1/export.csv',
    );
  });

  it('filtros: búsqueda, solo con hallazgos y solo sin turnos', async () => {
    const user = userEvent.setup();
    setup(30, {
      findings: [
        { code: 'x', severity: 'warning', message: 'm', shift_id: 'sh-emp-0003-2026-12-21' },
      ],
    });
    await screen.findByRole('grid', { name: /Rejilla/ });
    await user.click(screen.getByLabelText('Solo con hallazgos'));
    await waitFor(() =>
      expect(screen.getByRole('grid', { name: /Rejilla/ })).toHaveAttribute('aria-rowcount', '2'),
    );
    await user.click(screen.getByLabelText('Solo con hallazgos'));
    await user.type(screen.getByLabelText('Buscar persona'), 'Persona 0010');
    await waitFor(() =>
      expect(screen.getByRole('grid', { name: /Rejilla/ })).toHaveAttribute('aria-rowcount', '2'),
    );
  });
});

describe('editor lateral', () => {
  it('validación local: fin anterior al inicio se muestra y no se envía', async () => {
    const user = userEvent.setup();
    const s = setup(3);
    const dlg = await openFirstCell(user);
    fireEvent.change(within(dlg).getByLabelText('Fin'), { target: { value: '08:00' } });
    await user.click(within(dlg).getByRole('button', { name: 'Guardar turno' }));
    expect(await within(dlg).findByRole('alert')).toHaveTextContent(/fin debe ser posterior/);
    expect(calls(s, 'PUT')).toHaveLength(0);
  });

  it('guarda con revision y cierra; aplicar plantilla rellena horas y actividades', async () => {
    const user = userEvent.setup();
    const s = setup(3);
    const dlg = await openFirstCell(user);
    await user.selectOptions(within(dlg).getByLabelText('Plantilla'), 'tpl-6h');
    await user.click(within(dlg).getByRole('button', { name: 'Aplicar plantilla' }));
    expect(within(dlg).getByLabelText('Fin')).toHaveValue('14:30');
    expect(within(dlg).getByLabelText('Modalidad')).toHaveValue('remote');
    expect(within(dlg).getByLabelText('Actividad 2')).toHaveValue('act-break');
    await user.click(within(dlg).getByRole('button', { name: 'Guardar turno' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const put = calls(s, 'PUT')[0]!;
    expect(put.body).toMatchObject({ revision: 1, end_time: '14:30', template_id: 'tpl-6h' });
    expect(
      await screen.findByRole('gridcell', { name: /Persona 0001, lunes.*08:30-14:30, remoto/ }),
    ).toBeInTheDocument();
  });

  it('409 revision_conflict: mensaje claro y recarga del turno', async () => {
    const user = userEvent.setup();
    const s = setup(3, { failNext: { status: 409, code: 'revision_conflict' } });
    const dlg = await openFirstCell(user);
    await user.click(within(dlg).getByRole('button', { name: 'Guardar turno' }));
    expect(await within(dlg).findByText(/Otra persona modificó este turno/)).toBeInTheDocument();
    const before = calls(s, 'GET').filter((c) => c.path === '/schedules/ver-1').length;
    await user.click(within(dlg).getByRole('button', { name: 'Recargar turno' }));
    await waitFor(() =>
      expect(calls(s, 'GET').filter((c) => c.path === '/schedules/ver-1').length).toBeGreaterThan(
        before,
      ),
    );
    await waitFor(() => expect(screen.queryByText(/Otra persona modificó este turno/)).toBeNull());
  });

  it('400 validation_failed: muestra los hallazgos de details.findings', async () => {
    const user = userEvent.setup();
    setup(3, {
      failNext: {
        status: 400,
        code: 'validation_failed',
        message: 'Validación',
        findings: [
          {
            code: 'outside_opening_hours',
            severity: 'error',
            message: 'Fuera del horario de apertura',
          },
          { code: 'no_work_profile', severity: 'warning', message: 'Sin perfil de jornada' },
        ],
      },
    });
    const dlg = await openFirstCell(user);
    await user.click(within(dlg).getByRole('button', { name: 'Guardar turno' }));
    expect(await within(dlg).findByText(/rechazó el turno por las reglas/)).toBeInTheDocument();
    expect(within(dlg).getByText(/Fuera del horario de apertura/)).toBeInTheDocument();
    expect(within(dlg).getByText(/Sin perfil de jornada/)).toBeInTheDocument();
  });

  it('400 validation_error: muestra los mensajes por campo', async () => {
    const user = userEvent.setup();
    setup(3, {
      failNext: {
        status: 400,
        code: 'validation_error',
        message: 'Datos',
        fields: [{ code: 'invalid', field: 'note', message: 'Nota demasiado larga' }],
      },
    });
    const dlg = await openFirstCell(user);
    await user.click(within(dlg).getByRole('button', { name: 'Guardar turno' }));
    expect(await within(dlg).findByText(/Datos del turno no válidos/)).toBeInTheDocument();
    expect(within(dlg).getByText(/Nota demasiado larga/)).toBeInTheDocument();
  });

  it('muestra hallazgos del servidor del turno con icono y texto', async () => {
    const user = userEvent.setup();
    setup(3, {
      findings: [
        {
          code: 'meal_minutes_mismatch',
          severity: 'warning',
          message: 'Almuerzo distinto',
          shift_id: 'sh-emp-0001-2026-12-21',
        },
      ],
    });
    await screen.findByRole('gridcell', { name: /Persona 0001, lunes.*Hallazgos/ });
    const dlg = await openFirstCell(user);
    expect(within(dlg).getByRole('region', { name: 'Hallazgos del turno' })).toHaveTextContent(
      'Aviso: Almuerzo distinto',
    );
  });

  it('validateLocal rechaza 24:00', () => {
    expect(validateLocal('09:00', '24:00', '', []).join(' ')).toMatch(/24:00/);
  });

  it('validateLocal detecta actividades fuera del turno y solapadas', () => {
    const errs = validateLocal('09:00', '12:00', '', [
      { activity_id: 'a', start_time: '08:00', end_time: '10:00' },
      { activity_id: 'a', start_time: '09:30', end_time: '11:00' },
    ]);
    expect(errs).toEqual(
      expect.arrayContaining([
        'Una actividad queda fuera del turno.',
        'Hay actividades solapadas.',
      ]),
    );
    expect(validateLocal('09:00', '12:00', 'x'.repeat(201), [])).toContain(
      'La nota supera 200 caracteres.',
    );
  });
});

describe('edición en bloque', () => {
  it('selección por fila, confirmación con recuentos y resumen del resultado', async () => {
    const user = userEvent.setup();
    const s = setup(5);
    await user.click(
      await screen.findByRole('checkbox', { name: 'Seleccionar todos los días de Persona 0001' }),
    );
    await user.click(
      screen.getByRole('checkbox', { name: 'Seleccionar todos los días de Persona 0002' }),
    );
    const bar = await screen.findByRole('region', { name: 'Edición en bloque' });
    expect(bar).toHaveTextContent('14 celdas seleccionadas');
    await user.selectOptions(within(bar).getByLabelText('Plantilla a aplicar'), 'tpl-6h');
    await user.click(within(bar).getByLabelText('Reemplazar'));
    await user.click(within(bar).getByRole('button', { name: /Aplicar plantilla/ }));
    const confirm = await screen.findByRole('dialog', { name: 'Confirmar edición en bloque' });
    expect(confirm).toHaveTextContent('2 personas × 7 fechas');
    expect(confirm).toHaveTextContent('14 turnos');
    expect(confirm).toHaveTextContent('reemplazarán');
    await user.click(within(confirm).getByRole('button', { name: 'Aplicar a 14 turnos' }));
    const res = await screen.findByRole('dialog', { name: 'Resultado de la edición en bloque' });
    expect(res).toHaveTextContent(/Reemplazados: \d+/);
    expect(calls(s, 'POST').find((c) => c.path.endsWith('/bulk'))!.body).toMatchObject({
      template_id: 'tpl-6h',
      on_existing: 'replace',
      employee_ids: ['emp-0001', 'emp-0002'],
    });
  });

  it('omitir: el resumen lista los omitidos con su motivo', async () => {
    const user = userEvent.setup();
    setup(3);
    await user.click(
      await screen.findByRole('checkbox', { name: 'Seleccionar todos los días de Persona 0001' }),
    );
    const bar = await screen.findByRole('region', { name: 'Edición en bloque' });
    await user.selectOptions(within(bar).getByLabelText('Plantilla a aplicar'), 'tpl-8h');
    await user.click(within(bar).getByRole('button', { name: /Aplicar plantilla/ }));
    const confirm = await screen.findByRole('dialog', { name: 'Confirmar edición en bloque' });
    await user.click(within(confirm).getByRole('button', { name: /Aplicar a 7 turnos/ }));
    const res = await screen.findByRole('dialog', { name: 'Resultado de la edición en bloque' });
    expect(res).toHaveTextContent('Creados: 2');
    expect(res).toHaveTextContent('ya tenía turno');
  });
});

describe('contrato real: work_date e in_unit', () => {
  it('un hallazgo sin shift_id se coloca en la celda con work_date', async () => {
    setup(3, {
      findings: [
        {
          code: 'shift_overlap',
          severity: 'error',
          message: 'Solape',
          employee_id: 'emp-0002',
          work_date: '2026-12-23',
        },
      ],
    });
    expect(
      await screen.findByRole('gridcell', {
        name: /Persona 0002, miércoles 23\/12\/2026.*Hallazgos: 1 error/,
      }),
    ).toBeInTheDocument();
  });
});

describe('regresiones QA', () => {
  it('QA-S2-01: filtrar mientras hay celda activa lejana y hacer clic no rompe la rejilla', async () => {
    const user = userEvent.setup();
    setup(40);
    const far = await screen.findByRole('gridcell', { name: /Persona 0020, lunes/ });
    await user.click(far);
    await user.type(screen.getByLabelText('Buscar persona'), 'Persona 0002');
    await waitFor(() =>
      expect(screen.getByRole('grid', { name: /Rejilla/ })).toHaveAttribute('aria-rowcount', '2'),
    );
    await user.click(await screen.findByRole('gridcell', { name: /Persona 0002, martes/ }));
    expect(screen.getByRole('grid', { name: /Rejilla/ })).toBeInTheDocument();
  });

  it('A11Y-1: el nombre accesible de la celda contiene el texto visible', async () => {
    setup(3);
    const cell = await screen.findByRole('gridcell', { name: /Persona 0001, lunes/ });
    const visible = cell.textContent?.trim() ?? '';
    expect(visible).toBe('08:30-17:30');
    expect(cell.getAttribute('aria-label')).toContain(visible);
  });

  it('PERF-2: con 6000 hallazgos el panel solo pinta los visibles', async () => {
    const findings = Array.from({ length: 6000 }, (_, i) => ({
      code: 'meal_minutes_mismatch',
      severity: (i % 2 ? 'error' : 'warning') as 'error' | 'warning',
      message: `Hallazgo ${i}`,
      employee_id: 'emp-0001',
      work_date: '2026-12-21',
    }));
    setup(5, { findings });
    const panel = await screen.findByRole('complementary', { name: 'Hallazgos de la versión' });
    await waitFor(() => expect(within(panel).getByText('Hallazgos')).toBeInTheDocument());
    await waitFor(() => expect(within(panel).getAllByRole('button').length).toBeGreaterThan(0));
    expect(within(panel).getAllByRole('button').length).toBeLessThan(60);
    expect(panel).toHaveTextContent('(6000)');
  });
});

describe('vista de día y hallazgos', () => {
  it('muestra cobertura como números por bloque', async () => {
    const user = userEvent.setup();
    setup(5);
    await user.click(await screen.findByRole('button', { name: 'Día' }));
    expect(
      await screen.findByRole('grid', { name: /Vista de día lunes 21\/12\/2026/ }),
    ).toBeInTheDocument();
    const cov = await screen.findByRole('gridcell', {
      name: /08:30–09:00: \d+ personas cubren el bloque, \d+ parciales/,
    });
    expect(cov).toHaveTextContent(/^\d+/);
  });

  it('el panel de hallazgos agrupa por gravedad y navega a la celda', async () => {
    const user = userEvent.setup();
    setup(5, {
      findings: [
        {
          code: 'a',
          severity: 'warning',
          message: 'Aviso uno',
          shift_id: 'sh-emp-0003-2026-12-22',
        },
        { code: 'b', severity: 'error', message: 'Error uno', shift_id: 'sh-emp-0002-2026-12-21' },
      ],
    });
    const panel = await screen.findByRole('complementary', { name: 'Hallazgos de la versión' });
    await waitFor(() =>
      expect(within(panel).getByRole('region', { name: 'Errores' })).toBeInTheDocument(),
    );
    expect(within(panel).getByRole('region', { name: 'Avisos' })).toBeInTheDocument();
    await user.click(within(panel).getByRole('button', { name: /Aviso uno/ }));
    await waitFor(() =>
      expect(
        screen.getByRole('gridcell', { name: /Persona 0003, martes 22\/12\/2026/ }),
      ).toHaveFocus(),
    );
  });
});
