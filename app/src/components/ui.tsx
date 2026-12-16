import { useEffect, useState, type ReactNode } from "react";
import type { FlagStatus, Severity } from "../types";

export function PageHeader({
  title,
  subtitle,
  actions,
  back,
}: {
  title: ReactNode;
  subtitle?: ReactNode;
  actions?: ReactNode;
  back?: { label: string; onClick: () => void };
}) {
  return (
    <header className="page-header">
      <div>
        {back && (
          <button className="link back" onClick={back.onClick}>
            ← {back.label}
          </button>
        )}
        <h1>{title}</h1>
        {subtitle && <p className="subtitle">{subtitle}</p>}
      </div>
      {actions && <div className="page-actions">{actions}</div>}
    </header>
  );
}

export function Card({
  title,
  subtitle,
  actions,
  children,
  className = "",
}: {
  title?: ReactNode;
  subtitle?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={`card ${className}`}>
      {(title || actions) && (
        <div className="card-head">
          <div>
            {title && <h2>{title}</h2>}
            {subtitle && <p className="card-sub">{subtitle}</p>}
          </div>
          {actions && <div className="card-actions">{actions}</div>}
        </div>
      )}
      {children}
    </section>
  );
}

/** A chart with a table view of the same numbers one click away. */
export function ChartCard({
  title,
  subtitle,
  chart,
  table,
  className,
}: {
  title: ReactNode;
  subtitle?: ReactNode;
  chart: ReactNode;
  table: ReactNode;
  className?: string;
}) {
  const [mode, setMode] = useState<"chart" | "table">("chart");
  return (
    <Card
      title={title}
      subtitle={subtitle}
      className={className}
      actions={
        <div className="segmented" role="group" aria-label="View as">
          <button aria-pressed={mode === "chart"} onClick={() => setMode("chart")}>
            Chart
          </button>
          <button aria-pressed={mode === "table"} onClick={() => setMode("table")}>
            Table
          </button>
        </div>
      }
    >
      {mode === "chart" ? chart : <div className="table-scroll short">{table}</div>}
    </Card>
  );
}

export function StatTile({
  label,
  value,
  delta,
  deltaTone,
  direction,
  hint,
  trend,
}: {
  label: string;
  value: ReactNode;
  delta?: string;
  /** Whether the change is good or bad for the owner; sets the color. */
  deltaTone?: "good" | "bad" | "neutral";
  /** Which way the number moved; sets the arrow. */
  direction?: "up" | "down";
  hint?: ReactNode;
  trend?: ReactNode;
}) {
  return (
    <div className="stat">
      <div className="stat-label">{label}</div>
      <div className="stat-value">{value}</div>
      <div className="stat-foot">
        {delta && (
          <span className={`delta ${deltaTone ?? "neutral"}`}>
            {direction === "up" ? "▲ " : direction === "down" ? "▼ " : ""}
            {delta}
          </span>
        )}
        {hint && <span className="stat-hint">{hint}</span>}
      </div>
      {trend && <div className="stat-trend">{trend}</div>}
    </div>
  );
}

const SEVERITY_ICON: Record<Severity, string> = { high: "!", medium: "◆", low: "i" };
const SEVERITY_LABEL: Record<Severity, string> = { high: "High", medium: "Medium", low: "Low" };

export function SeverityBadge({ severity }: { severity: Severity }) {
  return (
    <span className={`badge sev-${severity}`}>
      <span className="badge-icon" aria-hidden="true">
        {SEVERITY_ICON[severity]}
      </span>
      {SEVERITY_LABEL[severity]}
    </span>
  );
}

const STATUS_LABEL: Record<FlagStatus, string> = {
  open: "Open",
  asked: "Asked operator",
  resolved: "Resolved",
  dismissed: "Dismissed",
};

export function StatusPill({ status }: { status: FlagStatus }) {
  return <span className={`pill status-${status}`}>{STATUS_LABEL[status]}</span>;
}

export function Empty({
  title,
  children,
  action,
}: {
  title: string;
  children?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="empty">
      <h3>{title}</h3>
      {children && <p>{children}</p>}
      {action}
    </div>
  );
}

export function Loading() {
  return (
    <div className="loading" role="status" aria-live="polite">
      <span className="spinner" aria-hidden="true" /> Loading…
    </div>
  );
}

export function Modal({
  title,
  onClose,
  children,
  footer,
  wide,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  wide?: boolean;
}) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="modal-backdrop" onMouseDown={onClose}>
      <div
        className={`modal ${wide ? "wide" : ""}`}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="modal-head">
          <h2>{title}</h2>
          <button className="icon-btn" aria-label="Close" onClick={onClose}>
            ×
          </button>
        </div>
        <div className="modal-body">{children}</div>
        {footer && <div className="modal-foot">{footer}</div>}
      </div>
    </div>
  );
}

export function Field({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: ReactNode;
  children: ReactNode;
}) {
  return (
    <label className="field">
      <span className="field-label">{label}</span>
      {children}
      {hint && <span className="field-hint">{hint}</span>}
    </label>
  );
}
