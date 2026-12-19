/** Utilidades de hora local "HH:MM" y fechas ISO sin zona horaria. */
export function toMin(t: string): number {
  const m = /^(\d{1,2}):(\d{2})/.exec(t);
  return m ? Number(m[1]) * 60 + Number(m[2]) : NaN;
}
export function fmtMin(min: number): string {
  const h = Math.floor(min / 60);
  return `${String(h).padStart(2, '0')}:${String(min % 60).padStart(2, '0')}`;
}
export const hhmm = (t: string) => t.slice(0, 5);

export function addDays(iso: string, n: number): string {
  const d = new Date(`${iso}T00:00:00Z`);
  d.setUTCDate(d.getUTCDate() + n);
  return d.toISOString().slice(0, 10);
}
export function daysBetween(startIso: string, endExclusiveIso: string): string[] {
  const out: string[] = [];
  for (let d = startIso; d < endExclusiveIso && out.length < 42; d = addDays(d, 1)) out.push(d);
  return out;
}
const WD = ['dom', 'lun', 'mar', 'mié', 'jue', 'vie', 'sáb'];
const WD_LONG = ['domingo', 'lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado'];
export function weekdayShort(iso: string): string {
  return WD[new Date(`${iso}T00:00:00Z`).getUTCDay()] as string;
}
export function weekdayLong(iso: string): string {
  return WD_LONG[new Date(`${iso}T00:00:00Z`).getUTCDay()] as string;
}
export function dayLabel(iso: string): string {
  return `${weekdayShort(iso)} ${iso.slice(8, 10)}/${iso.slice(5, 7)}`;
}
export function dayLabelLong(iso: string): string {
  return `${weekdayLong(iso)} ${iso.slice(8, 10)}/${iso.slice(5, 7)}/${iso.slice(0, 4)}`;
}
