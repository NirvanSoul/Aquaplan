import { FlaskConical } from 'lucide-react';

export const DEMO_BANNER_TEXT = 'Entorno de demostración · datos sintéticos';

/** Banner permanente: no se puede cerrar. Contraste texto/fondo >= 7:1. */
export function DemoBanner() {
  return (
    <div
      data-testid="demo-banner"
      className="flex min-h-8 items-center justify-center gap-2 border-b border-warning-text bg-warning-soft px-4 text-sm font-medium text-text"
    >
      <FlaskConical aria-hidden="true" className="size-4 text-warning-text" />
      <span>{DEMO_BANNER_TEXT}</span>
    </div>
  );
}
