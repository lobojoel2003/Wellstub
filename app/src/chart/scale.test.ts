import { describe, expect, it } from "vitest";
import { labelEvery, linear, niceStep, niceTicks, showTick } from "./scale";

describe("scale", () => {
  it("maps and inverts", () => {
    const s = linear([0, 100], [200, 0]);
    expect(s(0)).toBe(200);
    expect(s(50)).toBe(100);
    expect(s.invert(100)).toBe(50);
    expect(linear([5, 5], [0, 10])(5)).toBe(0);
  });

  it("picks nice steps and ticks", () => {
    expect(niceStep(0.42, 4)).toBe(0.1);
    expect(niceStep(4200, 4)).toBe(1000);
    expect(niceStep(0)).toBe(1);
    expect(niceTicks(0.42)).toEqual([0, 0.1, 0.2, 0.3, 0.4, 0.5]);
    expect(niceTicks(3800)).toEqual([0, 1000, 2000, 3000, 4000]);
    expect(niceTicks(9)).toEqual([0, 2, 4, 6, 8, 10]);
    expect(niceTicks(0.0123, 4)).toEqual([0, 0.0025, 0.005, 0.0075, 0.01, 0.0125]);
  });

  it("thins category labels", () => {
    expect(labelEvery(21, 700)).toBe(2);
    expect(labelEvery(6, 700)).toBe(1);
    expect(labelEvery(1, 10)).toBe(1);
    expect([0, 1, 2, 3, 4].filter((i) => showTick(i, 5, 2))).toEqual([0, 2, 4]);
    expect([0, 1, 2, 3, 4, 5, 6].filter((i) => showTick(i, 7, 3))).toEqual([0, 3, 6]);
    // 21 months, every 3rd: Jul '26 (18) would crowd Sep '26 (20), so it is dropped.
    expect([...Array(21).keys()].filter((i) => showTick(i, 21, 3))).toEqual([
      0, 3, 6, 9, 12, 15, 20,
    ]);
    expect([0, 1, 2].filter((i) => showTick(i, 3, 1))).toEqual([0, 1, 2]);
  });
});
