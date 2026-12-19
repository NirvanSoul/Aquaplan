/** Tipos escritos DESDE EL CONTRATO de SPRINT_02_PLAN.md (snake_case). Sustituir por los generados cuando exista el OpenAPI. */

export const ACTIVITY_KINDS = ['work', 'break', 'meal', 'training', 'meeting', 'other'] as const;
export type ActivityKind = (typeof ACTIVITY_KINDS)[number];
export type Modality = 'onsite' | 'remote';

export interface Activity {
  id: string;
  code: string;
  name: string;
  kind: ActivityKind;
  is_paid: boolean;
  counts_toward_capacity: boolean;
  color_token: string;
  active: boolean;
  revision: number;
  created_at: string;
}
export interface ActivityBody {
  code: string;
  name: string;
  kind: ActivityKind;
  is_paid: boolean;
  counts_toward_capacity: boolean;
  color_token: string;
  active: boolean;
  reason?: string;
}
export type ActivityPatch = Partial<Omit<ActivityBody, 'code'>> & { revision: number };

export interface WorkProfile {
  id: string;
  code: string;
  name: string;
  paid_minutes: number;
  meal_minutes: number;
  break_minutes: number;
  active: boolean;
  revision: number;
  created_at: string;
}
export interface WorkProfileBody {
  code: string;
  name: string;
  paid_minutes: number;
  meal_minutes: number;
  break_minutes: number;
  active: boolean;
  reason?: string;
}
export type WorkProfilePatch = Partial<Omit<WorkProfileBody, 'code'>> & { revision: number };

export interface TemplateActivity {
  activity_id: string;
  start_time: string; // "HH:MM"
  end_time: string;
}
export interface ShiftTemplate {
  id: string;
  code: string;
  name: string;
  start_time: string;
  end_time: string;
  work_profile_id: string | null;
  modality: Modality | null;
  active: boolean;
  revision: number;
  created_at: string;
  activities: TemplateActivity[];
}
export interface ShiftTemplateBody {
  code: string;
  name: string;
  start_time: string;
  end_time: string;
  work_profile_id: string | null;
  modality: Modality | null;
  active: boolean;
  activities: TemplateActivity[];
  reason?: string;
}
export type ShiftTemplatePatch = Partial<Omit<ShiftTemplateBody, 'code'>> & { revision: number };

export interface CalendarHour {
  weekday: number; // ISO 1=lunes … 7=domingo
  opens_at: string;
  closes_at: string;
}
export interface CalendarException {
  on_date: string; // YYYY-MM-DD
  is_closed: boolean;
  opens_at: string | null;
  closes_at: string | null;
  note: string | null;
}
export interface Calendar {
  id: string;
  code: string;
  name: string;
  timezone: string;
  revision: number;
  created_at: string;
  hours: CalendarHour[];
  exceptions: CalendarException[];
}
export interface CalendarBody {
  code: string;
  name: string;
  timezone: string;
  hours: CalendarHour[];
  effective_from: string;
  exceptions: CalendarException[];
  reason?: string;
}
/** `hours` + `effective_from` solo se envían si las horas cambian. */
export type CalendarPatch = Partial<Omit<CalendarBody, 'code'>> & { revision: number };
