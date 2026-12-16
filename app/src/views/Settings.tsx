import { ask } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { api, errorMessage } from "../api";
import { Card, Field, Loading, PageHeader } from "../components/ui";
import { useApp } from "../context";
import type { Settings } from "../types";

const DEFAULTS: Omit<Settings, "owner_name" | "theme"> = {
  deduction_jump_points: 8,
  deduction_alert_share: 30,
  deduction_creep_points: 10,
  check_tolerance: 0.05,
  math_tolerance_pct: 1,
  price_outlier_pct: 25,
  tax1099_tolerance: 1,
  stopped_after_months: 3,
};

type NumKey = keyof typeof DEFAULTS;

const FIELDS: { key: NumKey; label: string; unit: string; hint: string; step: number }[] = [
  { key: "deduction_alert_share", label: "Deduction alert level", unit: "% of gross", step: 1, hint: "Flag an operator whose deductions take at least this share of your gross." },
  { key: "deduction_jump_points", label: "Deduction jump", unit: "points in a month", step: 1, hint: "Flag a rise in the deduction share of this many percentage points from one month to the next." },
  { key: "deduction_creep_points", label: "Deduction creep", unit: "points in 12 months", step: 1, hint: "Flag a deduction share this many points above its low of the past year." },
  { key: "check_tolerance", label: "Check tolerance", unit: "dollars", step: 0.01, hint: "How far a check or deposit may differ from its statement before it is flagged." },
  { key: "math_tolerance_pct", label: "Arithmetic tolerance", unit: "%", step: 0.1, hint: "How far volume x price or value x decimal may be off, to allow for rounding." },
  { key: "price_outlier_pct", label: "Low price gap", unit: "% below other wells", step: 1, hint: "Flag a well paid this far below the operator's other wells for the same product and month." },
  { key: "tax1099_tolerance", label: "1099 tolerance", unit: "dollars", step: 0.01, hint: "How far a 1099 may differ from the year's statements." },
  { key: "stopped_after_months", label: "Stopped payments", unit: "months", step: 1, hint: "Flag a well that has gone unpaid this many months while the operator still pays your other wells." },
]; // prettier-ignore

export function SettingsView() {
  const { settings, setSettings, toast, refresh, info } = useApp();
  const [form, setForm] = useState<Settings | null>(settings);
  const [saving, setSaving] = useState(false);
  useEffect(() => setForm(settings), [settings]);
  if (!form) return <Loading />;

  const dirty = JSON.stringify(form) !== JSON.stringify(settings);

  const submit = async (next: Settings = form) => {
    setSaving(true);
    try {
      const summary = await api.saveSettings(next);
      setSettings(next);
      refresh();
      toast(`Settings saved. ${summary.open} open flags after re-checking.`, "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setSaving(false);
    }
  };

  const reset = async () => {
    const ok = await ask(
      "Delete every imported statement, flag and note? Settings and operator contacts are kept. Make a backup first if you might want them back.",
      {
        title: "Delete all data",
        kind: "warning",
        okLabel: "Delete everything",
        cancelLabel: "Cancel",
      },
    );
    if (!ok) return;
    try {
      await api.resetData();
      refresh();
      toast("All imported data deleted.", "success");
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };

  return (
    <>
      <PageHeader
        title="Settings"
        actions={
          <button className="btn primary" disabled={!dirty || saving} onClick={() => void submit()}>
            {saving ? "Saving…" : "Save and re-check"}
          </button>
        }
      />
      <Card title="You">
        <div className="form two">
          <Field label="Your name" hint="Signs the letters and questions you send operators.">
            <input
              value={form.owner_name}
              placeholder="e.g. Nordby Family Minerals"
              onChange={(e) => setForm({ ...form, owner_name: e.target.value })}
            />
          </Field>
          <Field label="Appearance">
            <select
              value={form.theme}
              onChange={(e) => {
                const next = { ...form, theme: e.target.value as Settings["theme"] };
                setForm(next);
                void submit(next);
              }}
            >
              <option value="system">Match the system</option>
              <option value="light">Light</option>
              <option value="dark">Dark</option>
            </select>
          </Field>
        </div>
      </Card>
      <Card
        title="What gets flagged"
        subtitle="Changing these re-checks every statement. Your flag statuses and notes are kept."
        actions={
          <button className="btn small ghost" onClick={() => setForm({ ...form, ...DEFAULTS })}>
            Restore defaults
          </button>
        }
      >
        <div className="form two">
          {FIELDS.map((f) => (
            <Field key={f.key} label={f.label} hint={f.hint}>
              <div className="input-unit">
                <input
                  type="number"
                  min={0}
                  step={f.step}
                  value={form[f.key]}
                  onChange={(e) => setForm({ ...form, [f.key]: Number(e.target.value) })}
                />
                <span>{f.unit}</span>
              </div>
            </Field>
          ))}
        </div>
      </Card>
      <Card title="Your data">
        <dl className="kv">
          <dt>Data folder</dt>
          <dd className="mono small">{info?.data_dir}</dd>
          <dt>Database</dt>
          <dd className="mono small">{info?.db_path}</dd>
        </dl>
        <div className="row">
          <button
            className="btn small"
            onClick={() =>
              void api.openFolder("data").catch((e) => toast(errorMessage(e), "error"))
            }
          >
            Open data folder
          </button>
          <span className="spacer" />
          <button className="btn small danger" onClick={() => void reset()}>
            Delete all imported data…
          </button>
        </div>
      </Card>
    </>
  );
}
