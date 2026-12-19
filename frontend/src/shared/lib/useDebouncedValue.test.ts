import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useDebouncedValue } from './useDebouncedValue';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe('useDebouncedValue', () => {
  it('solo emite el último valor tras 250 ms sin cambios', () => {
    const { result, rerender } = renderHook(({ v }) => useDebouncedValue(v, 250), {
      initialProps: { v: '' },
    });
    rerender({ v: 'a' });
    act(() => void vi.advanceTimersByTime(200));
    rerender({ v: 'ab' });
    act(() => void vi.advanceTimersByTime(200));
    expect(result.current).toBe('');
    act(() => void vi.advanceTimersByTime(50));
    expect(result.current).toBe('ab');
  });
});
