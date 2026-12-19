import type { CSSProperties } from 'react';
import type { Category } from './generator';

/** Color + patron + codigo de texto: el color nunca es el unico portador de significado. */
export const CATEGORY_STYLE: Record<Category, { code: string; style: CSSProperties }> = {
  'Actividad A': {
    code: 'A',
    style: { background: 'var(--color-sky-text)', color: '#fff' },
  },
  'Actividad B': {
    code: 'B',
    style: {
      background:
        'repeating-linear-gradient(45deg, var(--color-aqua-text) 0 4px, var(--color-aqua) 4px 8px)',
      color: '#fff',
    },
  },
  'Actividad C': {
    code: 'C',
    style: {
      background:
        'radial-gradient(circle, var(--color-primary) 1.2px, transparent 1.6px) 0 0/6px 6px, var(--color-sky)',
      color: 'var(--color-primary)',
    },
  },
  Pausa: {
    code: 'P',
    style: {
      background:
        'repeating-linear-gradient(90deg, var(--color-warning-soft) 0 3px, var(--color-surface) 3px 6px)',
      color: 'var(--color-warning-text)',
      boxShadow: 'inset 0 0 0 1px var(--color-warning-text)',
    },
  },
  Ausencia: {
    code: 'X',
    style: {
      background:
        'repeating-linear-gradient(-45deg, var(--color-border) 0 3px, var(--color-surface) 3px 6px)',
      color: 'var(--color-text)',
      boxShadow: 'inset 0 0 0 1px var(--color-border-strong)',
    },
  },
};
