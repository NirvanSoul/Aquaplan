/** Tipos derivados del contrato generado (`shared/api/schema.d.ts`). */
import type { components } from '../../shared/api/schema';

type S = components['schemas'];

export const ACTIVITY_KINDS = ['work', 'break', 'meal', 'training', 'meeting', 'other'] as const;
/** Códigos estables de `kind`; el esquema los declara como string. */
export type ActivityKind = (typeof ACTIVITY_KINDS)[number];
export type Modality = 'onsite' | 'remote';

export type Activity = S['Activity'];
export type ActivityCreate = S['CreateActivity'];
export type ActivityPatch = S['PatchActivity'];
export type WorkProfile = S['WorkProfile'];
export type WorkProfileCreate = S['CreateWorkProfile'];
export type WorkProfilePatch = S['PatchWorkProfile'];
export type ShiftTemplate = S['ShiftTemplate'];
export type ShiftTemplateCreate = S['CreateTemplate'];
export type ShiftTemplatePatch = S['PatchTemplate'];
export type TemplateActivityInput = S['TemplateActivityInput'];
export type Calendar = S['Calendar'];
export type CalendarCreate = S['CreateCalendar'];
export type CalendarPatch = S['PatchCalendar'];
export type CalendarHourRow = S['CalendarHoursOut'];
export type CalendarHourInput = S['HoursInput'];
export type CalendarException = S['CalendarExceptionOut'];
export type ExceptionInput = S['ExceptionInput'];
