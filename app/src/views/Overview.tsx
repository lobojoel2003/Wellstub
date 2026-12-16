import { api } from "../api";
import { LineChart, type LineSeries } from "../chart/LineChart";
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
  money,
  money0,
  moneyCompact,
  monthLabel,
  monthRange,
  pct,
  plural,
  points,
} from "../format";
import { useImporter } from "../importer";
import type { Overview } from "../types";

export const SERIES = Array.from({ length: 8 }, (_, i) => `var(--series-${i + 1})`);

export function OverviewView() {
  const { data, loading } = useLoad(() => api.overview());
  if (loading && !data) return <Loading />;
  if (!data) return null;
  if (!data.has_data) return <Welcome />;
  return <Dashboard ov={data} />;
}

function Welcome() {
  const { chooseFiles, chooseFolder, importSamples, busy } = useImporter();
  const { info } = useApp();
  return (
    <div className="welcome">
      <img src="/icon.svg" alt="" width={72} height={72} />
      <h1>Read your royalty statements. Catch what changed.</h1>
      <p className="lead">
        Drop in the PDF, CSV or Excel statements your operators send. Wellstub turns every
        operator&apos;s format into one ledger per well per month, charts how much deductions take,
        and flags decimal changes, missing months, short checks and 1099s that don&apos;t add up,
        each with a plain question to send the operator.
      </p>
      <div className="welcome-actions">
        <button className="btn primary big" disabled={busy} onClick={() => void chooseFiles()}>
          Choose statement files
        </button>
        <button className="btn big" disabled={busy} onClick={() => void chooseFolder()}>
          Import a folder
        </button>
        {info?.samples_available && (
          <button className="btn ghost big" disabled={busy} onClick={() => void importSamples()}>
            Try it with sample statements
          </button>
        )}
      </div>
      <p className="muted small">
        Or drag files anywhere onto this window. Nothing leaves your computer: Wellstub has no
        network access and keeps its data in one file you control.
      </p>
      <ol className="steps">
        <li>
          <b>Import</b> statements from each operator, plus 1099s and a bank export if you have
          them.
        </li>
        <li>
          <b>Review</b> the flags. Each one says what changed and what it costs you.
        </li>
        <li>
          <b>Ask</b> the operator with the question Wellstub writes, and track the answer.
        </li>
      </ol>
    </div>
  );
}

