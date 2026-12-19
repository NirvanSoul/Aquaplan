/** Datos SINTÉTICOS para pruebas y desarrollo sin backend. No son política real de AquaService. */
import type { Activity, Calendar, ShiftTemplate, WorkProfile } from './types';

export const mockActivities: Activity[] = [
  {
    id: 'a1',
    code: 'CALLS',
    name: 'Llamadas (demo)',
    kind: 'work',
    is_paid: true,
    counts_toward_capacity: true,
    color_token: 'sky-text',
    active: true,
    revision: 1,
  },
  {
    id: 'a2',
    code: 'BREAK',
    name: 'Descanso (demo, pendiente de confirmar)',
    kind: 'break',
    is_paid: true,
    counts_toward_capacity: false,
    color_token: 'warning-text',
    active: true,
    revision: 3,
  },
  {
    id: 'a3',
    code: 'MEAL',
    name: 'Almuerzo (demo)',
    kind: 'meal',
    is_paid: false,
    counts_toward_capacity: false,
    color_token: 'muted',
    active: true,
    revision: 1,
  },
  {
    id: 'a4',
    code: 'OLD',
    name: 'Antigua (demo)',
    kind: 'other',
    is_paid: true,
    counts_toward_capacity: false,
    color_token: 'primary',
    active: false,
    revision: 2,
  },
];

export const mockProfiles: WorkProfile[] = [
  {
    id: 'p1',
    code: 'J8',
    name: 'Jornada 8 h (demo)',
    paid_minutes: 480,
    meal_minutes: 60,
    break_minutes: 0,
    active: true,
    revision: 1,
  },
  {
    id: 'p2',
    code: 'J6',
    name: 'Jornada 6 h (demo)',
    paid_minutes: 360,
    meal_minutes: 0,
    break_minutes: 15,
    active: true,
    revision: 1,
  },
];

export const mockTemplates: ShiftTemplate[] = [
  {
    id: 't1',
    code: 'T8',
    name: 'Turno 8 h (demo, ventana pendiente de confirmar)',
    start_time: '08:30',
    end_time: '17:30',
    work_profile_id: 'p1',
    modality: 'onsite',
    active: true,
    revision: 1,

    activities: [
      { id: 'ta1', activity_id: 'a1', start_time: '08:30', end_time: '12:30' },
      { id: 'ta2', activity_id: 'a3', start_time: '12:30', end_time: '13:30' },
      { id: 'ta3', activity_id: 'a1', start_time: '13:30', end_time: '17:30' },
    ],
  },
  {
    id: 't2',
    code: 'T6',
    name: 'Turno 6 h (demo)',
    start_time: '08:30',
    end_time: '14:30',
    work_profile_id: 'p2',
    modality: null,
    active: true,
    revision: 1,

    activities: [],
  },
];

export const mockCalendars: Calendar[] = [
  {
    id: 'c1',
    code: 'GEN',
    name: 'Calendario general (demo)',
    timezone: 'Europe/Madrid',
    revision: 2,

    hours: [1, 2, 3, 4, 5].map((weekday) => ({
      weekday,
      opens_at: '08:30',
      closes_at: '18:30',
      valid_from: '2026-01-01',
      valid_to: null,
    })),
    exceptions: [
      {
        on_date: '2026-12-25',
        is_closed: true,
        opens_at: null,
        closes_at: null,
        note: 'Cerrado (demo)',
      },
    ],
  },
];
