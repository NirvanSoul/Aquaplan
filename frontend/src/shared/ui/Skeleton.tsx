import type { HTMLAttributes } from 'react';
import { cn } from '../lib/cn';

/** Marcador de carga con dimensiones estables; decorativo para lectores (aria-hidden). */
export function Skeleton({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
  return (
    <div
      aria-hidden="true"
      className={cn('motion-skeleton rounded-sm bg-border', className)}
      {...props}
    />
  );
}