function Dashboard({ ov }: { ov: Overview }) {
  const { go, settings } = useApp();
  const months =
    ov.first_month && ov.latest_month ? monthRange(ov.first_month, ov.latest_month) : [];
  const t = ov.trailing;
  const p = ov.prior;
  const netDelta = p.net > 0 ? (t.net - p.net) / p.net : null;
  const shareDelta =
    t.deduction_share !== null && p.deduction_share !== null
      ? t.deduction_share - p.deduction_share
      : null;
  const fc = ov.flag_counts;

  const series: LineSeries[] = ov.operators.map((o, i) => {
    const byMonth = new Map(o.points.map((pt) => [pt.month, pt.share]));
    return {
      id: String(o.operator_id),
      name: o.name,
      color: SERIES[i % SERIES.length],
      values: months.map((m) => byMonth.get(m) ?? null),
    };
  });
  const byMonth = new Map(ov.monthly.map((m) => [m.month, m]));
  const rows = months.map((m) => {
    const r = byMonth.get(m);
    return {
      net: Math.max(0, r?.net ?? 0),
      deductions: Math.max(0, r?.deductions ?? 0),
      taxes: Math.max(0, r?.taxes ?? 0),
    };
  });
  const alert = (settings?.deduction_alert_share ?? 30) / 100;

  return (
    <>
      <PageHeader
        title="Overview"
        subtitle={`Production ${monthLabel(ov.first_month)} to ${monthLabel(ov.latest_month)} · ${plural(
          ov.counts.operators,
          "operator",
        )} · ${plural(ov.counts.wells, "well")} · ${plural(ov.counts.statements, "statement")}`}
      />
      <div className="stats">
        <StatTile
          label="Net paid, last 12 months"
          value={money0(t.net)}
          delta={
            netDelta === null
              ? undefined
              : `${netDelta >= 0 ? "+" : ""}${pct(netDelta)} vs prior year`
          }
          deltaTone={netDelta === null ? "neutral" : netDelta >= 0 ? "good" : "bad"}
          direction={netDelta === null ? undefined : netDelta >= 0 ? "up" : "down"}
        />
        <StatTile
          label="Gross value, last 12 months"
          value={money0(t.gross)}
          hint={`${money0(t.taxes)} taxes · ${money0(t.deductions)} deductions`}
        />
        <StatTile
          label="Deductions take"
          value={pct(t.deduction_share)}
          delta={shareDelta === null ? undefined : `${points(shareDelta)} vs prior year`}
          deltaTone={shareDelta === null ? "neutral" : shareDelta > 0.005 ? "bad" : "good"}
          direction={shareDelta === null ? undefined : shareDelta >= 0 ? "up" : "down"}
          hint="of gross, last 12 months"
        />
        <StatTile
          label="Open flags"
          value={fc.open + fc.asked}
          hint={
            <span className="sev-counts">
              <span className="sev-dot sev-high" /> {fc.high} high
              <span className="sev-dot sev-medium" /> {fc.medium} medium
              <span className="sev-dot sev-low" /> {fc.low} low
            </span>
          }
        />
      </div>

      <div className="grid-2">
        <ChartCard
          title="Deductions as a share of gross"
          subtitle="Post-production deductions divided by your gross, by production month"
          chart={
            <LineChart
              months={months}
              series={series}
              yFormat={(v) => pct(v, 0)}
              valueFormat={(v) => pct(v)}
              reference={{ value: alert, label: `Alert level ${pct(alert, 0)}` }}
              ariaLabel="Line chart of each operator's deductions as a share of gross by month"
            />
          }
          table={
            <table className="data">
              <thead>
                <tr>
                  <th>Month</th>
                  {series.map((s) => (
                    <th key={s.id} className="num">
                      {s.name}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {months.map((m, i) => (
                  <tr key={m}>
                    <td>{monthLabel(m)}</td>
                    {series.map((s) => (
                      <td key={s.id} className="num">
                        {s.values[i] === null ? "–" : pct(s.values[i])}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          }
        />
        <ChartCard
          title="Where your gross went"
          subtitle="Your share of each month's sales: what you were paid, and what was taken out"
          chart={
            <StackedBars
              months={months}
              rows={rows}
              keys={[
                { key: "net", name: "Paid to you", color: SERIES[0] },
                { key: "deductions", name: "Deductions", color: SERIES[1] },
                { key: "taxes", name: "Taxes", color: SERIES[2] },
              ]}
              yFormat={moneyCompact}
              totalLabel="Gross"
              ariaLabel="Stacked column chart of net, deductions and taxes by month"
            />
          }
          table={
            <table className="data">
              <thead>
                <tr>
                  <th>Month</th>
                  <th className="num">Gross</th>
                  <th className="num">Taxes</th>
                  <th className="num">Deductions</th>
                  <th className="num">Net</th>
                </tr>
              </thead>
              <tbody>
                {ov.monthly.map((m) => (
                  <tr key={m.month}>
                    <td>{monthLabel(m.month)}</td>
                    <td className="num">{money(m.gross)}</td>
                    <td className="num">{money(m.taxes)}</td>
                    <td className="num">{money(m.deductions)}</td>
                    <td className="num">{money(m.net)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          }
        />
      </div>

      <div className="grid-2-1">
        <Card
          title="Needs your attention"
          actions={
            <button className="link" onClick={() => go({ view: "flags" })}>
              All flags →
            </button>
          }
        >
          {ov.top_flags.length === 0 ? (
            <Empty title="Nothing open">Every flag has been asked, resolved or dismissed.</Empty>
          ) : (
            <ul className="flag-mini">
              {ov.top_flags.map((f) => (
                <li key={f.id}>
                  <button className="row-btn" onClick={() => go({ view: "flags" })}>
                    <SeverityBadge severity={f.severity} />
                    <span className="flag-mini-title">{f.title}</span>
                    <span className="muted">{f.operator_name}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </Card>
        <Card title="Operators">
          <table className="data compact">
            <thead>
              <tr>
                <th>Operator</th>
                <th className="num">Net paid</th>
                <th className="num">Latest deductions</th>
              </tr>
            </thead>
            <tbody>
              {ov.operators.map((o, i) => (
                <tr key={o.operator_id}>
                  <td>
                    <span className="key-dot" style={{ background: SERIES[i % SERIES.length] }} />
                    {o.name}
                  </td>
                  <td className="num">{money0(o.net)}</td>
                  <td className="num">{pct(o.latest_share)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </Card>
      </div>
    </>
  );
}
