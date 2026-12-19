/** Utilidades de medicion del spike (solo navegador; seguras si la API no existe). */
export interface LongTaskStats {
  count: number;
  maxMs: number;
  totalMs: number;
}

export function observeLongTasks(onTask: (durationMs: number) => void): () => void {
  if (typeof PerformanceObserver === 'undefined') return () => {};
  if (!PerformanceObserver.supportedEntryTypes?.includes('longtask')) return () => {};
  const po = new PerformanceObserver((list) => {
    for (const e of list.getEntries()) onTask(e.duration);
  });
  po.observe({ entryTypes: ['longtask'] });
  return () => po.disconnect();
}

/** Resuelve tras el primer frame pintado tras el commit (rAF + macrotarea). */
export function afterNextPaint(cb: (nowMs: number) => void): () => void {
  let cancelled = false;
  const id = requestAnimationFrame(() => {
    setTimeout(() => {
      if (!cancelled) cb(performance.now());
    }, 0);
  });
  return () => {
    cancelled = true;
    cancelAnimationFrame(id);
  };
}

export interface AutoScrollResult {
  durationMs: number;
  frames: number;
  maxFrameGapMs: number;
  framesOver50ms: number;
  distancePx: number;
}

/** Recorre scrollTop de 0 al final a velocidad constante (px/s). */
export function autoScroll(
  el: HTMLElement,
  pxPerSec: number,
  onDone: (r: AutoScrollResult) => void,
): () => void {
  el.scrollTop = 0;
  const maxTop = el.scrollHeight - el.clientHeight;
  const t0 = performance.now();
  let last = t0;
  let frames = 0;
  let maxGap = 0;
  let over50 = 0;
  let raf = 0;
  const step = (now: number) => {
    const gap = now - last;
    last = now;
    if (frames > 0) {
      maxGap = Math.max(maxGap, gap);
      if (gap > 50) over50++;
    }
    frames++;
    const top = Math.min(maxTop, ((now - t0) / 1000) * pxPerSec);
    el.scrollTop = top;
    if (top >= maxTop) {
      onDone({
        durationMs: now - t0,
        frames,
        maxFrameGapMs: maxGap,
        framesOver50ms: over50,
        distancePx: maxTop,
      });
      return;
    }
    raf = requestAnimationFrame(step);
  };
  raf = requestAnimationFrame(step);
  return () => cancelAnimationFrame(raf);
}
