import type { CSSProperties } from 'react';
import type { Activity, ActivityKind } from './types';

/** color_token (nombre de token del design system) -> variable CSS. Lista cerrada; resto = muted. */
const TOKEN_VAR: Record<string, string> = {
  primary: 'var(--color-primary)',
  sky: 'var(--color-sky-text)',
  aqua: 'var(--color-aqua-text)',
  warning: 'var(--color-warning-text)',
  success: 'var(--color-success)',
  danger: 'var(--color-danger-text)',
  muted: 'var(--color-muted)',
};
export const tokenColor = (t: string | undefined) => TOKEN_VAR[t ?? ''] ?? TOKEN_VAR.muted;

/** Patrón por `kind` (el color nunca es el único portador de significado: patrón + abreviatura + nombre). */
const PATTERN: Record<ActivityKind, string> = {
  work: 'none',
  break: 'repeating-linear-gradient(45deg, rgb(255 255 255 / .55) 0 2px, transparent 2px 5px)',
  meal: 'radial-gradient(circle, rgb(255 255 255 / .7) 1px, transparent 1.4px) 0 0 / 4px 4px',
  training: 'repeating-linear-gradient(90deg, rgb(255 255 255 / .5) 0 2px, transparent 2px 5px)',
  meeting: 'repeating-linear-gradient(-45deg, rgb(255 255 255 / .5) 0 2px, transparent 2px 5px)',
  other: 'linear-gradient(rgb(255 255 255 / .4), rgb(255 255 255 / .4))',
};

export function activityStyle(a: Activity | undefined): CSSProperties {
  if (!a) return { background: 'var(--color-border-strong)' };
  return { backgroundColor: tokenColor(a.color_token), backgroundImage: PATTERN[a.kind] };
}
export const activityAbbr = (a: Activity | undefined) => (a ? a.code.slice(0, 3) : '?');
export const KIND_LABEL: Record<ActivityKind, string> = {
  work: 'Trabajo',
  break: 'Descanso',
  meal: 'Almuerzo',
  training: 'Formación',
  meeting: 'Reunión',
  other: 'Otro',
};
