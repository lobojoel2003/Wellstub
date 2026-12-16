import { openUrl } from "@tauri-apps/plugin-opener";
import { Card, PageHeader } from "../components/ui";
import { useApp } from "../context";

const REPO = "https://github.com/lobojoel2003/Wellstub";

export function About() {
  const { info, reloadInfo } = useApp();
  const b = info?.build;
  const ex = info?.extractor;
  const link = (href: string, label: string) => (
    <button className="link" onClick={() => void openUrl(href)}>
      {label}
    </button>
  );
  return (
    <>
      <PageHeader title="About Wellstub" />
      <Card>
        <div className="about-head">
          <img src="/icon.svg" alt="" width={64} height={64} />
          <div>
            <h2 className="about-name">Wellstub</h2>
            <p className="muted">Reads oil and gas royalty statements and flags changes.</p>
          </div>
        </div>
        <dl className="kv">
          <dt>Version</dt>
          <dd className="mono">{b?.version ?? "–"}</dd>
          <dt>Build</dt>
          <dd className="mono">
            {b ? `${b.build_number} · ${b.commit.slice(0, 7)} · ${b.build_date}` : "–"}
          </dd>
          <dt>Full version</dt>
          <dd className="mono small">{b?.full_version ?? "–"}</dd>
          <dt>Platform</dt>
          <dd className="mono small">{b?.target ?? "–"}</dd>
          <dt>Statement reader</dt>
          <dd>
            {ex?.available ? (
              <>
                <span className="pill status-ok">✓ wellstub-extract {ex.version}</span>{" "}
                <span className="muted small mono">{ex.command}</span>
              </>
            ) : (
              <>
                <span className="pill status-bad">✕ not found</span>{" "}
                <span className="muted small">{ex?.error}</span>
              </>
            )}{" "}
            <button className="link small" onClick={() => void reloadInfo(true)}>
              Check again
            </button>
          </dd>
          <dt>Database schema</dt>
          <dd className="mono">v{info?.schema_version ?? "–"}</dd>
        </dl>
      </Card>
      <Card title="Your privacy">
        <p>
          Wellstub has no network access, no accounts, no telemetry and no update checks. Statements
          are read on this computer and stored in one SQLite file in your data folder. The only
          things that leave your computer are the files you export and the emails you choose to
          send.
        </p>
      </Card>
      <Card title="License">
        <p>
          Wellstub is free software under the GNU General Public License, version 3 or later. The
          statement parsers (<span className="mono">wellstub-parsers</span>) are MIT licensed so
          operators and other tools can reuse them.
        </p>
        <p className="muted small">
          Wellstub reads statements as printed and points out what looks wrong; it is not legal, tax
          or accounting advice. Check figures against your original statements before acting on
          them.
        </p>
        <p>
          {link(REPO, "Source code")} ·{" "}
          {link(`${REPO}/issues/new/choose`, "Report a problem or request a parser")} ·{" "}
          {link(`${REPO}/blob/main/docs/writing-a-parser.md`, "Write a parser")} ·{" "}
          {link(`${REPO}/releases`, "Releases")}
        </p>
      </Card>
    </>
  );
}
