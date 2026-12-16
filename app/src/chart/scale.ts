/** Linear scale from a domain to a pixel range. */
export function linear(domain: [number, number], range: [number, number]) {
  const [d0, d1] = domain;
  const [r0, r1] = range;
  const span = d1 - d0 || 1;
  const f = (v: number) => r0 + ((v - d0) / span) * (r1 - r0);
  f.invert = (px: number) => d0 + ((px - r0) / (r1 - r0)) * span;
  return f;
}

/** The smallest "nice" step (1, 2, 2.5 or 5 x 10^n) that covers `max` in at most count + 1 steps. */
export function niceStep(max: number, count = 4): number {
  if (max <= 0 || !Number.isFinite(max)) return 1;
  const mag = 10 ** Math.floor(Math.log10(max / count));
  for (const m of [1, 10]) {
    for (const nice of [1, 2, 2.5, 5]) {
      const step = nice * mag * m;
      if (Math.ceil(max / step - 1e-9) <= count + 1) return step;
    }
  }
  return 10 * mag;
}

/** Ticks from 0 to a rounded-up maximum. */
export function niceTicks(max: number, count = 4): number[] {
  const step = niceStep(max, count);
  const top = Math.max(step, Math.ceil(max / step - 1e-9) * step);
  const ticks: number[] = [];
  for (let v = 0; v < top + step / 2; v += step) ticks.push(Number(v.toPrecision(12)));
  return ticks;
}

/** Show every nth category label so they don't collide. */
export function labelEvery(n: number, width: number, labelWidth = 52): number {
  if (n <= 1) return 1;
  const fit = Math.max(1, Math.floor(width / labelWidth));
  return Math.max(1, Math.ceil(n / fit));
}

/** Whether category i of n gets a label: every `every`th one, plus the last, dropping a
 *  regular label that would sit too close to the last. */
export function showTick(i: number, n: number, every: number): boolean {
  if (i === n - 1) return true;
  return i % every === 0 && n - 1 - i >= every * 0.75;
}
