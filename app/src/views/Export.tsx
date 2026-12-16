import { ask, open, save } from "@tauri-apps/plugin-dialog";
import { useState, type ReactNode } from "react";
import { api, errorMessage } from "../api";
import { Card, PageHeader } from "../components/ui";
import { useApp, useLoad } from "../context";

const today = () => new Date().toISOString().slice(0, 10);

function ExportItem({
  title,
  children,
  button,
  onRun,
}: {
  title: string;
  children: ReactNode;
  button: string;
  onRun: () => Promise<void>;
}) {
  const [busy, setBusy] = useState(false);
  return (
    <Card className="export-item">
      <h2>{title}</h2>
      <p className="muted">{children}</p>
      <button
        className="btn"
        disabled={busy}
        onClick={async () => {
          setBusy(true);
          try {
            await onRun();
          } finally {
            setBusy(false);
          }
        }}
      >
        {busy ? "Saving…" : button}
      </button>
    </Card>
  );
}

export function ExportView() {
  const { toast, refresh } = useApp();
  const operators = useLoad(() => api.listOperators());
  const [opId, setOpId] = useState<number | null>(null);

  const saveAs = async (
    defaultPath: string,
    name: string,
    ext: string,
    run: (path: string) => Promise<unknown>,
    done: string,
  ) => {
    const path = await save({ defaultPath, filters: [{ name, extensions: [ext] }] });
    if (!path) return;
    try {
      await run(path);
      toast(done, "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };

  const ops = operators.data ?? [];
  const chosen = opId ?? ops[0]?.id ?? null;

  return (
    <>
      <PageHeader
        title="Export"
        subtitle="Files for your accountant, attorney or your own records. Everything is written only where you choose."
      />
      <div className="export-grid">
        <ExportItem
          title="Excel workbook"
          button="Save workbook…"
          onRun={() =>
            saveAs(
              `Wellstub ${today()}.xlsx`,
              "Excel workbook",
              "xlsx",
              api.exportWorkbook,
              "Workbook saved.",
            )
          }
        >
          Summary by operator and year, the full ledger, statements, deductions by type, the 1099
          check and every flag, one sheet each.
        </ExportItem>
        <ExportItem
          title="Review report"
          button="Save report…"
          onRun={() =>
            saveAs(
              `Royalty review ${today()}.html`,
              "Web page",
              "html",
              api.exportReport,
              "Report saved. Open it in a browser to print or save as PDF.",
            )
          }
        >
          A printable report with totals, the deduction chart, every flag with its question, the
          1099 check and the statement list. Open it in a browser and print to PDF.
        </ExportItem>
        <ExportItem
          title="Ledger (CSV)"
          button="Save CSV…"
          onRun={() =>
            saveAs(
              `Wellstub ledger ${today()}.csv`,
              "CSV",
              "csv",
              api.exportLedgerCsv,
              "Ledger saved.",
            )
          }
        >
          One row per well, month and product with volumes, prices, decimal, taxes, deductions and
          net, for any spreadsheet or accounting program.
        </ExportItem>
        <ExportItem
          title="Flags (CSV)"
          button="Save CSV…"
          onRun={() =>
            saveAs(
              `Wellstub flags ${today()}.csv`,
              "CSV",
              "csv",
              api.exportFlagsCsv,
              "Flags saved.",
            )
          }
        >
          Every current flag with what was found, the question for the operator, its status and your
          notes.
        </ExportItem>
        <Card className="export-item">
          <h2>Letter to an operator</h2>
          <p className="muted">
            All open questions for one operator, numbered, ready to mail or email.
          </p>
          <div className="row">
            <select
              value={chosen ?? ""}
              onChange={(e) => setOpId(Number(e.target.value))}
              aria-label="Operator"
              disabled={!ops.length}
            >
              {ops.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.name}
                </option>
              ))}
            </select>
            <button
              className="btn"
              disabled={chosen === null}
              onClick={() => {
                const op = ops.find((o) => o.id === chosen);
                if (!op) return;
                void saveAs(
                  `Questions for ${op.name}.txt`,
                  "Text",
                  "txt",
                  (p) => api.exportLetter(op.id, p),
                  "Letter saved.",
                );
              }}
            >
              Save letter…
            </button>
          </div>
        </Card>
        <ExportItem
          title="Backup"
          button="Save backup…"
          onRun={() =>
            saveAs(
              `Wellstub backup ${today()}.sqlite3`,
              "Wellstub backup",
              "sqlite3",
              api.exportBackup,
              "Backup saved.",
            )
          }
        >
          A complete copy of your Wellstub data, including flag statuses and notes. Keep one
          somewhere safe.
        </ExportItem>
        <ExportItem
          title="Restore a backup"
          button="Restore…"
          onRun={async () => {
            const path = await open({
              multiple: false,
              filters: [{ name: "Wellstub backup", extensions: ["sqlite3", "db", "sqlite"] }],
            });
            if (!path) return;
            const ok = await ask("Replace all current Wellstub data with this backup?", {
              title: "Restore backup",
              kind: "warning",
              okLabel: "Replace",
              cancelLabel: "Cancel",
            });
            if (!ok) return;
            try {
              await api.restoreBackup(path as string);
              toast("Backup restored.", "success");
              refresh();
            } catch (e) {
              toast(errorMessage(e), "error");
            }
          }}
        >
          Replace the current data with a backup made by Wellstub. Your settings come from the
          backup too.
        </ExportItem>
      </div>
    </>
  );
}
