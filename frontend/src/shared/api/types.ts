/**
 * Tipos de la API derivados del contrato generado (`schema.d.ts`, a su vez generado de
 * `contracts/openapi.json` con `npm run gen:api`). No escribir tipos de la API a mano aquí.
 */
import type { components } from './schema';

type S = components['schemas'];

export type ApiFieldError = S['FieldErrorDoc'];
export type ApiErrorBody = S['ErrorEnvelope'];
export type DemoUserRole = S['DemoRole'];
export type DemoUser = S['DemoUser'];
export type Grant = S['Grant'];
export type Me = S['Me'];
export type OrgUnit = S['OrgUnit'];
export type OrgTeam = S['OrgTeam'];
export type NamedRef = S['NamedRef'];
export type EmployeeListItem = S['EmployeeItem'];
export type EmployeePage = S['EmployeePage'];
export type EmployeeDetail = S['EmployeeDetail'];
export type EmployeeMembership = S['MembershipHistory'];
export type EmployeePositionEntry = S['PositionHistory'];
export type AuditEntry = S['AuditItem'];
export type AuditPage = S['AuditPage'];

export type CreateUnitBody = S['CreateUnit'];
export type UpdateUnitBody = S['PatchUnit'];
export type MoveUnitBody = S['MoveUnit'];
export type ArchiveBody = S['ArchiveRequest'];
export type CreateTeamBody = S['CreateTeam'];
