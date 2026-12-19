import { api } from '../../shared/api/client';
import type {
  CreateScheduleBody,
  CreateScheduleResponse,
  DiscardBody,
  ScheduleFilters,
  ScheduleVersionSummary,
} from './types';

export const listSchedules = (f: ScheduleFilters, signal?: AbortSignal) =>
  api.get<ScheduleVersionSummary[]>('/schedules', { ...f }, signal);
export const createSchedule = (b: CreateScheduleBody) =>
  api.post<CreateScheduleResponse>('/schedules', b);
export const discardSchedule = (id: string, b: DiscardBody) =>
  api.post<unknown>(`/schedules/${id}/discard`, b);

export const SCHEDULES_KEY = ['schedules'] as const;
