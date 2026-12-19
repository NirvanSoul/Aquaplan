import type { Activity, Finding, Shift } from './types';
import { dayLabelLong, hhmm } from './time';

export const cellKey = (employeeId: string, date: string) => `${employeeId}|${date}`;
export const splitKey = (k: string): [string, string] => {
  const i = k.indexOf('|');
  return [k.slice(0, i), k.slice(i + 1)];
};

export const MODALITY_LABEL = { onsite: 'presencial', remote: 'remoto' } as const;

export function summarizeFindings(fs: Finding[] | undefined): string {
  if (!fs || fs.length === 0) return '';
  const e = fs.filter((f) => f.severity === 'error').length;
  const w = fs.length - e;
  const parts: string[] = [];
  if (e) parts.push(`${e} ${e === 1 ? 'error' : 'errores'}`);
  if (w) parts.push(`${w} ${w === 1 ? 'aviso' : 'avisos'}`);
  return parts.join(' y ');
}

export function describeCell(
  name: string,
  date: string,
  shift: Shift | undefined,
  findings: Finding[] | undefined,
  acts: ReadonlyMap<string, Activity>,
  selected: boolean,
): string {
  const head = `${name}, ${dayLabelLong(date)}: `;
  let body = 'sin turno';
  if (shift) {
    const list = shift.activities
      .map(
        (a) =>
          `${acts.get(a.activity_id)?.name ?? 'actividad'} ${hhmm(a.start_time)}-${hhmm(a.end_time)}`,
      )
      .join('; ');
    body = `turno ${hhmm(shift.start_time)}-${hhmm(shift.end_time)}, ${MODALITY_LABEL[shift.modality]}${list ? `, actividades: ${list}` : ''}`;
  }
  const f = summarizeFindings(findings);
  return `${head}${body}${f ? `. Hallazgos: ${f}` : ''}${selected ? '. Seleccionada' : ''}`;
}
