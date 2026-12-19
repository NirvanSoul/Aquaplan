/**
 * Tipos escritos A MANO desde el contrato de Sprint 2 (docs/sprints/SPRINT_02_PLAN.md, "API v1").
 * El integrador los sustituirá por los generados (`schema.d.ts`); se mantienen en snake_case
 * y con las formas exactas del contrato. Horas locales "HH:MM", fechas "YYYY-MM-DD".
 */
export type ScheduleStatus = 'draft' | 'in_review' | 'published' | 'superseded' | 'discarded';
export type Modality = 'onsite' | 'remote';
export type ActivityKind = 'work' | 'break' | 'meal' | 'training' | 'meeting' | 'other';
export type Severity = 'error' | 'warning';

export interface ScheduleVersion {
  id: string;
  unit: { id: string; name: string };
  period_start: string;
  period_end_exclusive: string;
  kind: 'plan' | 'scenario';
  status: ScheduleStatus;
  label: string;
  base_version_id: string | null;
  revision: number;
  shift_count: number;
  created_at: string;
  created_by_name: string;
}

export interface ScheduleEmployee {
  id: string;
  display_name: string;
  team: { id: string; name: string };
  is_supervisor: boolean;
  work_profile?: { id: string; code: string; name: string } | null;
}

export interface ActivityAssignment {
  id?: string;
  activity_id: string;
  start_time: string;
  end_time: string;
}

export interface Shift {
  id: string;
  employee_id: string;
  work_date: string;
  start_time: string;
  end_time: string;
  modality: Modality;
  note: string | null;
  template_id: string | null;
  revision: number;
  activities: ActivityAssignment[];
}

export interface ScheduleDetail {
  version: ScheduleVersion;
  employees: ScheduleEmployee[];
  shifts: Shift[];
}

export interface Finding {
  code: string;
  severity: Severity;
  message: string;
  shift_id?: string | null;
  employee_id?: string | null;
  field?: string | null;
}
export interface FindingsResponse {
  findings: Finding[];
}

export interface CoverageBlock {
  start: string;
  end: string;
  capacity_count: number;
  partial_count: number;
}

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
  activities: { activity_id: string; start_time: string; end_time: string }[];
}

export interface ShiftBody {
  employee_id: string;
  work_date: string;
  start_time: string;
  end_time: string;
  modality: Modality;
  note?: string | null;
  template_id?: string | null;
  activities: { activity_id: string; start_time: string; end_time: string }[];
  reason?: string;
}
export interface ShiftUpdateBody extends ShiftBody {
  revision: number;
}
export interface ShiftResult {
  shift: Shift;
  findings: Finding[];
}

export type OnExisting = 'skip' | 'replace';
export interface BulkBody {
  template_id: string;
  employee_ids: string[];
  dates: string[];
  on_existing: OnExisting;
  reason?: string;
}
export interface BulkResult {
  created: number;
  replaced: number;
  skipped: { employee_id: string; work_date: string; code: string }[];
}
