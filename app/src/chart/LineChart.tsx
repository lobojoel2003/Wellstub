import { useMemo, useState, type KeyboardEvent, type MouseEvent } from "react";
import { monthLabel, monthTick } from "../format";
import { labelEvery, linear, niceTicks, showTick } from "./scale";
import { useWidth } from "./useWidth";

export interface LineSeries {
  id: string;
  name: string;
  /** A CSS color, normally var(--series-n). */
  color: string;
  /** One value per month in `months`; null where there is no data. */
  values: (number | null)[];
}

interface Props {
  months: string[];
  series: LineSeries[];
  height?: number;
  yFormat: (v: number) => string;
  /** Tooltip value format; defaults to yFormat. */
  valueFormat?: (v: number) => string;
  reference?: { value: number; label: string };
  /** Draw steps instead of slopes (values that change in jumps, like a decimal). */
  step?: boolean;
  /** Name and value at the end of each line (when they fit). Off for small multiples. */
  endLabels?: boolean;
  ariaLabel: string;
}

const M = { top: 14, bottom: 30, left: 56 };

export function LineChart({
  months,
  series,
  height = 260,
  yFormat,
  valueFormat,
  reference,
  step = false,
  endLabels: endLabelsWanted = true,
  ariaLabel,
}: Props) {
  const [ref, width] = useWidth<HTMLDivElement>();
  const [hover, setHover] = useState<number | null>(null);
  const fmt = valueFormat ?? yFormat;

  // End labels ride the lines only when there are few series and their ends sit apart.
  const lastValues = series.map((s) => {
    for (let i = s.values.length - 1; i >= 0; i--) {
      const v = s.values[i];
      if (v !== null) return { i, v };
    }
    return null;
  });
  const max = Math.max(
    reference?.value ?? 0,
    ...series.flatMap((s) => s.values.filter((v): v is number => v !== null)),
  );
  const ticks = niceTicks(max > 0 ? max : 1, 4);
  const top = ticks[ticks.length - 1];
  const innerH = height - M.top - M.bottom;
  const y = linear([0, top], [M.top + innerH, M.top]);

  const wantEndLabels = endLabelsWanted && series.length <= 4;
  const endYs = lastValues.map((lv) => (lv ? y(lv.v) : null));
  const sorted = endYs.filter((v): v is number => v !== null).sort((a, b) => a - b);
  const apart = sorted.every((v, i) => i === 0 || v - sorted[i - 1] >= 14);
  const endLabels = wantEndLabels && apart;
  // Room for the longest "name value" end label, roughly 6.6px a character at 11.5px.
  const labelChars = Math.max(
    0,
    ...series.map((s, k) => {
      const lv = lastValues[k];
      return lv ? Math.min(16, s.name.length) + fmt(lv.v).length + 1 : 0;
    }),
  );
  const right = endLabels ? Math.min(200, Math.max(60, labelChars * 6.6 + 24)) : 16;
  const innerW = Math.max(40, width - M.left - right);
  const x = linear([0, Math.max(1, months.length - 1)], [M.left, M.left + innerW]);
  const every = labelEvery(months.length, innerW);

  const paths = useMemo(
    () =>
      series.map((s) => {
        let d = "";
        let pen = false;
        s.values.forEach((v, i) => {
          if (v === null) {
            pen = false;
            return;
          }
          const px = x(i);
          const py = y(v);
          if (!pen) {
            d += `M${px.toFixed(1)},${py.toFixed(1)}`;
            pen = true;
          } else if (step) {
            d += `H${px.toFixed(1)}V${py.toFixed(1)}`;
          } else {
            d += `L${px.toFixed(1)},${py.toFixed(1)}`;
          }
        });
        return d;
      }),
    [series, x, y, step],
  );

  const onMove = (e: MouseEvent<SVGRectElement>) => {
    const box = (e.currentTarget.ownerSVGElement as SVGSVGElement).getBoundingClientRect();
    const px = e.clientX - box.left;
    const i = Math.round(x.invert(px));
    setHover(Math.min(months.length - 1, Math.max(0, i)));
  };
  const onKey = (e: KeyboardEvent<SVGSVGElement>) => {
    if (e.key === "ArrowRight") setHover((h) => Math.min(months.length - 1, (h ?? -1) + 1));
    else if (e.key === "ArrowLeft") setHover((h) => Math.max(0, (h ?? months.length) - 1));
    else if (e.key === "Escape") setHover(null);
  };

  if (months.length === 0) return <div className="chart-empty">No data yet.</div>;

  const tipLeft = hover !== null ? x(hover) : 0;
  const tipOnLeft = hover !== null && tipLeft > width * 0.6;

  return (
    <div className="chart" ref={ref}>
      {series.length > 1 && (
        <ul className="legend" aria-hidden="true">
          {series.map((s) => (
            <li key={s.id}>
              <span className="key-line" style={{ background: s.color }} />
              {s.name}
            </li>
          ))}
        </ul>
      )}
      <svg
        width={width}
        height={height}
        role="img"
        aria-label={ariaLabel}
        tabIndex={0}
        onKeyDown={onKey}
        onBlur={() => setHover(null)}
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
        {months.map((m, i) =>
          showTick(i, months.length, every) ? (
            <text key={m} x={x(i)} y={height - 8} textAnchor="middle" className="tick">
              {monthTick(m)}
            </text>
          ) : null,
        )}
        {reference && (
          <g>
            <line
              x1={M.left}
              x2={M.left + innerW}
              y1={y(reference.value)}
              y2={y(reference.value)}
              className="ref-line"
            />
            <text
              x={M.left + innerW}
              y={y(reference.value) - 6}
              textAnchor="end"
              className="ref-label"
            >
              {reference.label}
            </text>
          </g>
        )}
        {series.map((s, k) => (
          <path key={s.id} d={paths[k]} fill="none" stroke={s.color} className="series-line" />
        ))}
        {series.map((s, k) => {
          const lv = lastValues[k];
          if (!lv) return null;
          return (
            <g key={s.id}>
              <circle cx={x(lv.i)} cy={y(lv.v)} r={4} fill={s.color} className="dot" />
              {endLabels && (
                <text x={x(lv.i) + 10} y={y(lv.v) + 4} className="end-label">
                  <tspan className="end-name">{truncate(s.name, 16)}</tspan>
                  <tspan dx={6}>{fmt(lv.v)}</tspan>
                </text>
              )}
            </g>
          );
        })}
        {hover !== null && (
          <g pointerEvents="none">
            <line
              x1={x(hover)}
              x2={x(hover)}
              y1={M.top}
              y2={M.top + innerH}
              className="crosshair"
            />
            {series.map((s) => {
              const v = s.values[hover];
              return v === null || v === undefined ? null : (
                <circle key={s.id} cx={x(hover)} cy={y(v)} r={4.5} fill={s.color} className="dot" />
              );
            })}
          </g>
        )}
        <rect
          x={M.left - 8}
          y={M.top}
          width={innerW + 16}
          height={innerH}
          fill="transparent"
          onMouseMove={onMove}
          onMouseLeave={() => setHover(null)}
        />
      </svg>
      {hover !== null && (
        <div
          className="tooltip"
          role="status"
          style={{
            left: tipOnLeft ? undefined : tipLeft + 14,
            right: tipOnLeft ? width - tipLeft + 14 : undefined,
            top: M.top + (series.length > 1 ? 30 : 0),
          }}
        >
          <div className="tooltip-title">{monthLabel(months[hover])}</div>
          {series.map((s) => (
            <div key={s.id} className="tooltip-row">
              <span className="key-dot" style={{ background: s.color }} />
              <span className="tooltip-name">{s.name}</span>
              <span className="tooltip-value">
                {s.values[hover] === null || s.values[hover] === undefined
                  ? "–"
                  : fmt(s.values[hover] as number)}
              </span>
            </div>
          ))}
          {reference && (
            <div className="tooltip-row muted">
              <span className="key-ref" />
              <span className="tooltip-name">{reference.label}</span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function truncate(s: string, n: number) {
  return s.length > n ? `${s.slice(0, n - 1)}…` : s;
}
