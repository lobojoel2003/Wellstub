import { useState } from "react";
import { money, monthLabel, monthTick } from "../format";
import { labelEvery, linear, niceTicks, showTick } from "./scale";
import { useWidth } from "./useWidth";

export interface StackKey {
  key: string;
  name: string;
  color: string;
}

interface Props {
  months: string[];
  /** One row per month; values for each key (non-negative). */
  rows: Record<string, number>[];
  keys: StackKey[];
  height?: number;
  yFormat: (v: number) => string;
  totalLabel?: string;
  ariaLabel: string;
}

const M = { top: 14, bottom: 30, left: 56, right: 16 };
const GAP = 2;
const RADIUS = 4;

/** Rounded-top rectangle: 4px data end, square at the baseline. */
function topRounded(x: number, y: number, w: number, h: number, r: number) {
  const rr = Math.min(r, h, w / 2);
  return `M${x},${y + h}V${y + rr}Q${x},${y} ${x + rr},${y}H${x + w - rr}Q${x + w},${y} ${x + w},${y + rr}V${y + h}Z`;
}

export function StackedBars({
  months,
  rows,
  keys,
  height = 260,
  yFormat,
  totalLabel = "Total",
  ariaLabel,
}: Props) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useState<number | null>(null);
  if (months.length === 0) return <div className="chart-empty">No data yet.</div>;

  const totals = rows.map((r) => keys.reduce((a, k) => a + Math.max(0, r[k.key] ?? 0), 0));
  const ticks = niceTicks(Math.max(1, ...totals), 4);
  const top = ticks[ticks.length - 1];
  const innerW = Math.max(40, width - M.left - M.right);
  const innerH = height - M.top - M.bottom;
  const band = innerW / months.length;
  const barW = Math.max(3, Math.min(24, band * 0.62));
  const y = linear([0, top], [M.top + innerH, M.top]);
  const every = labelEvery(months.length, innerW);

  const tipX = hover !== null ? M.left + band * hover + band / 2 : 0;
  const tipOnLeft = hover !== null && tipX > width * 0.6;

  return (
    <div className="chart" ref={ref}>
      <ul className="legend" aria-hidden="true">
        {keys.map((k) => (
          <li key={k.key}>
            <span className="key-swatch" style={{ background: k.color }} />
            {k.name}
          </li>
        ))}
      </ul>
      <svg
        width={width}
        height={height}
        role="img"
        aria-label={ariaLabel}
        onMouseLeave={() => setHover(null)}
      >
        {ticks.map((t) => (
          <g key={t}>
            <line
              x1={M.left}
              x2={M.left + innerW}
              y1={y(t)}
              y2={y(t)}
              className={t === 0 ? "axis-base" : "grid"}
            />
            <text x={M.left - 8} y={y(t) + 4} textAnchor="end" className="tick">
              {yFormat(t)}
            </text>
          </g>
        ))}
        {months.map((m, i) => {
          const cx = M.left + band * i + band / 2;
          const x0 = cx - barW / 2;
          let base = y(0);
          const visible = keys.filter((k) => (rows[i][k.key] ?? 0) > 0);
          const segs = visible.map((k, j) => {
            const v = rows[i][k.key] ?? 0;
            const h = y(0) - y(v);
            const isTop = j === visible.length - 1;
            const gap = j === 0 ? 0 : GAP;
            const segH = Math.max(0, h - gap);
            const yTop = base - gap - segH;
            base = yTop;
            return isTop ? (
              <path
                key={k.key}
                d={topRounded(x0, yTop, barW, segH, RADIUS)}
                fill={k.color}
                opacity={hover === null || hover === i ? 1 : 0.45}
              />
            ) : (
              <rect
                key={k.key}
                x={x0}
                y={yTop}
                width={barW}
                height={segH}
                fill={k.color}
                opacity={hover === null || hover === i ? 1 : 0.45}
              />
            );
          });
          return (
            <g key={m}>
              {segs}
              {showTick(i, months.length, every) ? (
                <text x={cx} y={height - 8} textAnchor="middle" className="tick">
                  {monthTick(m)}
                </text>
              ) : null}
              <rect
                x={M.left + band * i}
                y={M.top}
                width={band}
                height={innerH}
                fill="transparent"
                onMouseEnter={() => setHover(i)}
              />
            </g>
          );
        })}
      </svg>
      {hover !== null && (
        <div
          className="tooltip"
          role="status"
          style={{
            left: tipOnLeft ? undefined : tipX + barW,
            right: tipOnLeft ? width - tipX + barW : undefined,
            top: M.top + 30,
          }}
        >
          <div className="tooltip-title">{monthLabel(months[hover])}</div>
          {[...keys].reverse().map((k) => (
            <div key={k.key} className="tooltip-row">
              <span className="key-swatch" style={{ background: k.color }} />
              <span className="tooltip-name">{k.name}</span>
              <span className="tooltip-value">{money(rows[hover][k.key] ?? 0)}</span>
            </div>
          ))}
          <div className="tooltip-row tooltip-total">
            <span className="tooltip-name">{totalLabel}</span>
            <span className="tooltip-value">{money(totals[hover])}</span>
          </div>
        </div>
      )}
    </div>
  );
}
