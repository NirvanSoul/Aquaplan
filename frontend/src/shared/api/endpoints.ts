import { api } from './client';
import type {
  ArchiveBody,
  CreateTeamBody,
  CreateUnitBody,
  DemoUser,
  EmployeeDetail,
  EmployeeListItem,
  EmployeePage,
  AuditPage,
  Me,
  MoveUnitBody,
  OrgTeam,
  OrgUnit,
  UpdateUnitBody,
} from './types';

export const getDemoUsers = (signal?: AbortSignal) =>
  api.get<DemoUser[]>('/auth/demo-users', undefined, signal);
export const demoLogin = (userId: string) =>
  api.post<void>('/auth/demo-login', { user_id: userId });
export const logout = () => api.post<void>('/auth/logout');
export const getMe = (signal?: AbortSignal) => api.get<Me>('/me', undefined, signal);

// --- Organización ---
export const listUnits = (at: string, signal?: AbortSignal) =>
  api.get<OrgUnit[]>('/org/units', { at }, signal);
export const createUnit = (b: CreateUnitBody) => api.post<OrgUnit>('/org/units', b);
export const updateUnit = (id: string, b: UpdateUnitBody) =>
  api.patch<OrgUnit>(`/org/units/${id}`, b);
export const moveUnit = (id: string, b: MoveUnitBody) =>
  api.post<unknown>(`/org/units/${id}/move`, b);
export const archiveUnit = (id: string, b: ArchiveBody) =>
  api.post<unknown>(`/org/units/${id}/archive`, b);
export const listTeams = (unitId: string, at: string, signal?: AbortSignal) =>
  api.get<OrgTeam[]>('/org/teams', { unit_id: unitId, at }, signal);
export const createTeam = (b: CreateTeamBody) => api.post<OrgTeam>('/org/teams', b);
export const archiveTeam = (id: string, b: ArchiveBody) =>
  api.post<unknown>(`/org/teams/${id}/archive`, b);

// --- Plantilla ---
export interface EmployeeFilters {
  at?: string;
  unit_id?: string;
  team_id?: string;
  q?: string;
}
/** Recorre todas las páginas por cursor (limit=1000) hasta completar. */
export async function listAllEmployees(
  filters: EmployeeFilters,
  signal?: AbortSignal,
): Promise<EmployeeListItem[]> {
  const all: EmployeeListItem[] = [];
  let cursor: string | null = null;
  do {
    const page: EmployeePage = await api.get<EmployeePage>(
      '/employees',
      { ...filters, limit: 1000, cursor },
      signal,
    );
    all.push(...page.items);
    cursor = page.next_cursor ?? null;
  } while (cursor);
  return all;
}
export const getEmployee = (id: string, at: string, signal?: AbortSignal) =>
  api.get<EmployeeDetail>(`/employees/${id}`, { at }, signal);

// --- Auditoría ---
export const listAudit = (
  q: { entity_type?: string; entity_id?: string; cursor?: string | null },
  signal?: AbortSignal,
) => api.get<AuditPage>('/audit', { ...q, limit: 100 }, signal);
