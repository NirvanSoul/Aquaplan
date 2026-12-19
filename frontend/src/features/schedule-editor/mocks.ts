import { addDays, daysBetween, fmtMin, toMin } from './time';
import type {
  Activity,
  BulkBody,
  Coverage,
  CoverageBlock,
  Finding,
  ScheduleDetail,
  Shift,
  ShiftBody,
  ShiftTemplate,
} from './types';

/** Datos SINTÉTICOS para desarrollo y tests (nada real). */
export const MOCK_ACTIVITIES: Activity[] = [
  ['act-calls', 'LLA', 'Llamadas (demo)', 'work', true, true, 'sky'],
  ['act-other', 'OTR', 'Otros canales (demo)', 'work', true, false, 'aqua'],
  ['act-break', 'DES', 'Descanso (demo)', 'break', true, false, 'warning'],
  ['act-meal', 'ALM', 'Almuerzo (demo)', 'meal', false, false, 'muted'],
  ['act-train', 'FOR', 'Formación (demo)', 'training', true, false, 'primary'],
].map(([id, code, name, kind, is_paid, cap, color]) => ({
  id: id as string,
  code: code as string,
  name: name as string,
  kind: kind as Activity['kind'],
  is_paid: is_paid as boolean,
  counts_toward_capacity: cap as boolean,
  color_token: color as string,
  active: true,
  revision: 1,
}));

export const MOCK_TEMPLATES: ShiftTemplate[] = [
  {
    id: 'tpl-8h',
    code: 'T8',
    name: 'Jornada 8 h (demo)',
    start_time: '08:30',
    end_time: '17:30',
    work_profile_id: null,
    modality: 'onsite',
    active: true,
    revision: 1,
    activities: [
      { id: 'ta-1', activity_id: 'act-calls', start_time: '08:30', end_time: '12:30' },
      { id: 'ta-2', activity_id: 'act-meal', start_time: '12:30', end_time: '13:30' },
      { id: 'ta-3', activity_id: 'act-calls', start_time: '13:30', end_time: '17:30' },
    ],
  },
  {
    id: 'tpl-6h',
    code: 'T6',
    name: 'Jornada 6 h (demo)',
    start_time: '08:30',
    end_time: '14:30',
    work_profile_id: null,
    modality: 'remote',
    active: true,
    revision: 1,
    activities: [
      { id: 'ta-4', activity_id: 'act-calls', start_time: '08:30', end_time: '11:00' },
      { id: 'ta-5', activity_id: 'act-break', start_time: '11:00', end_time: '11:15' },
      { id: 'ta-6', activity_id: 'act-calls', start_time: '11:15', end_time: '14:30' },
    ],
  },
];

export function makeMockSchedule(
  n: number,
  opts: { days?: number; start?: string; status?: ScheduleDetail['version']['status'] } = {},
): ScheduleDetail {
  const days = opts.days ?? 7;
  const start = opts.start ?? '2026-12-21';
  const employees = Array.from({ length: n }, (_, i) => ({
    id: `emp-${String(i + 1).padStart(4, '0')}`,
    display_name: `Persona ${String(i + 1).padStart(4, '0')}`,
    team: { id: `team-${Math.floor(i / 25) + 1}`, name: `Equipo ${Math.floor(i / 25) + 1}` },
    is_supervisor: i % 25 === 0,
    in_unit: true,
    work_profile: null,
  }));
  const shifts: Shift[] = [];
  const dates = daysBetween(start, addDays(start, days));
  employees.forEach((e, i) => {
    dates.forEach((d, j) => {
      if ((i + j) % 7 === 5 || (i + j) % 7 === 6) return; // descansos sintéticos
      const tpl = MOCK_TEMPLATES[(i + j) % 2] as ShiftTemplate;
      shifts.push({
        id: `sh-${e.id}-${d}`,
        employee_id: e.id,
        work_date: d,
        start_time: tpl.start_time,
        end_time: tpl.end_time,
        modality: tpl.modality ?? 'onsite',
        note: null,
        template_id: tpl.id,
        revision: 1,
        activities: tpl.activities.map((a, k) => ({ ...a, id: `a-${e.id}-${d}-${k}` })),
      });
    });
  });
  return {
    version: {
      id: 'ver-1',
      unit: { id: 'unit-1', name: 'Unidad Sintética 1' },
      period_start: start,
      period_end_exclusive: addDays(start, days),
      kind: 'plan',
      status: opts.status ?? 'draft',
      label: 'Borrador sintético',
      base_version_id: null,
      revision: 1,
      shift_count: shifts.length,
      created_at: '2026-12-18T09:00:00Z',
      created_by_name: 'Persona Demo',
    },
    employees,
    shifts,
  };
}

export function mockCoverage(detail: ScheduleDetail, date: string): Coverage {
  const blocks: CoverageBlock[] = [];
  for (let m = 8 * 60 + 30; m < 18 * 60 + 30; m += 30) {
    let cap = 0;
    let partial = 0;
    for (const s of detail.shifts) {
      if (s.work_date !== date) continue;
      for (const a of s.activities) {
        const act = MOCK_ACTIVITIES.find((x) => x.id === a.activity_id);
        if (!act?.counts_toward_capacity) continue;
        const as = toMin(a.start_time);
        const ae = toMin(a.end_time);
        if (as <= m && ae >= m + 30) cap++;
        else if (as < m + 30 && ae > m) partial++;
      }
    }
    blocks.push({
      start: fmtMin(m),
      end: fmtMin(m + 30),
      capacity_count: cap,
      partial_count: partial,
    });
  }
  return {
    date,
    opening: { start: '08:30', end: '18:30' },
    block_minutes: 30,
    blocks,
  };
}

