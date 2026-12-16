import { useMemo, useState } from "react";
import { api } from "../api";
import { LineChart } from "../chart/LineChart";
import { Sparkline } from "../chart/Sparkline";
import { StackedBars } from "../chart/StackedBars";
import {
  Card,
  ChartCard,
  Empty,
  Loading,
  PageHeader,
  SeverityBadge,
  StatTile,
} from "../components/ui";
import { useApp, useLoad } from "../context";
import {
  dateLabel,
  decimal,
  money,
  money0,
  moneyCompact,
  monthLabel,
  monthRange,
  num,
  pct,
  plural,
  productLabel,
} from "../format";
import type { WellSummary } from "../types";
import { SERIES } from "./Overview";

type SortKey = "name" | "operator" | "net" | "share" | "last" | "flags";

export function Wells() {
  const { go } = useApp();
  const { data, loading } = useLoad(() => api.listWells());
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<{ key: SortKey; dir: 1 | -1 }>({ key: "operator", dir: 1 });

  const rows = useMemo(() => {
    const q = query.toLowerCase();
    const list = (data ?? []).filter(
      (w) =>
        !q ||
        `${w.name} ${w.operator_name} ${w.property_no ?? ""} ${w.county ?? ""}`
          .toLowerCase()
          .includes(q),
    );
    const val = (w: WellSummary): string | number => {
      switch (sort.key) {
        case "name":
          return w.name;
        case "operator":
          return `${w.operator_name} ${w.name}`;
        case "net":
          return w.net;
        case "share":
          return w.deduction_share ?? -1;
        case "last":
          return w.last_month ?? "";
        case "flags":
          return w.open_flags;
      }
    };
    return [...list].sort((a, b) => {
      const va = val(a);
      const vb = val(b);
      return (
        (typeof va === "number" ? va - (vb as number) : va.localeCompare(vb as string)) * sort.dir
      );
    });
  }, [data, query, sort]);

  if (loading && !data) return <Loading />;
  const th = (key: SortKey, label: string, numeric = false) => (
    <th
      className={numeric ? "num" : ""}
      aria-sort={sort.key === key ? (sort.dir === 1 ? "ascending" : "descending") : "none"}
    >
      <button
        className="th-btn"
        onClick={() =>
          setSort((s) => ({ key, dir: s.key === key ? (-s.dir as 1 | -1) : numeric ? -1 : 1 }))
        }
      >
        {label}
        {sort.key === key ? (sort.dir === 1 ? " ↑" : " ↓") : ""}
      </button>
    </th>
  );

  return (
    <>
      <PageHeader
        title="Wells"
        subtitle={data ? `${plural(data.length, "well")} across your statements` : undefined}
        actions={
          <input
            type="search"
            placeholder="Search wells"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            aria-label="Search wells"
          />
        }
      />
      {!data?.length ? (
        <Empty title="No wells yet">
          Import statements and each well they pay on appears here.
        </Empty>
      ) : (
        <Card>
          <div className="table-scroll">
            <table className="data clickable">
              <thead>
                <tr>
                  {th("name", "Well")}
                  {th("operator", "Operator")}
                  <th>Products</th>
                  {th("last", "Months paid")}
                  <th className="num">Decimal</th>
                  {th("net", "Net paid", true)}
                  {th("share", "Deductions", true)}
                  <th>Net by month</th>
                  {th("flags", "Flags", true)}
                </tr>
              </thead>
              <tbody>
                {rows.map((w) => (
                  <tr
                    key={w.id}
                    tabIndex={0}
                    onClick={() => go({ view: "well", id: w.id })}
                    onKeyDown={(e) => e.key === "Enter" && go({ view: "well", id: w.id })}
                  >
                    <td>
                      <div className="strong">{w.name}</div>
                      <div className="muted small">
                        {[w.property_no && `#${w.property_no}`, w.county, w.state]
                          .filter(Boolean)
                          .join(" · ")}
                      </div>
                    </td>
                    <td>{w.operator_name}</td>
                    <td>{w.products.map(productLabel).join(", ")}</td>
                    <td>
                      {monthLabel(w.first_month)} – {monthLabel(w.last_month)}
                      <div className="muted small">{plural(w.months, "month")}</div>
                    </td>
                    <td className="num mono">{decimal(w.latest_decimal)}</td>
                    <td className="num">{money0(w.net)}</td>
                    <td className="num">{pct(w.deduction_share)}</td>
                    <td>
                      <Sparkline values={w.net_by_month} label={`Net by month for ${w.name}`} />
                    </td>
                    <td className="num">
                      {w.open_flags > 0 ? <span className="count-badge">{w.open_flags}</span> : "–"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </Card>
      )}
    </>
  );
}

export function WellDetailView({ id }: { id: number }) {
  const { go } = useApp();
  const { data, loading } = useLoad(() => api.wellDetail(id), [id]);
  if (loading && !data) return <Loading />;
  if (!data) return <Empty title="Well not found" />;
  const w = data.well;
  const months = w.first_month && w.last_month ? monthRange(w.first_month, w.last_month) : [];
  const byMonth = new Map(data.months.map((m) => [m.month, m]));
  const at = (m: string) => byMonth.get(m);
  const hasOil = data.months.some((m) => m.oil_volume > 0);
  const hasGas = data.months.some((m) => m.gas_volume > 0);
  const totalCharges = data.charges.reduce((a, c) => a + c.amount, 0);

  return (
    <>
      <PageHeader
        back={{ label: "Wells", onClick: () => go({ view: "wells" }) }}
        title={w.name}
        subtitle={[
          w.operator_name,
          w.property_no && `Property ${w.property_no}`,
          [w.county, w.state].filter(Boolean).join(", "),
          w.api_no && `API ${w.api_no}`,
        ]
          .filter(Boolean)
          .join(" · ")}
      />
      <div className="stats">
        <StatTile
          label="Net paid"
          value={money0(w.net)}
          hint={`${monthLabel(w.first_month)} – ${monthLabel(w.last_month)}`}
        />
        <StatTile label="Your gross" value={money0(w.gross)} hint={`${money0(w.taxes)} taxes`} />
        <StatTile
          label="Deductions take"
          value={pct(w.deduction_share)}
          hint={`${money0(w.deductions)} in all`}
        />
        <StatTile
          label="Decimal interest"
          value={<span className="mono">{decimal(w.latest_decimal)}</span>}
          hint="latest month"
        />
      </div>

      {data.flags.length > 0 && (
        <Card title="Flags on this well">
          <ul className="flag-mini">
            {data.flags.map((f) => (
              <li key={f.id}>
                <button className="row-btn" onClick={() => go({ view: "flags" })}>
                  <SeverityBadge severity={f.severity} />
                  <span className="flag-mini-title">{f.title}</span>
                  <span className="muted">{monthLabel(f.period)}</span>
                </button>
              </li>
            ))}
          </ul>
        </Card>
      )}

      <div className="grid-2">
        <ChartCard
          title="Where this well's gross went"
          chart={
            <StackedBars
              months={months}
              rows={months.map((m) => ({
                net: Math.max(0, at(m)?.net ?? 0),
                deductions: Math.max(0, at(m)?.deductions ?? 0),
                taxes: Math.max(0, at(m)?.taxes ?? 0),
              }))}
              keys={[
                { key: "net", name: "Paid to you", color: SERIES[0] },
                { key: "deductions", name: "Deductions", color: SERIES[1] },
                { key: "taxes", name: "Taxes", color: SERIES[2] },
              ]}
              yFormat={moneyCompact}
              totalLabel="Gross"
              height={230}
              ariaLabel={`Net, deductions and taxes by month for ${w.name}`}
            />
          }
          table={<MonthTable months={data.months} />}
        />
        <ChartCard
          title="Deductions as a share of gross"
          chart={
            <LineChart
              months={months}
              series={[
                {
                  id: "share",
                  name: "Deductions",
                  color: SERIES[1],
                  values: months.map((m) => at(m)?.deduction_share ?? null),
                },
              ]}
              yFormat={(v) => pct(v, 0)}
              valueFormat={(v) => pct(v)}
              height={230}
              ariaLabel={`Deduction share by month for ${w.name}`}
            />
          }
          table={<MonthTable months={data.months} />}
        />
        <ChartCard
          title="Decimal interest"
          subtitle="Your share of the well, as the operator paid it each month"
          chart={
            <LineChart
              months={months}
              series={[
                {
                  id: "dec",
                  name: "Decimal",
                  color: SERIES[0],
                  values: months.map((m) => at(m)?.decimal ?? null),
                },
              ]}
              yFormat={(v) => v.toFixed(v === 0 ? 0 : 4)}
              valueFormat={(v) => v.toFixed(8)}
              step
              height={230}
              ariaLabel={`Decimal interest by month for ${w.name}`}
            />
          }
          table={<MonthTable months={data.months} />}
        />
        {(hasOil || hasGas) && (
          <ChartCard
            title="Well volumes"
            subtitle="Whole-well sales volumes as printed on your statements"
            chart={
              <div className="small-multiples">
                {hasOil && (
                  <div>
                    <div className="sm-title">Oil (BBL)</div>
                    <LineChart
                      months={months}
                      series={[
                        {
                          id: "oil",
                          name: "Oil",
                          color: SERIES[0],
                          values: months.map((m) => at(m)?.oil_volume || null),
                        },
                      ]}
                      yFormat={(v) => num(v, 0)}
                      height={170}
                      endLabels={false}
                      ariaLabel="Oil volume by month"
                    />
                  </div>
                )}
                {hasGas && (
                  <div>
                    <div className="sm-title">Gas (MCF)</div>
                    <LineChart
                      months={months}
                      series={[
                        {
                          id: "gas",
                          name: "Gas",
                          color: SERIES[0],
                          values: months.map((m) => at(m)?.gas_volume || null),
                        },
                      ]}
                      yFormat={(v) => num(v, 0)}
                      height={170}
                      endLabels={false}
                      ariaLabel="Gas volume by month"
                    />
                  </div>
                )}
              </div>
            }
            table={<MonthTable months={data.months} volumes />}
          />
        )}
      </div>

      {data.charges.length > 0 && (
        <Card title="Taxes and deductions, all months">
          <table className="data compact">
            <thead>
              <tr>
                <th>Charge</th>
                <th>Kind</th>
                <th className="num">Amount</th>
                <th className="num">Share of charges</th>
              </tr>
            </thead>
            <tbody>
              {data.charges.map((c) => (
                <tr key={`${c.kind}-${c.category}`}>
                  <td>{c.label}</td>
                  <td className="muted">{c.kind === "tax" ? "Tax" : "Deduction"}</td>
                  <td className="num">{money(c.amount)}</td>
                  <td className="num">{pct(c.amount / (totalCharges || 1))}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </Card>
      )}

      <Card title="Ledger" subtitle="Every statement line for this well, newest production first">
        <div className="table-scroll">
          <table className="data clickable">
            <thead>
              <tr>
                <th>Month</th>
                <th>Product</th>
                <th>Check</th>
                <th className="num">Decimal</th>
                <th className="num">Volume</th>
                <th className="num">Price</th>
                <th className="num">Your gross</th>
                <th className="num">Taxes</th>
                <th className="num">Deductions</th>
                <th className="num">Net</th>
              </tr>
            </thead>
            <tbody>
              {data.rows.map((r) => (
                <tr
                  key={r.line_id}
                  tabIndex={0}
                  onClick={() => go({ view: "statement", id: r.statement_id })}
                >
                  <td>{monthLabel(r.month)}</td>
                  <td>
                    {productLabel(r.product)}
                    {r.interest_type !== "RI" && (
                      <span className="muted"> · {r.interest_type}</span>
                    )}
                  </td>
                  <td>
                    {r.check_no ?? "–"}
                    <div className="muted small">{dateLabel(r.check_date)}</div>
                  </td>
                  <td className="num mono">{decimal(r.decimal)}</td>
                  <td className="num">
                    {num(r.volume)} <span className="muted small">{r.unit}</span>
                  </td>
                  <td className="num">{r.price === null ? "–" : r.price.toFixed(2)}</td>
                  <td className="num">{money(r.owner_gross)}</td>
                  <td className="num">{money(r.taxes)}</td>
                  <td className="num">{money(r.deductions)}</td>
                  <td className="num strong">{money(r.net)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Card>
    </>
  );
}

function MonthTable({
  months,
  volumes = false,
}: {
  months: import("../types").WellMonth[];
  volumes?: boolean;
}) {
  return (
    <table className="data compact">
      <thead>
        <tr>
          <th>Month</th>
          {volumes ? (
            <>
              <th className="num">Oil BBL</th>
              <th className="num">Gas MCF</th>
              <th className="num">NGL GAL</th>
            </>
          ) : (
            <>
              <th className="num">Gross</th>
              <th className="num">Taxes</th>
              <th className="num">Deductions</th>
              <th className="num">Net</th>
              <th className="num">Share</th>
              <th className="num">Decimal</th>
            </>
          )}
        </tr>
      </thead>
      <tbody>
        {months.map((m) => (
          <tr key={m.month}>
            <td>{monthLabel(m.month)}</td>
            {volumes ? (
              <>
                <td className="num">{num(m.oil_volume)}</td>
                <td className="num">{num(m.gas_volume)}</td>
                <td className="num">{num(m.ngl_volume)}</td>
              </>
            ) : (
              <>
                <td className="num">{money(m.gross)}</td>
                <td className="num">{money(m.taxes)}</td>
                <td className="num">{money(m.deductions)}</td>
                <td className="num">{money(m.net)}</td>
                <td className="num">{pct(m.deduction_share)}</td>
                <td className="num mono">{decimal(m.decimal)}</td>
              </>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
