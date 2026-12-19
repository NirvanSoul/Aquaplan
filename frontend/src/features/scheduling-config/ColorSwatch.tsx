import { COLOR_TOKENS, colorLabel } from './labels';

/** Muestra el color del token Y su nombre en texto (no solo color). */
export function ColorSwatch({ token, letter }: { token: string; letter?: string }) {
  const known = COLOR_TOKENS.find((c) => c.token === token);
  return (
    <span className="inline-flex items-center gap-2">
      <span
        aria-hidden="true"
        className="inline-flex size-6 items-center justify-center rounded-sm border border-border-strong text-xs font-semibold"
        style={{
          background: `var(--color-${token})`,
          color: known?.light ? 'var(--color-primary)' : '#fff',
        }}
      >
        {letter ?? ''}
      </span>
      <span>{colorLabel(token)}</span>
    </span>
  );
}
