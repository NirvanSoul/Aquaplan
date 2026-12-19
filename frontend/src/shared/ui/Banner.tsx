import type { ReactNode } from 'react';
import { AlertTriangle, CheckCircle2, Info, OctagonAlert } from 'lucide-react';
import { cn } from '../lib/cn';

type Tone = 'info' | 'warning' | 'danger' | 'success';
const tones = {
  info: { cls: 'bg-info-soft border-sky-strong text-text', Icon: Info, role: 'status' },
  warning: {
    cls: 'bg-warning-soft border-warning-text text-text',
    Icon: AlertTriangle,
    role: 'status',
  },
  danger: { cls: 'bg-danger-soft border-danger-text text-text', Icon: OctagonAlert, role: 'alert' },
  success: { cls: 'bg-success-soft border-success text-text', Icon: CheckCircle2, role: 'status' },
} as const;
const iconColor: Record<Tone, string> = {
  info: 'text-sky-text',
  warning: 'text-warning-text',
  danger: 'text-danger-text',
  success: 'text-success',
};

export interface BannerProps {
  tone?: Tone;
  children: ReactNode;
  action?: ReactNode;
  className?: string;
  /** Anula el rol ARIA (p. ej. banner permanente que no debe anunciarse). */
  role?: 'status' | 'alert' | 'none';
}

export function Banner({ tone = 'info', children, action, className, role }: BannerProps) {
  const { cls, Icon, role: defaultRole } = tones[tone];
  return (
    <div
      role={role === 'none' ? undefined : (role ?? defaultRole)}
      className={cn('flex items-start gap-3 border-l-4 px-4 py-2', cls, className)}
    >
      <Icon aria-hidden="true" className={cn('mt-0.5 size-4 shrink-0', iconColor[tone])} />
      <div className="min-w-0 flex-1">{children}</div>
      {action}
    </div>
  );
}
