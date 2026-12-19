/** Tipos derivados del contrato generado (`shared/api/schema.d.ts`). */
import type { components } from '../../shared/api/schema';

type S = components['schemas'];

/** `kind` y `status` son string en el esquema; estos son los códigos estables. */
export type VersionKind = 'plan' | 'scenario';
export type VersionStatus = 'draft' | 'in_review' | 'published' | 'superseded' | 'discarded';

export type ScheduleVersionSummary = S['VersionOut'];
export type CreateScheduleBody = S['CreateVersion'];
export type CreateScheduleResponse = S['CreateResult'];
export type SkippedItem = S['Skipped'];
export type DiscardBody = S['DiscardBody'];

export interface ScheduleFilters {
  unit_id?: string;
  from?: string;
  to?: string;
  status?: VersionStatus | '';
  kind?: VersionKind | '';
}
