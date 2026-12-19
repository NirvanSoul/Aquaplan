import type { ActivityKind, Modality } from './types';

export const KIND_LABELS: Record<ActivityKind, string> = {
  work: 'Trabajo',
  break: 'Descanso',
  meal: 'Almuerzo',
  training: 'Formación',
  meeting: 'Reunión',
  other: 'Otra',
};
export const MODALITY_LABELS: Record<Modality, string> = {
  onsite: 'Presencial',
  remote: 'Remoto',
};
export const WEEKDAYS = [
  { iso: 1, label: 'Lunes' },
  { iso: 2, label: 'Martes' },
  { iso: 3, label: 'Miércoles' },
  { iso: 4, label: 'Jueves' },
  { iso: 5, label: 'Viernes' },
  { iso: 6, label: 'Sábado' },
  { iso: 7, label: 'Domingo' },
] as const;

/** Tokens de color existentes en `shared/design/tokens.css` (`--color-<token>`). `light` = texto oscuro encima. */
export const COLOR_TOKENS: { token: string; label: string; light: boolean }[] = [
  { token: 'primary', label: 'Azul principal', light: false },
  { token: 'sky', label: 'Cielo', light: true },
  { token: 'sky-strong', label: 'Cielo intenso', light: false },
  { token: 'sky-text', label: 'Cielo oscuro', light: false },
  { token: 'aqua', label: 'Aqua', light: true },
  { token: 'aqua-strong', label: 'Aqua intenso', light: false },
  { token: 'aqua-text', label: 'Aqua oscuro', light: false },
  { token: 'success', label: 'Verde', light: false },
  { token: 'warning', label: 'Ámbar', light: true },
  { token: 'warning-text', label: 'Ámbar oscuro', light: false },
  { token: 'danger-text', label: 'Rojo', light: false },
  { token: 'muted', label: 'Gris', light: false },
];
export const colorLabel = (token: string) =>
  COLOR_TOKENS.find((c) => c.token === token)?.label ?? token;