const withIds = (
  acts: { activity_id: string; start_time: string; end_time: string }[],
  p: string,
) => acts.map((a, i) => ({ ...a, id: `${p}-${i}` }));

export interface MockServerOptions {
  /** Fuerza respuestas de error para la siguiente mutación PUT/POST/DELETE. */
  failNext?: {
    status: number;
    code: string;
    message?: string;
    fields?: unknown[];
    findings?: Finding[];
  };
  findings?: Finding[];
  permissions?: string[];
}

/** Implementa en memoria los endpoints del contrato; útil con `vi.stubGlobal('fetch', ...)`. */
export function createMockServer(detail: ScheduleDetail, options: MockServerOptions = {}) {
  const state = { detail, options, calls: [] as { method: string; path: string; body: unknown }[] };
  const json = (body: unknown, status = 200) => Response.json(body, { status });
  const err = (status: number, code: string, message = 'x', extra: object = {}) =>
    json({ error: { code, message, correlation_id: 'c-mock', ...extra } }, status);

  const handler = async (url: string, init?: RequestInit): Promise<Response> => {
    const method = (init?.method ?? 'GET').toUpperCase();
    const [rawPath = '', qs = ''] = url.replace('/api/v1', '').split('?');
    const path = rawPath;
    const query = new URLSearchParams(qs);
    const body = init?.body ? JSON.parse(init.body as string) : undefined;
    state.calls.push({ method, path, body });
    const id = state.detail.version.id;
    if (path === '/me')
      return json({
        user: { id: 'u1', display_name: 'Persona Demo', employee_id: null },
        grants: [
          {
            role: 'planning',
            scope_unit_id: null,
            permissions: state.options.permissions ?? ['schedule.read', 'schedule.write'],
          },
        ],
        demo: true,
      });
    if (path === '/scheduling/activities') return json(MOCK_ACTIVITIES);
    if (path === '/scheduling/shift-templates') return json(MOCK_TEMPLATES);
    if (path === `/schedules/${id}` && method === 'GET') return json(state.detail);
    if (path === `/schedules/${id}/findings`)
      return json({ findings: state.options.findings ?? [] });
    if (path === `/schedules/${id}/coverage`)
      return json(mockCoverage(state.detail, query.get('date') ?? ''));
    if (method !== 'GET' && state.options.failNext) {
      const f = state.options.failNext;
      state.options.failNext = undefined;
      return err(f.status, f.code, f.message, { fields: f.fields, findings: f.findings });
    }
    if (path === `/schedules/${id}/shifts` && method === 'POST') {
      const b = body as ShiftBody;
      const shift: Shift = {
        id: `sh-new-${state.detail.shifts.length}`,
        employee_id: b.employee_id,
        work_date: b.work_date,
        start_time: b.start_time,
        end_time: b.end_time,
        modality: b.modality,
        note: b.note ?? null,
        template_id: b.template_id ?? null,
        revision: 1,
        activities: withIds(b.activities, `n${state.detail.shifts.length}`),
      };
      state.detail = { ...state.detail, shifts: [...state.detail.shifts, shift] };
      return json({ shift, findings: [] }, 201);
    }
    const m = /\/shifts\/([^/]+)$/.exec(path);
    if (m && method === 'PUT') {
      const b = body as ShiftBody & { revision: number };
      const cur = state.detail.shifts.find((s) => s.id === m[1]);
      if (!cur) return err(404, 'not_found');
      if (cur.revision !== b.revision) return err(409, 'revision_conflict');
      const shift = {
        ...cur,
        ...b,
        activities: withIds(b.activities, `u${cur.revision}`),
        revision: cur.revision + 1,
      } as Shift;
      state.detail = {
        ...state.detail,
        shifts: state.detail.shifts.map((s) => (s.id === cur.id ? shift : s)),
      };
      return json({ shift, findings: [] });
    }
    if (m && method === 'DELETE') {
      const cur = state.detail.shifts.find((s) => s.id === m[1]);
      if (!cur) return err(404, 'not_found');
      if (cur.revision !== Number(query.get('revision'))) return err(409, 'revision_conflict');
      state.detail = {
        ...state.detail,
        shifts: state.detail.shifts.filter((s) => s.id !== cur.id),
      };
      return new Response(null, { status: 204 });
    }
    if (path === `/schedules/${id}/shifts/bulk` && method === 'POST') {
      const b = body as BulkBody;
      const tpl = MOCK_TEMPLATES.find((t) => t.id === b.template_id) as ShiftTemplate;
      let created = 0;
      let replaced = 0;
      const skipped: { employee_id: string; work_date: string; code: string }[] = [];
      let shifts = state.detail.shifts;
      for (const e of b.employee_ids)
        for (const d of b.dates) {
          const ex = shifts.find((s) => s.employee_id === e && s.work_date === d);
          if (ex && b.on_existing === 'skip') {
            skipped.push({ employee_id: e, work_date: d, code: 'shift_exists' });
            continue;
          }
          shifts = shifts.filter((s) => s !== ex);
          if (ex) replaced++;
          else created++;
          shifts.push({
            id: `sh-b-${e}-${d}`,
            employee_id: e,
            work_date: d,
            start_time: tpl.start_time,
            end_time: tpl.end_time,
            modality: tpl.modality ?? 'onsite',
            note: null,
            template_id: tpl.id,
            revision: 1,
            activities: tpl.activities,
          });
        }
      state.detail = { ...state.detail, shifts };
      return json({ created, replaced, skipped });
    }
    return err(404, 'not_found');
  };
  return { state, handler };
}
