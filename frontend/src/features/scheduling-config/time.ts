/** "HH:MM" → minutos del día, o null si no es válido (segundos prohibidos por el contrato). */
export function toMinutes(t: string): number | null {
  const m = /^([01]\d|2[0-3]):([0-5]\d)$/.exec(t);
  return m ? Number(m[1]) * 60 + Number(m[2]) : null;
}

/** 480 → "8 h 0 min". */
export function formatHm(minutes: number): string {
  if (!Number.isFinite(minutes) || minutes < 0) return '—';
  return `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

export interface RowRange {
  start: string;
  end: string;
}
export interface RangeCheck {
  /** Error por fila (mismo índice que la entrada) o null. */
  rows: (string | null)[];
  /** Error del rango contenedor. */
  container: string | null;
}

/** Valida filas [inicio, fin) dentro del rango contenedor y sin solapes (tocarse en el borde es válido). */
export function checkActivityRows(container: RowRange, rows: RowRange[]): RangeCheck {
  const cs = toMinutes(container.start);
  const ce = toMinutes(container.end);
  const out: RangeCheck = { rows: rows.map(() => null), container: null };
  if (cs === null || ce === null) out.container = 'Indica hora de inicio y de fin.';
  else if (ce <= cs) out.container = 'La hora de fin debe ser posterior a la de inicio.';
  const parsed = rows.map((r) => ({ s: toMinutes(r.start), e: toMinutes(r.end) }));
  parsed.forEach((p, i) => {
    if (p.s === null || p.e === null) out.rows[i] = 'Indica inicio y fin.';
    else if (p.e <= p.s) out.rows[i] = 'El fin debe ser posterior al inicio.';
    else if (cs !== null && ce !== null && ce > cs && (p.s < cs || p.e > ce))
      out.rows[i] = 'Debe quedar dentro del rango de la plantilla.';
  });
  const valid = parsed
    .map((p, i) => ({ ...p, i }))
    .filter((p) => p.s !== null && p.e !== null && p.e > p.s)
    .sort((a, b) => a.s! - b.s!);
  for (let k = 1; k < valid.length; k++) {
    const prev = valid[k - 1]!;
    const cur = valid[k]!;
    if (cur.s! < prev.e!) {
      out.rows[cur.i] ??= 'Se solapa con otra actividad.';
      out.rows[prev.i] ??= 'Se solapa con otra actividad.';
    }
  }
  return out;
}
