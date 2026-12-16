import { ask } from "@tauri-apps/plugin-dialog";
import { api, errorMessage } from "../api";
import { Card, Empty, Loading, PageHeader } from "../components/ui";
import { useApp, useLoad } from "../context";
import { dateLabel, pct, plural } from "../format";
import { useImporter } from "../importer";

export function ImportView() {
  const { info, toast, refresh } = useApp();
  const { chooseFiles, chooseFolder, importSamples, busy } = useImporter();
  const sources = useLoad(() => api.listSources());
  const parsers = useLoad(() => api.listParsers().catch(() => null));

  const remove = async (id: number, name: string) => {
    const ok = await ask(
      `Remove ${name} and everything imported from it? Flags that depended on it are re-checked.`,
      { title: "Remove import", kind: "warning", okLabel: "Remove", cancelLabel: "Keep" },
    );
    if (!ok) return;
    try {
      await api.deleteSource(id);
      toast(`Removed ${name}.`, "success");
      refresh();
    } catch (e) {
      toast(errorMessage(e), "error");
    }
  };

  const extractorOk = info?.extractor.available ?? true;

  return (
    <>
      <PageHeader
        title="Import"
        subtitle="Statements, 1099s and bank exports. Duplicates are skipped automatically."
      />

      {!extractorOk && (
        <div className="alert alert-error" role="alert">
          <b>The statement reader is missing.</b> {info?.extractor.error}
        </div>
      )}

      <Card className="drop-card">
        <div className="drop-zone">
          <div className="drop-icon" aria-hidden="true">
            ⤓
          </div>
          <h2>Drop files or folders anywhere in this window</h2>
          <p className="muted">
            PDF check stubs, CSV or Excel exports from owner portals, Form 1099-MISC, and bank
            deposit exports (Date, Description, Amount).
          </p>
          <div className="row-center">
            <button
              className="btn primary"
              disabled={busy || !extractorOk}
              onClick={() => void chooseFiles()}
            >
              Choose files…
            </button>
            <button
              className="btn"
              disabled={busy || !extractorOk}
              onClick={() => void chooseFolder()}
            >
              Choose a folder…
            </button>
            {info?.samples_available && (
              <button
                className="btn ghost"
                disabled={busy || !extractorOk}
                onClick={() => void importSamples()}
              >
                Load sample statements
              </button>
            )}
          </div>
        </div>
      </Card>

      <Card title="Imported files" subtitle="Remove a file to undo its import.">
        {sources.loading && !sources.data ? (
          <Loading />
        ) : !sources.data?.length ? (
          <Empty title="Nothing imported yet" />
        ) : (
          <div className="table-scroll">
            <table className="data">
              <thead>
                <tr>
                  <th>File</th>
                  <th>Read by</th>
                  <th>Contents</th>
                  <th>Imported</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {sources.data.map((s) => (
                  <tr key={s.id}>
                    <td>
                      <div className="strong">{s.file_name}</div>
                      {s.warnings.map((w) => (
                        <div key={w} className="res-warn small">
                          ⚠ {w}
                        </div>
                      ))}
                    </td>
                    <td>
                      {s.parser_name}
                      <div className="muted small">
                        v{s.parser_version}
                        {s.confidence !== null && ` · ${pct(s.confidence, 0)} match`}
                      </div>
                    </td>
                    <td>
                      {[
                        s.statements && plural(s.statements, "statement"),
                        s.lines && plural(s.lines, "line"),
                        s.tax_forms && plural(s.tax_forms, "tax form"),
                        s.deposits && plural(s.deposits, "deposit"),
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                    </td>
                    <td>{dateLabel(s.imported_at)}</td>
                    <td className="num">
                      <button
                        className="btn small ghost"
                        onClick={() => void remove(s.id, s.file_name)}
                      >
                        Remove
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>

      <Card
        title="Parsers"
        subtitle="Each parser reads one kind of statement. Community parsers for specific operators go in your parsers folder."
        actions={
          <button
            className="btn small"
            onClick={() =>
              void api.openFolder("parsers").catch((e) => toast(errorMessage(e), "error"))
            }
          >
            Open parsers folder
          </button>
        }
      >
        {parsers.data === null && !parsers.loading ? (
          <p className="muted">Parsers can't be listed until the statement reader is available.</p>
        ) : !parsers.data ? (
          <Loading />
        ) : (
          <>
            <ul className="parser-list">
              {parsers.data.parsers.map((p) => (
                <li key={p.id}>
                  <div className="parser-head">
                    <span className="strong">{p.name}</span>
                    <span className={`pill origin-${p.origin}`}>
                      {p.origin === "builtin"
                        ? "Built in"
                        : p.origin === "folder"
                          ? "Your folder"
                          : "Installed"}
                    </span>
                    <span className="muted small mono">
                      {p.id} · v{p.version} · {p.file_types.join(" ")}
                    </span>
                  </div>
                  <p className="muted small">{p.description}</p>
                </li>
              ))}
            </ul>
            {parsers.data.load_errors.length > 0 && (
              <div className="alert alert-warn">
                <b>Some parser plugins could not load:</b>
                <ul>
                  {parsers.data.load_errors.map((e) => (
                    <li key={e} className="mono small">
                      {e}
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </>
        )}
      </Card>
    </>
  );
}
