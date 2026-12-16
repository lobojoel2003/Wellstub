const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTHS_LONG = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];

const usd = new Intl.NumberFormat("en-US", { style: "currency", currency: "USD" });
const usd0 = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  maximumFractionDigits: 0,
});

/** $1,234.56 */
export function money(v: number | null | undefined): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "–";
  const r = Math.round(v * 100) / 100;
  return usd.format(Object.is(r, -0) || r === 0 ? 0 : r);
}

/** $1,235 for large standalone figures. */
export function money0(v: number | null | undefined): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "–";
  return usd0.format(Math.round(v));
}

/** Axis ticks: $0, $500, $1.5K, $12K, $1.2M. */
export function moneyCompact(v: number): string {
  const a = Math.abs(v);
  const sign = v < 0 ? "-" : "";
  if (a >= 1_000_000) return `${sign}$${trim(a / 1_000_000)}M`;
  if (a >= 1000) return `${sign}$${trim(a / 1000)}K`;
  return `${sign}$${Math.round(a)}`;
}

function trim(n: number): string {
  return n.toFixed(n >= 100 ? 0 : 1).replace(/\.0$/, "");
}

/** 0.0123 -> "1.2%", 0.42 -> "42%". */
export function pct(v: number | null | undefined, digits?: number): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "–";
  const p = v * 100;
  const d = digits ?? (Math.abs(p) < 10 ? 1 : 0);
  return `${p.toFixed(d)}%`;
}

/** Percentage-point change, signed: "+4.2 pts". */
export function points(delta: number): string {
  const p = delta * 100;
  const s = Math.abs(p) < 10 ? p.toFixed(1) : p.toFixed(0);
  return `${p > 0 ? "+" : ""}${s} pts`;
}

export function decimal(v: number | null | undefined): string {
  if (v === null || v === undefined) return "–";
  return v.toFixed(8);
}

export function num(v: number | null | undefined, digits = 2): string {
  if (v === null || v === undefined) return "–";
  return v.toLocaleString("en-US", {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
}

/** "2025-09" -> "Sep 2025" */
export function monthLabel(ym: string | null | undefined): string {
  if (!ym) return "–";
  const [y, m] = ym.split("-");
  const i = Number(m) - 1;
  return i >= 0 && i < 12 ? `${MONTHS[i]} ${y}` : ym;
}

/** "2025-09" -> "September 2025" */
export function monthLong(ym: string | null | undefined): string {
  if (!ym) return "–";
  const [y, m] = ym.split("-");
  const i = Number(m) - 1;
  return i >= 0 && i < 12 ? `${MONTHS_LONG[i]} ${y}` : ym;
}

/** "2025-09" -> "Sep '25" for axes. */
export function monthTick(ym: string): string {
  const [y, m] = ym.split("-");
  const i = Number(m) - 1;
  return i >= 0 && i < 12 ? `${MONTHS[i]} '${y.slice(2)}` : ym;
}

/** "2026-04-20" -> "Apr 20, 2026" */
export function dateLabel(iso: string | null | undefined): string {
  if (!iso) return "–";
  const [y, m, d] = iso.slice(0, 10).split("-");
  const i = Number(m) - 1;
  if (!(i >= 0 && i < 12) || !d) return iso;
  return `${MONTHS[i]} ${Number(d)}, ${y}`;
}

const PRODUCTS: Record<string, string> = {
  oil: "Oil",
  gas: "Gas",
  ngl: "NGL",
  condensate: "Condensate",
};

export function productLabel(p: string): string {
  return PRODUCTS[p] ?? "Other";
}

export function plural(n: number, one: string, many = `${one}s`): string {
  return `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;
}

/** Every month from first to last inclusive. */
export function monthRange(first: string, last: string): string[] {
  const out: string[] = [];
  let [y, m] = first.split("-").map(Number);
  const [ly, lm] = last.split("-").map(Number);
  let guard = 0;
  while ((y < ly || (y === ly && m <= lm)) && guard < 1200) {
    out.push(`${y}-${String(m).padStart(2, "0")}`);
    m += 1;
    if (m > 12) {
      m = 1;
      y += 1;
    }
    guard += 1;
  }
  return out;
}
