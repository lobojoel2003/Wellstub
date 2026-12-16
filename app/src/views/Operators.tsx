import { useState } from "react";
import { api, errorMessage } from "../api";
import { Card, Empty, Field, Loading, Modal, PageHeader } from "../components/ui";
import { useApp, useLoad } from "../context";
import { dateLabel, money0, plural } from "../format";
import type { OperatorRow } from "../types";

export function Operators() {
  const { go } = useApp();
  const { data, loading } = useLoad(() => api.listOperators());
  const [editing, setEditing] = useState<OperatorRow | null>(null);
  if (loading && !data) return <Loading />;
  return (
    <>
      <PageHeader
        title="Operators"
        subtitle="The companies that pay you. Add a contact email so questions open addressed to them."
      />
      {!data?.length ? (
        <Empty title="No operators yet">Operators appear as you import their statements.</Empty>
      ) : (
        <div className="op-grid">
          {data.map((o) => (
            <Card
              key={o.id}
              title={o.name}
              subtitle={o.owner_no ? `Your owner number: ${o.owner_no}` : undefined}
              actions={
                <button className="btn small" onClick={() => setEditing(o)}>
                  Edit
                </button>
              }
            >
              <dl className="kv">
                <dt>Statements</dt>
                <dd>
                  {o.statements}
                  {o.first_check && (
                    <span className="muted small">
                      {" "}
                      ({dateLabel(o.first_check)} – {dateLabel(o.last_check)})
                    </span>
                  )}
                </dd>
                <dt>Wells</dt>
                <dd>{o.wells}</dd>
                <dt>Net paid</dt>
                <dd>{money0(o.net)}</dd>
                <dt>Contact</dt>
                <dd>
                  {[o.contact_name, o.contact_email, o.contact_phone]
                    .filter(Boolean)
                    .join(" · ") || <span className="muted">None yet</span>}
                </dd>
                {o.address && (
                  <>
                    <dt>Address</dt>
                    <dd className="pre">{o.address}</dd>
                  </>
                )}
                {o.notes && (
                  <>
                    <dt>Notes</dt>
                    <dd className="pre">{o.notes}</dd>
                  </>
                )}
              </dl>
              {o.open_flags > 0 && (
                <button className="link" onClick={() => go({ view: "flags" })}>
                  {plural(o.open_flags, "open question")} →
                </button>
              )}
            </Card>
          ))}
        </div>
      )}
      {editing && (
        <EditOperator op={editing} others={data ?? []} onClose={() => setEditing(null)} />
      )}
    </>
  );
}

function EditOperator({
  op,
  others,
  onClose,
}: {
  op: OperatorRow;
  others: OperatorRow[];
  onClose: () => void;
}) {
  const { toast, refresh } = useApp();
  const [form, setForm] = useState<OperatorRow>(op);
  const [saving, setSaving] = useState(false);
  const set = (k: keyof OperatorRow) => (e: { target: { value: string } }) =>
    setForm((f) => ({ ...f, [k]: e.target.value }));
  const mergeInto = others.find(
    (o) => o.id !== op.id && o.name.trim().toLowerCase() === form.name.trim().toLowerCase(),
  );

  const submit = async () => {
    setSaving(true);
    try {
      const id = await api.updateOperator(form);
      toast(id !== op.id ? `Merged into ${form.name}.` : "Operator saved.", "success");
      refresh();
      onClose();
    } catch (e) {
      toast(errorMessage(e), "error");
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      title={`Edit ${op.name}`}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>
            Cancel
          </button>
          <button
            className="btn primary"
            disabled={saving || !form.name.trim()}
            onClick={() => void submit()}
          >
            {mergeInto ? "Merge" : "Save"}
          </button>
        </>
      }
    >
      <div className="form">
        <Field
          label="Name"
          hint={
            mergeInto
              ? `${mergeInto.name} already exists. Saving merges this operator's statements into it.`
              : "Renaming to another operator's name merges the two (useful for 'Unknown operator')."
          }
        >
          <input value={form.name} onChange={set("name")} />
        </Field>
        <Field label="Your owner number">
          <input value={form.owner_no ?? ""} onChange={set("owner_no")} />
        </Field>
        <Field label="Contact name">
          <input
            value={form.contact_name ?? ""}
            onChange={set("contact_name")}
            placeholder="Owner Relations"
          />
        </Field>
        <Field label="Email">
          <input
            type="email"
            value={form.contact_email ?? ""}
            onChange={set("contact_email")}
            placeholder="ownerrelations@example.com"
          />
        </Field>
        <Field label="Phone">
          <input value={form.contact_phone ?? ""} onChange={set("contact_phone")} />
        </Field>
        <Field label="Mailing address">
          <textarea rows={3} value={form.address ?? ""} onChange={set("address")} />
        </Field>
        <Field label="Notes">
          <textarea rows={3} value={form.notes ?? ""} onChange={set("notes")} />
        </Field>
      </div>
    </Modal>
  );
}
