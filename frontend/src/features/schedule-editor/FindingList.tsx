import { AlertTriangle, OctagonAlert } from 'lucide-react';
import type { Finding } from './types';

/** Icono + texto: el significado nunca depende solo del color. */
export function FindingLine({ f }: { f: Finding }) {
  const err = f.severity === 'error';
  return (
    <span className="flex items-start gap-1.5">
      {err ? (
        <OctagonAlert aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-danger-text" />
      ) : (
        <AlertTriangle aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-warning-text" />
      )}
      <span>
        <span
          className={err ? 'font-semibold text-danger-text' : 'font-semibold text-warning-text'}
        >
          {err ? 'Error' : 'Aviso'}:
        </span>{' '}
        {f.message}
      </span>
    </span>
  );
}

export function FindingList({ findings }: { findings: Finding[] }) {
  if (findings.length === 0) return null;
  return (
    <ul className="space-y-1 text-sm">
      {findings.map((f, i) => (
        <li key={`${f.code}-${i}`}>
          <FindingLine f={f} />
        </li>
      ))}
    </ul>
  );
}
