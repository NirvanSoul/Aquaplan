import { fireEvent, render, screen } from '@testing-library/react';
import { createRef } from 'react';
import { beforeAll, describe, expect, it } from 'vitest';
import { generateEmployees } from './generator';
import { ScheduleGrid, buildItems } from './ScheduleGrid';

// jsdom no hace layout: se simula un viewport de 1000x600.
beforeAll(() => {
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', { configurable: true, value: 600 });
  Object.defineProperty(HTMLElement.prototype, 'clientWidth', { configurable: true, value: 1000 });
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});

function setup(n: number, view: 'week' | 'day' = 'week') {
  const employees = generateEmployees(n);
  const ref = createRef<HTMLDivElement>();
  render(<ScheduleGrid employees={employees} view={view} day={0} scrollRef={ref} />);
  return employees;
}

describe('ScheduleGrid (spike)', () => {
  it('900 empleados: aria-rowcount real y filas renderizadas acotadas', () => {
    const emps = setup(900);
    const grid = screen.getByRole('grid');
    const total = buildItems(emps, new Set()).length; // 900 + 36 grupos
    expect(total).toBe(936);
    expect(grid).toHaveAttribute('aria-rowcount', String(total + 1));
    expect(grid).toHaveAttribute('aria-colcount', '8');
    const rows = screen.getAllByRole('row').length;
    expect(rows).toBeGreaterThan(5);
    expect(rows).toBeLessThan(60); // viewport ~19 filas + overscan
  });

  it('vista dia: 45 columnas aria y virtualizacion horizontal', () => {
    setup(200, 'day');
    expect(screen.getByRole('grid')).toHaveAttribute('aria-colcount', '45');
    const headers = screen.getAllByRole('columnheader').length;
    expect(headers).toBeLessThan(45);
    expect(headers).toBeGreaterThan(2);
  });

  it('plegar un grupo reduce aria-rowcount y navegacion con flechas mueve el tabindex', () => {
    setup(100);
    const grid = screen.getByRole('grid');
    expect(grid).toHaveAttribute('aria-rowcount', '105'); // 100 + 4 grupos + cabecera
    const groupCell = document.querySelector<HTMLElement>('[aria-expanded="true"]')!;
    fireEvent.click(groupCell);
    expect(grid).toHaveAttribute('aria-rowcount', String(105 - 25));
    const first = document.querySelector<HTMLElement>('[tabindex="0"]')!;
    expect(first).toBeTruthy();
    first.focus();
    fireEvent.keyDown(first, { key: 'ArrowDown' });
    expect(document.querySelectorAll('[tabindex="0"]')).toHaveLength(1);
  });
});
