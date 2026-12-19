import { api } from '../../shared/api/client';
import type {
  Activity,
  ActivityCreate,
  ActivityPatch,
  Calendar,
  CalendarCreate,
  CalendarPatch,
  ShiftTemplate,
  ShiftTemplateCreate,
  ShiftTemplatePatch,
  WorkProfile,
  WorkProfileCreate,
  WorkProfilePatch,
} from './types';

const BASE = '/scheduling';

export const listActivities = (signal?: AbortSignal) =>
  api.get<Activity[]>(`${BASE}/activities`, undefined, signal);
export const createActivity = (b: ActivityCreate) => api.post<Activity>(`${BASE}/activities`, b);
export const updateActivity = (id: string, b: ActivityPatch) =>
  api.patch<Activity>(`${BASE}/activities/${id}`, b);

export const listWorkProfiles = (signal?: AbortSignal) =>
  api.get<WorkProfile[]>(`${BASE}/work-profiles`, undefined, signal);
export const createWorkProfile = (b: WorkProfileCreate) =>
  api.post<WorkProfile>(`${BASE}/work-profiles`, b);
export const updateWorkProfile = (id: string, b: WorkProfilePatch) =>
  api.patch<WorkProfile>(`${BASE}/work-profiles/${id}`, b);

export const listShiftTemplates = (signal?: AbortSignal) =>
  api.get<ShiftTemplate[]>(`${BASE}/shift-templates`, undefined, signal);
export const createShiftTemplate = (b: ShiftTemplateCreate) =>
  api.post<ShiftTemplate>(`${BASE}/shift-templates`, b);
export const updateShiftTemplate = (id: string, b: ShiftTemplatePatch) =>
  api.patch<ShiftTemplate>(`${BASE}/shift-templates/${id}`, b);

export const listCalendars = (signal?: AbortSignal) =>
  api.get<Calendar[]>(`${BASE}/calendars`, undefined, signal);
export const createCalendar = (b: CalendarCreate) => api.post<Calendar>(`${BASE}/calendars`, b);
export const updateCalendar = (id: string, b: CalendarPatch) =>
  api.patch<Calendar>(`${BASE}/calendars/${id}`, b);

export const KEYS = {
  activities: ['scheduling', 'activities'] as const,
  profiles: ['scheduling', 'work-profiles'] as const,
  templates: ['scheduling', 'shift-templates'] as const,
  calendars: ['scheduling', 'calendars'] as const,
};
