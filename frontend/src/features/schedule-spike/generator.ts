/**
 * SPIKE DESECHABLE (S1-13). Datos SINTETICOS ARBITRARIOS para medir rendimiento.
 * Categorias, duraciones y horas NO son reglas de AquaService ni modelo de horarios.
 */
export const DAY_START_MIN = 8 * 60; // 08:00
export const DAY_END_MIN = 19 * 60; // 19:00
export const SLOT_MIN = 15;
export const DAY_SLOTS = (DAY_END_MIN - DAY_START_MIN) / SLOT_MIN; // 44
export const DAY_LABELS = ['Lun', 'Mar', 'Mie', 'Jue', 'Vie', 'Sab', 'Dom'] as const;

export const CATEGORIES = [
  'Actividad A',
  'Actividad B',
  'Actividad C',
  'Pausa',
  'Ausencia',
] as const;
export type Category = (typeof CATEGORIES)[number];

export interface Segment {
  cat: Category;
  /** minutos desde 00:00 */
  start: number;
  end: number;
}
export interface Shift {
  start: number;
  end: number;
  segments: Segment[];
}
export interface Employee {
  id: number;
  name: string;
  unit: string;
  /** 7 dias; null = sin turno */
  days: (Shift | null)[];
}

/** PRNG mulberry32 determinista. */
export function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const pad = (n: number, w: number) => String(n).padStart(w, '0');
export const fmtTime = (min: number) => `${pad(Math.floor(min / 60), 2)}:${pad(min % 60, 2)}`;

const UNIT_SIZE = 25;

export function generateEmployees(n: number, seed = 1): Employee[] {
  const rnd = mulberry32(seed);
  const int = (lo: number, hi: number) => lo + Math.floor(rnd() * (hi - lo + 1));
  const out: Employee[] = [];
  for (let i = 0; i < n; i++) {
    const days: (Shift | null)[] = [];
    for (let d = 0; d < 7; d++) {
      if (rnd() < 0.3) {
        days.push(null);
        continue;
      }
      const start = DAY_START_MIN + int(0, 16) * SLOT_MIN; // 08:00..12:00
      const maxSlots = (DAY_END_MIN - start) / SLOT_MIN;
      const slots = Math.min(maxSlots, int(16, 32)); // 4h..8h
      const nSeg = Math.min(slots, int(3, 6));
      // cortes en multiplos de 15 min
      const cuts = new Set<number>();
      while (cuts.size < nSeg - 1) cuts.add(int(1, slots - 1));
      const bounds = [0, ...[...cuts].sort((a, b) => a - b), slots];
      const segments: Segment[] = [];
      let prev: Category | null = null;
      for (let s = 0; s < nSeg; s++) {
        let cat: Category;
        do cat = CATEGORIES[int(0, CATEGORIES.length - 1)] as Category;
        while (cat === prev);
        prev = cat;
        segments.push({
          cat,
          start: start + (bounds[s] as number) * SLOT_MIN,
          end: start + (bounds[s + 1] as number) * SLOT_MIN,
        });
      }
      days.push({ start, end: start + slots * SLOT_MIN, segments });
    }
    out.push({
      id: i + 1,
      name: `Empleado ${pad(i + 1, 4)}`,
      unit: `Unidad sintética ${pad(Math.floor(i / UNIT_SIZE) + 1, 2)}`,
      days,
    });
  }
  return out;
}

/** Categoria activa de un empleado/dia en un intervalo de 15 min (inicio en minutos). */
export function categoryAt(shift: Shift | null, minute: number): Category | null {
  if (!shift) return null;
  for (const s of shift.segments) if (minute >= s.start && minute < s.end) return s.cat;
  return null;
}
