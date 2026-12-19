/** Fecha local de hoy como YYYY-MM-DD (para inputs type=date). */
export function todayIso(now: Date = new Date()): string {
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, '0');
  const d = String(now.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

/** Formatea 'YYYY-MM-DD' como fecha es-ES sin desplazamiento por zona horaria. */
export function formatDate(iso: string | null | undefined): string {
  if (!iso) return '—';
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m) return iso;
  return `${m[3]}/${m[2]}/${m[1]}`;
}

/** Instante RFC 3339 → fecha y hora locales es-ES. */
export function formatDateTime(instant: string): string {
  const d = new Date(instant);
  if (Number.isNaN(d.getTime())) return instant;
  return d.toLocaleString('es-ES', { dateStyle: 'short', timeStyle: 'medium' });
}

/** Vigencia semiabierta [from, to) para mostrar. */
export function formatValidity(from: string, to: string | null | undefined): string {
  return to ? `${formatDate(from)} – ${formatDate(to)}` : `Desde ${formatDate(from)}`;
}
