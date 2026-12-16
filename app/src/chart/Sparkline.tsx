import { linear } from "./scale";

/** A 12-point-or-more trend line in the de-emphasis color with the latest point in the accent. */
export function Sparkline({
  values,
  width = 96,
  height = 26,
  label,
}: {
  values: number[];
  width?: number;
  height?: number;
  label: string;
}) {
  if (values.length < 2) return <span className="muted">–</span>;
  const max = Math.max(...values, 0);
  const min = Math.min(...values, 0);
  const x = linear([0, values.length - 1], [2, width - 4]);
  const y = linear([min, max || 1], [height - 3, 3]);
  const d = values.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`).join("");
  const last = values.length - 1;
  return (
    <svg width={width} height={height} role="img" aria-label={label} className="sparkline">
      <path d={d} fill="none" className="spark-line" />
      <circle cx={x(last)} cy={y(values[last])} r={2.5} className="spark-dot" />
    </svg>
  );
}
