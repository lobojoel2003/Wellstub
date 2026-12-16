import { describe, expect, it } from "vitest";
import {
  dateLabel,
  decimal,
  money,
  money0,
  moneyCompact,
  monthLabel,
  monthLong,
  monthRange,
  monthTick,
  num,
  pct,
  plural,
  points,
  productLabel,
} from "./format";

describe("format", () => {
  it("formats money", () => {
    expect(money(1234.5)).toBe("$1,234.50");
    expect(money(-12.404)).toBe("-$12.40");
    expect(money(-0.001)).toBe("$0.00");
    expect(money(null)).toBe("–");
    expect(money0(1234.56)).toBe("$1,235");
    expect(moneyCompact(0)).toBe("$0");
    expect(moneyCompact(950)).toBe("$950");
    expect(moneyCompact(1500)).toBe("$1.5K");
    expect(moneyCompact(12000)).toBe("$12K");
    expect(moneyCompact(2_500_000)).toBe("$2.5M");
    expect(moneyCompact(-1500)).toBe("-$1.5K");
  });

  it("formats percentages and points", () => {
    expect(pct(0.0123)).toBe("1.2%");
    expect(pct(0.42)).toBe("42%");
    expect(pct(0.42, 1)).toBe("42.0%");
    expect(pct(undefined)).toBe("–");
    expect(points(0.042)).toBe("+4.2 pts");
    expect(points(-0.15)).toBe("-15 pts");
  });

  it("formats months and dates", () => {
    expect(monthLabel("2025-09")).toBe("Sep 2025");
    expect(monthLong("2025-09")).toBe("September 2025");
    expect(monthTick("2025-09")).toBe("Sep '25");
    expect(monthLabel(null)).toBe("–");
    expect(monthLabel("junk")).toBe("junk");
    expect(dateLabel("2026-04-20")).toBe("Apr 20, 2026");
    expect(dateLabel("2026-04-20T10:00:00")).toBe("Apr 20, 2026");
    expect(monthRange("2025-11", "2026-02")).toEqual(["2025-11", "2025-12", "2026-01", "2026-02"]);
    expect(monthRange("2026-02", "2025-11")).toEqual([]);
  });

  it("formats numbers and labels", () => {
    expect(decimal(0.00390625)).toBe("0.00390625");
    expect(decimal(null)).toBe("–");
    expect(num(1234.5)).toBe("1,234.50");
    expect(num(1234.5, 0)).toBe("1,235");
    expect(productLabel("ngl")).toBe("NGL");
    expect(productLabel("sulfur")).toBe("Other");
    expect(plural(1, "flag")).toBe("1 flag");
    expect(plural(2, "flag")).toBe("2 flags");
    expect(plural(3, "property", "properties")).toBe("3 properties");
  });
});
