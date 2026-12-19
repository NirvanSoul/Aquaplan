import type { HTMLAttributes } from 'react';
import { cn } from '../lib/cn';

type Tone = 'neutral' | 'info' | 'success' | 'warning' | 'danger';
const tones: Record<Tone, string> = {
  neutral: 'bg-bg text-text border-border-strong',
  info: 'bg-info-soft text-sky-text border-sky-strong',
  success: 'bg-success-soft text-success border-success',
  warning: 'bg-warning-soft text-warning-text border-warning-text',
  danger: 'bg-danger-soft text-danger-text border-danger-text',
};

/** El texto de la insignia siempre expresa el estado (no solo el color). */
export function Badge({
  tone = 'neutral',
  className,
  ...props
}: HTMLAttributes<HTMLSpanElement> & { tone?: Tone }) {
  return (
    <span
      className={cn(
        'inline-flex items-center rounded-sm border px-2 py-0.5 text-xs font-medium',
        tones[tone],
        className,
      )}
      {...props}
    />
  );
}
