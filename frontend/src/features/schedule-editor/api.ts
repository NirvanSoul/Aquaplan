import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { apiRequest, API_BASE } from '../../shared/api/client';
import type {
  Activity,
  BulkBody,
  BulkResult,
  CoverageBlock,
  FindingsResponse,
  ScheduleDetail,
  ShiftBody,
  ShiftResult,
  ShiftTemplate,
  ShiftUpdateBody,
} from './types';

// --- Fetchers (contrato S2; el CSRF lo añade apiRequest en toda mutación) ---
export const getSchedule = (id: string, signal?: AbortSignal) =>
  apiRequest<ScheduleDetail>(`/schedules/${id}`, { signal });
export const getFindings = (id: string, signal?: AbortSignal) =>
  apiRequest<FindingsResponse>(`/schedules/${id}/findings`, { signal });
export async function getCoverage(
  id: string,
  date: string,
  blockMinutes = 30,
  signal?: AbortSignal,
): Promise<CoverageBlock[]> {
  const res = await apiRequest<CoverageBlock[] | { blocks: CoverageBlock[] }>(
    `/schedules/${id}/coverage`,
    { query: { date, block_minutes: blockMinutes }, signal },
  );
  return Array.isArray(res) ? res : (res.blocks ?? []);
}
export const listActivities = (signal?: AbortSignal) =>
  apiRequest<Activity[]>('/scheduling/activities', { signal });
export const listShiftTemplates = (signal?: AbortSignal) =>
  apiRequest<ShiftTemplate[]>('/scheduling/shift-templates', { signal });

export const createShift = (id: string, body: ShiftBody) =>
  apiRequest<ShiftResult>(`/schedules/${id}/shifts`, { method: 'POST', body });
export const updateShift = (id: string, shiftId: string, body: ShiftUpdateBody) =>
  apiRequest<ShiftResult>(`/schedules/${id}/shifts/${shiftId}`, { method: 'PUT', body });
export const deleteShift = (id: string, shiftId: string, revision: number) =>
  apiRequest<void>(`/schedules/${id}/shifts/${shiftId}`, {
    method: 'DELETE',
    query: { revision },
  });
export const bulkShifts = (id: string, body: BulkBody) =>
  apiRequest<BulkResult>(`/schedules/${id}/shifts/bulk`, { method: 'POST', body });

export const exportCsvUrl = (id: string) => `${API_BASE}/schedules/${id}/export.csv`;

// --- Claves de consulta ---
export const scheduleKeys = {
  detail: (id: string) => ['schedule', id] as const,
  findings: (id: string) => ['schedule-findings', id] as const,
  coverage: (id: string, date: string) => ['schedule-coverage', id, date] as const,
  activities: ['scheduling-activities'] as const,
  templates: ['scheduling-shift-templates'] as const,
};

// --- Hooks ---
export const useSchedule = (id: string) =>
  useQuery({
    queryKey: scheduleKeys.detail(id),
    queryFn: ({ signal }) => getSchedule(id, signal),
    staleTime: 0,
  });
export const useFindings = (id: string) =>
  useQuery({
    queryKey: scheduleKeys.findings(id),
    queryFn: ({ signal }) => getFindings(id, signal),
    staleTime: 0,
  });
export const useCoverage = (id: string, date: string | null) =>
  useQuery({
    queryKey: scheduleKeys.coverage(id, date ?? ''),
    queryFn: ({ signal }) => getCoverage(id, date as string, 30, signal),
    enabled: !!date,
    staleTime: 0,
  });
export const useActivities = () =>
  useQuery({
    queryKey: scheduleKeys.activities,
    queryFn: ({ signal }) => listActivities(signal),
    staleTime: 5 * 60_000,
  });
export const useShiftTemplates = () =>
  useQuery({
    queryKey: scheduleKeys.templates,
    queryFn: ({ signal }) => listShiftTemplates(signal),
    staleTime: 5 * 60_000,
  });

/** Tras cualquier mutación se refrescan versión, hallazgos y cobertura (el servidor es la fuente de verdad). */
function useInvalidateSchedule(id: string) {
  const qc = useQueryClient();
  return () =>
    Promise.all([
      qc.invalidateQueries({ queryKey: scheduleKeys.detail(id) }),
      qc.invalidateQueries({ queryKey: scheduleKeys.findings(id) }),
      qc.invalidateQueries({ queryKey: ['schedule-coverage', id] }),
    ]);
}

export function useSaveShift(scheduleId: string) {
  const invalidate = useInvalidateSchedule(scheduleId);
  return useMutation({
    mutationFn: (v: { shiftId: string | null; body: ShiftBody; revision?: number }) =>
      v.shiftId
        ? updateShift(scheduleId, v.shiftId, { ...v.body, revision: v.revision ?? 0 })
        : createShift(scheduleId, v.body),
    onSuccess: invalidate,
  });
}
export function useDeleteShift(scheduleId: string) {
  const invalidate = useInvalidateSchedule(scheduleId);
  return useMutation({
    mutationFn: (v: { shiftId: string; revision: number }) =>
      deleteShift(scheduleId, v.shiftId, v.revision),
    onSuccess: invalidate,
  });
}
export function useBulkShifts(scheduleId: string) {
  const invalidate = useInvalidateSchedule(scheduleId);
  return useMutation({
    mutationFn: (body: BulkBody) => bulkShifts(scheduleId, body),
    onSuccess: invalidate,
  });
}
