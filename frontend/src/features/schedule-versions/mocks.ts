/** Datos SINTÉTICOS para pruebas y desarrollo sin backend. */
import type { ScheduleVersionSummary } from './types';

const base = {
  base_version_id: null,
  created_at: '2026-12-14T09:00:00Z',
  created_by_name: 'Persona Demo',
};

export const mockVersions: ScheduleVersionSummary[] = [
  {
    ...base,
    id: 'v1',
    unit: { id: 'u1', name: 'Atención (demo)' },
    period_start: '2026-12-21',
    period_end_exclusive: '2026-12-28',
    kind: 'plan',
    status: 'draft',
    label: 'Semana 52',
    revision: 4,
    shift_count: 120,
  },
  {
    ...base,
    id: 'v2',
    unit: { id: 'u1', name: 'Atención (demo)' },
    period_start: '2026-12-14',
    period_end_exclusive: '2026-12-21',
    kind: 'plan',
    status: 'published',
    label: 'Semana 51',
    revision: 2,
    shift_count: 118,
  },
  {
    ...base,
    id: 'v3',
    unit: { id: 'u2', name: 'Soporte (demo)' },
    period_start: '2026-12-21',
    period_end_exclusive: '2026-12-28',
    kind: 'scenario',
    status: 'discarded',
    label: 'Hipótesis',
    revision: 3,
    shift_count: 40,
  },
];
