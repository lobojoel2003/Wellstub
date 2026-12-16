import { api } from "../api";
import { Card, Empty, Loading, PageHeader } from "../components/ui";
import { useLoad } from "../context";
import { money } from "../format";
import type { TaxYearRow } from "../types";

const BASIS: Record<string, string> = {
  gross: "matches gross royalties",
  after_deductions: "matches gross less deductions",
  net: "matches net paid",
};

function Result({ r }: { r: TaxYearRow }) {
  switch (r.status) {
    case "match":
      return <span className="pill status-ok">✓ {BASIS[r.matched_basis ?? "gross"]}</span>;
    case "mismatch":
      return <span className="pill status-bad">✕ off by {money(Math.abs(r.difference ?? 0))}</span>;
    case "no_form":
      return <span className="pill">No 1099 imported</span>;
    default:
      return <span className="pill">No statements for this year</span>;
  }
}

export function Taxes() {
  const { data, loading } = useLoad(() => api.taxYears());
  if (loading && !data) return <Loading />;
  const years = [...new Set((data ?? []).map((r) => r.tax_year))].sort((a, b) => b - a);
  return (
    <>
      <PageHeader
        title="1099 check"
        subtitle="Each operator's Form 1099-MISC (royalties, box 2) against the statements for checks dated in that year."
      />
      {!data?.length ? (
        <Empty title="Nothing to check yet">
          Import statements and the 1099-MISC forms your operators send in January.
        </Empty>
      ) : (
        years.map((y) => {
          const rows = data.filter((r) => r.tax_year === y);
          const reported = rows.reduce((a, r) => a + (r.reported ?? 0), 0);
          const gross = rows.reduce((a, r) => a + r.ledger_gross, 0);
          return (
            <Card
              key={y}
              title={String(y)}
              subtitle={`${
                rows.some((r) => r.reported !== null)
                  ? `${money(reported)} reported on 1099s`
                  : "No 1099s imported for this year yet"
              } · ${money(gross)} gross on statements`}
            >
              <div className="table-scroll">
                <table className="data">
                  <thead>
                    <tr>
                      <th>Payer</th>
                      <th className="num">1099 royalties</th>
                      <th className="num">Statements gross</th>
                      <th className="num">Less deductions</th>
                      <th className="num">Net paid</th>
                      <th className="num">Statements</th>
                      <th>Result</th>
                    </tr>
                  </thead>
                  <tbody>
                    {rows.map((r) => (
                      <tr
                        key={`${r.operator_id}-${r.tax_year}`}
                        className={r.status === "mismatch" ? "row-bad" : ""}
                      >
                        <td>
                          {r.operator_name}
                          {r.federal_withheld ? (
                            <div className="muted small">
                              {money(r.federal_withheld)} federal tax withheld
                            </div>
                          ) : null}
                        </td>
                        <td className="num strong">{money(r.reported)}</td>
                        <td className="num">{money(r.ledger_gross)}</td>
                        <td className="num">{money(r.ledger_gross - r.ledger_deductions)}</td>
                        <td className="num">{money(r.ledger_net)}</td>
                        <td className="num">{r.statements}</td>
                        <td>
                          <Result r={r} />
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </Card>
          );
        })
      )}
      <p className="muted small footnote">
        Operators report royalties on a cash basis: a 1099 covers checks dated in the tax year, not
        production months. Some report gross royalties, others gross less deductions; Wellstub
        accepts either. A difference often means a statement is missing from your import.
      </p>
    </>
  );
}
