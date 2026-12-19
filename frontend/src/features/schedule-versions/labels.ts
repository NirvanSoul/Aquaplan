import type { VersionKind, VersionStatus } from './types';

export const STATUS_LABELS: Record<VersionStatus, string> = {
  draft: 'Borrador',
  in_review: 'En revisión',
  published: 'Publicado',
  superseded: 'Sustituido',
  discarded: 'Descartado',
};
export const STATUS_TONES: Record<
  VersionStatus,
  'neutral' | 'info' | 'success' | 'warning' | 'danger'
> = {
  draft: 'warning',
  in_review: 'info',
  published: 'success',
  superseded: 'neutral',
  discarded: 'neutral',
};
export const KIND_LABELS: Record<VersionKind, string> = { plan: 'Plan', scenario: 'Escenario' };
export const SKIP_LABELS: Record<string, string> = {
  employee_not_in_unit: 'Persona fuera de la unidad',
  date_outside_period: 'Fecha fuera del periodo',
};

/** Último día incluido de un periodo con fin exclusivo (aritmética en UTC, sin zona horaria). */
export function lastDay(endExclusive: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(endExclusive);
  if (!m) return endExclusive;
  const d = new Date(Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3]) - 1));
  return d.toISOString().slice(0, 10);
}
