import { describe, expect, it } from 'vitest';
import { DAY_END_MIN, DAY_START_MIN, categoryAt, generateEmployees, mulberry32 } from './generator';

describe('generador sintetico determinista', () => {
  it('mismo seed => mismos datos; otro seed => distintos', () => {
    expect(generateEmployees(50, 7)).toEqual(generateEmployees(50, 7));
    expect(generateEmployees(50, 7)).not.toEqual(generateEmployees(50, 8));
    const a = mulberry32(3);
    const b = mulberry32(3);
    expect([a(), a(), a()]).toEqual([b(), b(), b()]);
  });

  it('respeta limites: horas 08-19, 3-6 segmentos contiguos, 7 dias', () => {
    const emps = generateEmployees(200);
    expect(emps).toHaveLength(200);
    for (const e of emps) {
      expect(e.days).toHaveLength(7);
      for (const sh of e.days) {
        if (!sh) continue;
        expect(sh.start).toBeGreaterThanOrEqual(DAY_START_MIN);
        expect(sh.end).toBeLessThanOrEqual(DAY_END_MIN);
        expect(sh.segments.length).toBeGreaterThanOrEqual(3);
        expect(sh.segments.length).toBeLessThanOrEqual(6);
        expect(sh.segments[0]?.start).toBe(sh.start);
        expect(sh.segments.at(-1)?.end).toBe(sh.end);
        sh.segments.forEach((s, i) => {
          expect(s.end).toBeGreaterThan(s.start);
          if (i > 0) expect(s.start).toBe(sh.segments[i - 1]?.end);
        });
      }
    }
  });

  it('categoryAt devuelve null fuera de turno', () => {
    const sh = generateEmployees(30)
      .flatMap((e) => e.days)
      .find((d) => d)!;
    expect(categoryAt(sh, sh.start)).toBe(sh.segments[0]?.cat);
    expect(categoryAt(sh, sh.end)).toBeNull();
    expect(categoryAt(null, 600)).toBeNull();
  });
});
