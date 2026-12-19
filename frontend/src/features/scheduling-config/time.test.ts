import { describe, expect, it } from 'vitest';
import { checkActivityRows, formatHm, toMinutes } from './time';

describe('time helpers', () => {
  it('toMinutes y formatHm', () => {
    expect(toMinutes('08:30')).toBe(510);
    expect(toMinutes('24:00')).toBeNull();
    expect(toMinutes('08:30:15')).toBeNull();
    expect(formatHm(480)).toBe('8 h 0 min');
    expect(formatHm(75)).toBe('1 h 15 min');
  });
  const box = { start: '08:30', end: '17:30' };
  it('acepta actividades contiguas dentro del rango', () => {
    const r = checkActivityRows(box, [
      { start: '08:30', end: '12:30' },
      { start: '12:30', end: '13:30' },
    ]);
    expect(r.container).toBeNull();
    expect(r.rows).toEqual([null, null]);
  });
  it('detecta solape, fuera de rango y rangos invertidos', () => {
    const r = checkActivityRows(box, [
      { start: '08:30', end: '12:30' },
      { start: '12:00', end: '13:00' },
      { start: '17:00', end: '18:00' },
      { start: '10:00', end: '09:00' },
    ]);
    expect(r.rows[0]).toMatch(/solapa/);
    expect(r.rows[1]).toMatch(/solapa/);
    expect(r.rows[2]).toMatch(/dentro del rango/);
    expect(r.rows[3]).toMatch(/posterior/);
  });
  it('error del rango contenedor', () => {
    expect(checkActivityRows({ start: '10:00', end: '09:00' }, []).container).toMatch(/posterior/);
  });
});
