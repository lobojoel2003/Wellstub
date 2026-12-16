import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useMemo, useState } from "react";
import { api, errorMessage } from "../api";
import { Empty, Loading, Modal, PageHeader, SeverityBadge, StatusPill } from "../components/ui";
import { useApp, useLoad } from "../context";
import { decimal, money, monthLabel, pct, plural } from "../format";
import type { Flag, FlagStatus, Letter } from "../types";

type StatusFilter = "active" | "open" | "asked" | "resolved" | "dismissed" | "all";

export function mailto(to: string | null, subject: string, body: string): string {
  const q = `subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(body)}`;
  return `mailto:${to ? encodeURIComponent(to) : ""}?${q}`;
}

export function Flags() {
  const { data, loading, setData } = useLoad(() => api.listFlags());
  const [status, setStatus] = useState<StatusFilter>("active");
  const [severity, setSeverity] = useState<string>("all");
  const [operator, setOperator] = useState<string>("all");
  const [rule, setRule] = useState<string>("all");
  const [query, setQuery] = useState("");
  const [letterFor, setLetterFor] = useState<number | null>(null);

  const flags = useMemo(() => data ?? [], [data]);
  const operators = useMemo(
    () =>
      [
        ...new Map(
          flags.filter((f) => f.operator_id).map((f) => [f.operator_id, f.operator_name]),
        ).entries(),
      ].sort((a, b) => String(a[1]).localeCompare(String(b[1]))),
    [flags],
  );
  const rules = useMemo(
    () =>
      [...new Map(flags.map((f) => [f.rule, f.rule_label])).entries()].sort((a, b) =>
        a[1].localeCompare(b[1]),
      ),
    [flags],
  );
  const shown = flags.filter((f) => {
    if (status === "active" && !(f.status === "open" || f.status === "asked")) return false;
    if (status !== "active" && status !== "all" && f.status !== status) return false;
    if (severity !== "all" && f.severity !== severity) return false;
    if (operator !== "all" && String(f.operator_id) !== operator) return false;
    if (rule !== "all" && f.rule !== rule) return false;
    if (query) {
      const q = query.toLowerCase();
      const hay =
        `${f.title} ${f.detail} ${f.operator_name ?? ""} ${f.well_name ?? ""}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  const onChange = (updated: Flag) =>
    setData((prev) => (prev ? prev.map((f) => (f.id === updated.id ? updated : f)) : prev));

  if (loading && !data) return <Loading />;

  const openCount = flags.filter((f) => f.status === "open").length;
  return (
    <>
      <PageHeader
        title="Flags"
        subtitle={
          flags.length === 0
            ? "Wellstub checks every statement as it is imported."
            : `${plural(openCount, "open flag")} · ${plural(
                flags.filter((f) => f.status === "asked").length,
                "question",
              )} waiting on operators`
        }
        actions={
          operators.length > 0 && (
            <button
              className="btn primary"
              onClick={() => setLetterFor(Number(operator !== "all" ? operator : operators[0][0]))}
            >
              Write to an operator…
            </button>
          )
        }
      />
      {flags.length === 0 ? (
        <Empty title="No flags">
          Nothing looks off in the statements you have imported. Import more months, a 1099 or a
          bank export to check more.
        </Empty>
      ) : (
        <>
          <div className="filters" role="search">
            <select
              value={status}
              onChange={(e) => setStatus(e.target.value as StatusFilter)}
              aria-label="Status"
            >
              <option value="active">Open and asked</option>
              <option value="open">Open</option>
              <option value="asked">Asked operator</option>
              <option value="resolved">Resolved</option>
              <option value="dismissed">Dismissed</option>
              <option value="all">All</option>
            </select>
            <select
              value={severity}
              onChange={(e) => setSeverity(e.target.value)}
              aria-label="Severity"
            >
              <option value="all">Any severity</option>
              <option value="high">High</option>
              <option value="medium">Medium</option>
              <option value="low">Low</option>
            </select>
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
            <select value={rule} onChange={(e) => setRule(e.target.value)} aria-label="Type">
              <option value="all">All types</option>
              {rules.map(([id, label]) => (
                <option key={id} value={id}>
                  {label}
                </option>
              ))}
            </select>
            <input
              type="search"
              placeholder="Search flags"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              aria-label="Search flags"
            />
          </div>
          {shown.length === 0 ? (
            <Empty title="Nothing matches these filters" />
          ) : (
            <div className="flag-list">
              {shown.map((f) => (
                <FlagCard key={f.id} flag={f} onChange={onChange} />
              ))}
            </div>
          )}
        </>
      )}
      {letterFor !== null && (
        <LetterModal
          operatorId={letterFor}
          operators={operators.map(([id, name]) => [Number(id), String(name)] as [number, string])}
          onOperator={setLetterFor}
          onClose={() => setLetterFor(null)}
        />
      )}
    </>
  );
}

function Evidence({ flag }: { flag: Flag }) {
  const e = flag.evidence as Record<string, number | string | string[]>;
  const chips: [string, string][] = [];
  switch (flag.rule) {
    case "decimal_changed":
      chips.push(
        ["Was", decimal(e.old_decimal as number)],
        ["Now", decimal(e.new_decimal as number)],
      );
      chips.push(["Change", `${(e.change_pct as number).toFixed(1)}%`]);
      break;
    case "check_mismatch":
      chips.push(
        ["Check", money(e.check_amount as number)],
        ["Lines add up to", money(e.lines_total as number)],
      );
      break;
    case "payment_mismatch":
      chips.push(
        ["Statement", money(e.statement_amount as number)],
        ["Deposited", money(e.deposit_amount as number)],
      );
      break;
    case "form1099_mismatch":
      chips.push(
        ["1099 says", money(e.reported as number)],
        ["Statements gross", money(e.ledger_gross as number)],
      );
      break;
    case "deduction_jump":
      chips.push(
        ["From", pct((e.from_share as number) / 100)],
        ["To", pct((e.to_share as number) / 100)],
      );
      break;
    case "deduction_creep":
      chips.push(
        [monthLabel(e.from_month as string), pct((e.from_share as number) / 100)],
        [monthLabel(e.to_month as string), pct((e.to_share as number) / 100)],
      );
      break;
    case "price_outlier":
      chips.push(
        ["Paid", (e.price as number).toFixed(2)],
        ["Other wells", (e.typical_price as number).toFixed(2)],
      );
      break;
  }
  if (!chips.length) return null;
  return (
    <div className="chips">
      {chips.map(([k, v]) => (
        <span key={k} className="chip">
          <span className="chip-k">{k}</span> {v}
        </span>
      ))}
    </div>
  );
}

function FlagCard({ flag, onChange }: { flag: Flag; onChange: (f: Flag) => void }) {
  const { go, toast, refresh } = useApp();
  const [note, setNote] = useState(flag.note ?? "");
  const [editingNote, setEditingNote] = useState(false);

  const setStatus = async (status: FlagStatus, n: string | null = flag.note) => {
    try {
      await api.updateFlag(flag.id, status, n);
      onChange({ ...flag, status, note: n });
      refresh();
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };

  const copy = async () => {
    try {
      await writeText(flag.question);
      toast("Question copied. Paste it into an email or letter to the operator.", "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };

  const email = async () => {
    try {
      await openUrl(
        mailto(
          flag.operator_email,
          `Question about my royalty statement: ${flag.title}`,
          flag.question,
        ),
      );
      if (flag.status === "open") await setStatus("asked");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };

  return (
    <article className={`flag-card sev-border-${flag.severity} ${flag.status}`}>
      <header>
        <SeverityBadge severity={flag.severity} />
        <h3>{flag.title}</h3>
        <StatusPill status={flag.status} />
      </header>
      <div className="flag-meta">
        <span>{flag.rule_label}</span>
        {flag.operator_name && <span>{flag.operator_name}</span>}
        {flag.well_id && flag.well_name && (
          <button className="link" onClick={() => go({ view: "well", id: flag.well_id as number })}>
            {flag.well_name}
          </button>
        )}
        {flag.statement_id && (
          <button
            className="link"
            onClick={() => go({ view: "statement", id: flag.statement_id as number })}
          >
            {flag.check_no ? `Check ${flag.check_no}` : "Statement"}
          </button>
        )}
      </div>
      <p className="flag-detail">{flag.detail}</p>
      <Evidence flag={flag} />
      <div className="question">
        <div className="question-label">Question for the operator</div>
        <p>{flag.question}</p>
        <div className="question-actions">
          <button className="btn small" onClick={() => void copy()}>
            Copy question
          </button>
          <button
            className="btn small"
            onClick={() => void email()}
            title={
              flag.operator_email
                ? `Email ${flag.operator_email}`
                : "Add the operator's email on the Operators page"
            }
          >
            Email operator
          </button>
          <span className="spacer" />
          {flag.status === "open" && (
            <button className="btn small" onClick={() => void setStatus("asked")}>
              Mark as asked
            </button>
          )}
          {(flag.status === "open" || flag.status === "asked") && (
            <>
              <button className="btn small" onClick={() => void setStatus("resolved")}>
                Resolved
              </button>
              <button className="btn small ghost" onClick={() => void setStatus("dismissed")}>
                Dismiss
              </button>
            </>
          )}
          {(flag.status === "resolved" || flag.status === "dismissed") && (
            <button className="btn small" onClick={() => void setStatus("open")}>
              Reopen
            </button>
          )}
          <button className="btn small ghost" onClick={() => setEditingNote((v) => !v)}>
            {flag.note ? "Edit note" : "Add note"}
          </button>
        </div>
      </div>
      {editingNote ? (
        <div className="note-edit">
          <textarea
            value={note}
            rows={3}
            placeholder="What the operator said, dates, reference numbers…"
            onChange={(e) => setNote(e.target.value)}
            aria-label="Note"
          />
          <div className="row-end">
            <button className="btn small ghost" onClick={() => setEditingNote(false)}>
              Cancel
            </button>
            <button
              className="btn small primary"
              onClick={() => {
                void setStatus(flag.status, note.trim() || null);
                setEditingNote(false);
              }}
            >
              Save note
            </button>
          </div>
        </div>
      ) : (
        flag.note && <p className="note">Note: {flag.note}</p>
      )}
    </article>
  );
}

function LetterModal({
  operatorId,
  operators,
  onOperator,
  onClose,
}: {
  operatorId: number;
  operators: [number, string][];
  onOperator: (id: number) => void;
  onClose: () => void;
}) {
  const { toast, refresh, go } = useApp();
  const { data: letter } = useLoad<Letter>(() => api.operatorLetter(operatorId), [operatorId]);

  const markAsked = async () => {
    if (!letter) return;
    const flags = await api.listFlags();
    await Promise.all(
      flags
        .filter((f) => letter.flag_ids.includes(f.id) && f.status === "open")
        .map((f) => api.updateFlag(f.id, "asked", f.note)),
    );
    refresh();
  };

  const saveFile = async () => {
    if (!letter) return;
    const path = await save({
      defaultPath: `Questions for ${letter.operator_name}.txt`,
      filters: [{ name: "Text", extensions: ["txt"] }],
    });
    if (!path) return;
    try {
      await api.exportLetter(operatorId, path);
      toast("Letter saved.", "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };

  return (
    <Modal
      title="Write to an operator"
      wide
      onClose={onClose}
      footer={
        letter && (
          <>
            <button className="btn" onClick={() => void saveFile()}>
              Save as text…
            </button>
            <button
              className="btn"
              onClick={async () => {
                await writeText(`${letter.subject}\n\n${letter.body}`);
                toast("Letter copied.", "success");
              }}
            >
              Copy
            </button>
            <button
              className="btn primary"
              disabled={letter.flag_ids.length === 0}
              onClick={async () => {
                try {
                  await openUrl(mailto(letter.to, letter.subject, letter.body));
                  await markAsked();
                  onClose();
                } catch (e) {
                  toast(errorMessage(e), "error");
                }
              }}
            >
              Email and mark as asked
            </button>
          </>
        )
      }
    >
      <div className="letter-top">
        <label className="field inline">
          <span className="field-label">Operator</span>
          <select value={operatorId} onChange={(e) => onOperator(Number(e.target.value))}>
            {operators.map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
        </label>
        {letter && !letter.to && (
          <p className="muted small">
            No email on file for this operator.{" "}
            <button
              className="link"
              onClick={() => {
                onClose();
                go({ view: "operators" });
              }}
            >
              Add one
            </button>
          </p>
        )}
      </div>
      {letter ? (
        <>
          <div className="letter-subject">
            <span className="muted">Subject:</span> {letter.subject}
          </div>
          <pre className="letter">{letter.body}</pre>
          {letter.flag_ids.length === 0 && (
            <p className="muted small">This operator has no open questions.</p>
          )}
        </>
      ) : (
        <Loading />
      )}
    </Modal>
  );
}
