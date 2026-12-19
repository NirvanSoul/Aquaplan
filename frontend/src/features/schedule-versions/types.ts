/** Tipos escritos DESDE EL CONTRATO de SPRINT_02_PLAN.md (snake_case). */
export type VersionKind = 'plan' | 'scenario';
export type VersionStatus = 'draft' | 'in_review' | 'published' | 'superseded' | 'discarded';

export interface ScheduleVersionSummary {
  id: string;
  unit: { id: string; name: string };
  period_start: string; // YYYY-MM-DD
  period_end_exclusive: string;
  kind: VersionKind;
  status: VersionStatus;
  label: string;
  base_version_id: string | null;
  revision: number;
  shift_count: number;
  created_at: string;
  created_by_name: string;
}

export interface ScheduleFilters {
  unit_id?: string;
  from?: string;
  to?: string;
  status?: VersionStatus | '';
  kind?: VersionKind | '';
}

export interface CreateScheduleBody {
  unit_id: string;
  period_start: string;
  days: number;
  kind: VersionKind;
  label: string;
  copy_from_version_id?: string;
  reason?: string;
}
export interface SkippedItem {
  employee_id: string;
  work_date?: string;
  code: string;
  employee_name?: string;
}
/** DUDA DE CONTRATO: el plan dice "201" y `skipped[]` sin fijar el envoltorio; se asume este. */
export interface CreateScheduleResponse {
  version: ScheduleVersionSummary;
  skipped: SkippedItem[];
}
export interface DiscardBody {
  revision: number;
  reason?: string;
}
