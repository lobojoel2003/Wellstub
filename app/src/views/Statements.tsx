import { Fragment, useMemo, useState } from "react";
import { api } from "../api";
import { Card, Empty, Loading, PageHeader, SeverityBadge, StatTile } from "../components/ui";
import { useApp, useLoad } from "../context";
import { dateLabel, decimal, money, monthLabel, num, pct, plural, productLabel } from "../format";
import type { StatementSummary } from "../types";

function CheckStatus({ s }: { s: StatementSummary }) {
  if (s.difference !== null && Math.abs(s.difference) > 0.05) {
    return (
      <span className="pill status-bad" title="The printed check amount differs from its lines">
        ✕ {money(Math.abs(s.difference))} {s.difference > 0 ? "short" : "over"}
      </span>
    );
  }
  if (
    s.deposit_amount !== null &&
    s.check_amount !== null &&
    Math.abs(s.deposit_amount - s.check_amount) > 0.05
  ) {
    return <span className="pill status-bad">✕ deposit differs</span>;
  }
  if (s.check_amount === null) return <span className="pill">No amount printed</span>;
  return <span className="pill status-ok">✓ adds up</span>;
}

export function Statements() {
  const { go } = useApp();
  const { data, loading } = useLoad(() => api.listStatements());
  const [operator, setOperator] = useState("all");
  const [year, setYear] = useState("all");
  const [problemsOnly, setProblemsOnly] = useState(false);

  const operators = useMemo(
    () => [...new Map((data ?? []).map((s) => [s.operator_id, s.operator_name])).entries()],
    [data],
  );
  const years = useMemo(
    () =>
      [...new Set((data ?? []).map((s) => s.check_date?.slice(0, 4)).filter(Boolean))]
        .sort()
        .reverse() as string[],
    [data],
  );
  const rows = (data ?? []).filter(
    (s) =>
      (operator === "all" || String(s.operator_id) === operator) &&
      (year === "all" || s.check_date?.startsWith(year)) &&
      (!problemsOnly || s.open_flags > 0),
  );
  const total = rows.reduce((a, s) => a + (s.check_amount ?? s.lines_total), 0);

  if (loading && !data) return <Loading />;
  return (
    <>
      <PageHeader
        title="Statements"
        subtitle={
          data ? `${plural(rows.length, "statement")} · ${money(total)} in checks` : undefined
        }
      />
      {!data?.length ? (
        <Empty title="No statements yet">Import the check stubs your operators send.</Empty>
      ) : (
        <>
          <div className="filters">
            <select
              value={operator}
              onChange={(e) => setOperator(e.target.value)}
              aria-label="Operator"
            >
              <option value="all">All operators</option>
              {operators.map(([id, name]) => (
                <option key={id} value={String(id)}>
                  {name}
                </option>
              ))}
            </select>
            <select value={year} onChange={(e) => setYear(e.target.value)} aria-label="Year">
              <option value="all">All years</option>
              {years.map((y) => (
                <option key={y} value={y}>
                  {y}
                </option>
              ))}
            </select>
            <label className="check">
              <input
                type="checkbox"
                checked={problemsOnly}
                onChange={(e) => setProblemsOnly(e.target.checked)}
              />
              Only statements with open flags
            </label>
          </div>
          <Card>
            <div className="table-scroll">
              <table className="data clickable">
                <thead>
                  <tr>
                    <th>Check date</th>
                    <th>Operator</th>
                    <th>Check</th>
                    <th>Production</th>
                    <th className="num">Check amount</th>
                    <th className="num">Lines total</th>
                    <th className="num">Deductions</th>
                    <th>Deposit</th>
                    <th>Check</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((s) => (
                    <tr
                      key={s.id}
                      tabIndex={0}
                      onClick={() => go({ view: "statement", id: s.id })}
                      onKeyDown={(e) => e.key === "Enter" && go({ view: "statement", id: s.id })}
                    >
                      <td>{dateLabel(s.check_date)}</td>
                      <td>{s.operator_name}</td>
                      <td className="mono">{s.check_no ?? "–"}</td>
                      <td>
                        {s.first_month === s.last_month
                          ? monthLabel(s.first_month)
                          : `${monthLabel(s.first_month)} – ${monthLabel(s.last_month)}`}
                        <div className="muted small">
                          {plural(s.well_count, "well")} · {plural(s.line_count, "line")}
                        </div>
                      </td>
                      <td className="num strong">{money(s.check_amount)}</td>
                      <td className="num">{money(s.lines_total)}</td>
                      <td className="num">{pct(s.gross > 0 ? s.deductions / s.gross : null)}</td>
                      <td>
                        {s.deposit_amount !== null ? (
                          <>
                            {money(s.deposit_amount)}
                            <div className="muted small">{dateLabel(s.deposit_date)}</div>
                          </>
                        ) : (
                          <span className="muted">–</span>
                        )}
                      </td>
                      <td>
                        <CheckStatus s={s} />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Card>
        </>
      )}
    </>
  );
}

export function StatementDetailView({ id }: { id: number }) {
  const { go } = useApp();
  const { data, loading } = useLoad(() => api.statementDetail(id), [id]);
  const [open, setOpen] = useState<Set<number>>(new Set());
  if (loading && !data) return <Loading />;
  if (!data) return <Empty title="Statement not found" />;
  const s = data.summary;
  const toggle = (lineId: number) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (next.has(lineId)) next.delete(lineId);
      else next.add(lineId);
      return next;
    });

  return (
    <>
      <PageHeader
        back={{ label: "Statements", onClick: () => go({ view: "statements" }) }}
        title={`${s.operator_name}${s.check_no ? ` · check ${s.check_no}` : ""}`}
        subtitle={[
          s.check_date && `Dated ${dateLabel(s.check_date)}`,
          s.owner_name,
          s.owner_no && `Owner ${s.owner_no}`,
          `from ${s.source_file}`,
        ]
          .filter(Boolean)
          .join(" · ")}
      />
      <div className="stats">
        <StatTile
          label="Check amount"
          value={money(s.check_amount)}
          hint={s.check_amount === null ? "not printed" : undefined}
        />
        <StatTile
          label="Lines add up to"
          value={money(s.lines_total)}
          delta={
            s.difference !== null && Math.abs(s.difference) > 0.05
              ? `${money(Math.abs(s.difference))} difference`
              : undefined
          }
          deltaTone="bad"
          hint={
            s.difference !== null && Math.abs(s.difference) <= 0.05
              ? "matches the check"
              : undefined
          }
        />
        <StatTile
          label="Deductions take"
          value={pct(s.gross > 0 ? s.deductions / s.gross : null)}
          hint={`${money(s.deductions)} of ${money(s.gross)}`}
        />
        <StatTile
          label="Deposit"
          value={money(s.deposit_amount)}
          hint={s.deposit_date ? `received ${dateLabel(s.deposit_date)}` : "no bank record matched"}
        />
      </div>
      {data.flags.length > 0 && (
        <Card title="Flags on this statement">
          <ul className="flag-mini">
            {data.flags.map((f) => (
              <li key={f.id}>
                <button className="row-btn" onClick={() => go({ view: "flags" })}>
                  <SeverityBadge severity={f.severity} />
                  <span className="flag-mini-title">{f.title}</span>
                </button>
              </li>
            ))}
          </ul>
        </Card>
      )}
      <Card
        title="Lines"
        subtitle={`Read by ${s.parser_name}. Select a line to see its taxes and deductions.`}
      >
        <div className="table-scroll">
          <table className="data clickable">
            <thead>
              <tr>
                <th>Well</th>
                <th>Month</th>
                <th>Product</th>
                <th className="num">Decimal</th>
                <th className="num">Volume</th>
                <th className="num">Price</th>
                <th className="num">Well value</th>
                <th className="num">Your gross</th>
                <th className="num">Taxes</th>
                <th className="num">Deductions</th>
                <th className="num">Net</th>
              </tr>
            </thead>
            <tbody>
              {data.lines.map((l) => (
                <Fragment key={l.id}>
                  <tr
                    tabIndex={0}
                    onClick={() => toggle(l.id)}
                    onKeyDown={(e) => e.key === "Enter" && toggle(l.id)}
                    aria-expanded={open.has(l.id)}
                  >
                    <td>
                      <button
                        className="link"
                        onClick={(e) => {
                          e.stopPropagation();
                          go({ view: "well", id: l.well_id });
                        }}
                      >
                        {l.well_name}
                      </button>
                      {l.property_no && <div className="muted small">#{l.property_no}</div>}
                    </td>
                    <td>{monthLabel(l.month)}</td>
                    <td>
                      {productLabel(l.product)}
                      {l.interest_type !== "RI" && (
                        <span className="muted"> · {l.interest_type}</span>
                      )}
                    </td>
                    <td className="num mono">{decimal(l.decimal)}</td>
                    <td className="num">
                      {num(l.volume)} <span className="muted small">{l.unit}</span>
                    </td>
                    <td className="num">{l.price === null ? "–" : l.price.toFixed(4)}</td>
                    <td className="num">{money(l.gross_value)}</td>
                    <td className="num">{money(l.owner_gross)}</td>
                    <td className="num">{money(l.taxes)}</td>
                    <td className="num">{money(l.deductions)}</td>
                    <td className="num strong">{money(l.net)}</td>
                  </tr>
                  {open.has(l.id) && (
                    <tr className="sub-row">
                      <td colSpan={11}>
                        {l.charges.length === 0 ? (
                          <span className="muted">
                            The statement does not itemize this line&apos;s taxes and deductions.
                          </span>
                        ) : (
                          <div className="chips">
                            {l.charges.map((c, i) => (
                              <span key={i} className={`chip ${c.kind}`}>
                                <span className="chip-k">{c.label}</span> {money(c.amount)}
                              </span>
                            ))}
                          </div>
                        )}
                        {l.page && (
                          <span className="muted small"> Page {l.page} of the statement.</span>
                        )}
                      </td>
                    </tr>
                  )}
                </Fragment>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <td colSpan={7}>Total</td>
                <td className="num">{money(s.gross)}</td>
                <td className="num">{money(s.taxes)}</td>
                <td className="num">{money(s.deductions)}</td>
                <td className="num strong">{money(s.lines_total)}</td>
              </tr>
            </tfoot>
          </table>
        </div>
      </Card>
    </>
  );
}
