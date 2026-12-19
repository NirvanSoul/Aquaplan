/**
 * Tipos derivados del contrato generado (`shared/api/schema.d.ts`). Los campos que el esquema
 * declara como `string` pero son enumeraciones cerradas se acotan aquí (vistas locales).
 * Horas locales "HH:MM", fechas "YYYY-MM-DD".
 */
import type { components } from '../../shared/api/schema';

type S = components['schemas'];
export type ScheduleStatus = 'draft' | 'in_review' | 'published' | 'superseded' | 'discarded';
export type Modality = 'onsite' | 'remote';
export type ActivityKind = 'work' | 'break' | 'meal' | 'training' | 'meeting' | 'other';
export type Severity = 'error' | 'warning';
export type OnExisting = 'skip' | 'replace';

export type ScheduleVersion = Omit<S['VersionOut'], 'status' | 'kind'> & {
  status: ScheduleStatus;
  kind: 'plan' | 'scenario';
};
export type ScheduleEmployee = S['EmployeeOut'];
export type ActivityAssignment = S['ActivityOut'];
export type Shift = Omit<S['ShiftOut'], 'modality'> & { modality: Modality };
export interface ScheduleDetail {
  version: ScheduleVersion;
  employees: ScheduleEmployee[];
  shifts: Shift[];
}
export type Finding = Omit<S['FindingDto'], 'severity'> & { severity: Severity };
export interface FindingsResponse {
  findings: Finding[];
}
export type CoverageBlock = S['BlockOut'];
export type Coverage = S['CoverageOut'];
export type Activity = Omit<S['Activity'], 'kind'> & { kind: ActivityKind };
export type TemplateActivity = S['TemplateActivity'];
export type ShiftTemplate = Omit<S['ShiftTemplate'], 'modality'> & { modality?: Modality | null };
export type ShiftActivityInput = S['TemplateActivityInput'];
export type ShiftBody = Omit<S['ShiftBody'], 'modality' | 'activities'> & {
  modality: Modality;
  activities: ShiftActivityInput[];
};
export type ShiftUpdateBody = ShiftBody & { revision: number };
export interface ShiftResult {
  shift: Shift;
  findings: Finding[];
}
export type BulkBody = Omit<S['BulkBody'], 'on_existing'> & { on_existing: OnExisting };
export type BulkResult = S['BulkResult'];
