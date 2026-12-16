import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { api, errorMessage } from "./api";
import { Modal } from "./components/ui";
import { useApp } from "./context";
import { plural } from "./format";
import type { ImportProgress, ImportReport } from "./types";

interface ImportCtx {
  busy: boolean;
  importPaths: (paths: string[]) => Promise<void>;
  importSamples: () => Promise<void>;
  chooseFiles: () => Promise<void>;
  chooseFolder: () => Promise<void>;
}

const Ctx = createContext<ImportCtx | null>(null);

export function useImporter(): ImportCtx {
  const c = useContext(Ctx);
  if (!c) throw new Error("useImporter outside ImportProvider");
  return c;
}

const EXTENSIONS = ["pdf", "csv", "tsv", "txt", "xlsx", "xlsm"];

export function ImportProvider({ children }: { children: ReactNode }) {
  const { refresh, toast, go } = useApp();
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<ImportProgress | null>(null);
  const [report, setReport] = useState<ImportReport | null>(null);
  const [dragging, setDragging] = useState(false);
  const busyRef = useRef(false);

  const run = useCallback(
    async (job: () => Promise<ImportReport>) => {
      if (busyRef.current) {
        toast("An import is already running.", "info");
        return;
      }
      busyRef.current = true;
      setBusy(true);
      setProgress(null);
      try {
        const r = await job();
        setReport(r);
        refresh();
      } catch (e) {
        toast(errorMessage(e), "error");
      } finally {
        busyRef.current = false;
        setBusy(false);
        setProgress(null);
      }
    },
    [refresh, toast],
  );

  const importPaths = useCallback((paths: string[]) => run(() => api.importFiles(paths)), [run]);
  const importSamples = useCallback(() => run(() => api.loadSamples()), [run]);

  const chooseFiles = useCallback(async () => {
    const picked = await open({
      multiple: true,
      directory: false,
      title: "Choose royalty statements",
      filters: [{ name: "Statements", extensions: EXTENSIONS }],
    });
    if (picked && picked.length) await importPaths(Array.isArray(picked) ? picked : [picked]);
  }, [importPaths]);

  const chooseFolder = useCallback(async () => {
    const picked = await open({
      directory: true,
      multiple: false,
      title: "Choose a folder of statements",
    });
    if (picked) await importPaths([picked as string]);
  }, [importPaths]);

  useEffect(() => {
    const un = listen<ImportProgress>("import-progress", (e) => setProgress(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const t = e.payload.type;
        if (t === "enter" || t === "over") setDragging(true);
        else if (t === "leave") setDragging(false);
        else if (t === "drop") {
          setDragging(false);
          if (e.payload.paths.length) void importPaths(e.payload.paths);
        }
      })
      .then((f) => {
        unlisten = f;
      })
      .catch(() => undefined);
    return () => unlisten?.();
  }, [importPaths]);

  const imported = report?.files.filter((f) => f.status === "imported") ?? [];
  const failed = report?.files.filter((f) => f.status === "failed") ?? [];

  return (
    <Ctx.Provider value={{ busy, importPaths, importSamples, chooseFiles, chooseFolder }}>
      {children}
      {dragging && (
        <div className="drop-overlay" aria-hidden="true">
          <div className="drop-box">
            <div className="drop-icon">⤓</div>
            <div className="drop-title">Drop statements to import</div>
            <div className="drop-sub">PDF, CSV or Excel files, or whole folders</div>
          </div>
        </div>
      )}
      {busy && (
        <div className="import-bar" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          <span>
            {progress
              ? `Reading ${progress.done} of ${progress.total}: ${progress.file_name}`
              : "Reading statements…"}
          </span>
          {progress && (
            <div className="progress">
              <div style={{ width: `${(100 * progress.done) / Math.max(1, progress.total)}%` }} />
            </div>
          )}
        </div>
      )}
      {report && (
        <Modal
          title="Import finished"
          wide
          onClose={() => setReport(null)}
          footer={
            <>
              <button className="btn" onClick={() => setReport(null)}>
                Close
              </button>
              {report.analysis.open > 0 && (
                <button
                  className="btn primary"
                  onClick={() => {
                    setReport(null);
                    go({ view: "flags" });
                  }}
                >
                  Review {plural(report.analysis.open, "open flag")}
                </button>
              )}
            </>
          }
        >
          <p className="lead">
            {plural(imported.length, "file")} imported
            {failed.length > 0 && `, ${failed.length} could not be read`}
            {report.files.length - imported.length - failed.length > 0 &&
              `, ${report.files.length - imported.length - failed.length} already loaded`}
            .{" "}
            {report.analysis.new > 0
              ? `${plural(report.analysis.new, "new flag")}.`
              : "No new flags."}
          </p>
          <ul className="import-results">
            {report.files.map((f) => (
              <li key={f.path} className={`res-${f.status}`}>
                <span className="res-icon" aria-hidden="true">
                  {f.status === "imported" ? "✓" : f.status === "failed" ? "✕" : "="}
                </span>
                <div>
                  <div className="res-name">{f.file_name}</div>
                  <div className="res-msg">
                    {f.message}
                    {f.parser_name && f.status === "imported" && (
                      <span className="muted"> Read by {f.parser_name}.</span>
                    )}
                  </div>
                  {f.warnings.map((w) => (
                    <div key={w} className="res-warn">
                      ⚠ {w}
                    </div>
                  ))}
                </div>
              </li>
            ))}
          </ul>
        </Modal>
      )}
    </Ctx.Provider>
  );
}
