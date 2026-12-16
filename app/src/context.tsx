import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { api, errorMessage } from "./api";
import type { AppInfo, Settings } from "./types";

export type Route =
  | { view: "overview" }
  | { view: "flags" }
  | { view: "wells" }
  | { view: "well"; id: number }
  | { view: "statements" }
  | { view: "statement"; id: number }
  | { view: "taxes" }
  | { view: "operators" }
  | { view: "import" }
  | { view: "export" }
  | { view: "settings" }
  | { view: "about" };

export function parseHash(hash: string): Route {
  const [, a, b] = hash.replace(/^#/, "").split("/");
  const id = Number(b);
  switch (a) {
    case "flags":
      return { view: "flags" };
    case "wells":
      return Number.isFinite(id) && id > 0 ? { view: "well", id } : { view: "wells" };
    case "statements":
      return Number.isFinite(id) && id > 0 ? { view: "statement", id } : { view: "statements" };
    case "taxes":
    case "operators":
    case "import":
    case "export":
    case "settings":
    case "about":
      return { view: a };
    default:
      return { view: "overview" };
  }
}

export function routeHash(r: Route): string {
  switch (r.view) {
    case "well":
      return `#/wells/${r.id}`;
    case "statement":
      return `#/statements/${r.id}`;
    default:
      return `#/${r.view}`;
  }
}

export interface Toast {
  id: number;
  kind: "info" | "success" | "error";
  text: string;
}

interface Ctx {
  route: Route;
  go: (r: Route) => void;
  /** Bumped after every change to the ledger; views refetch when it changes. */
  version: number;
  refresh: () => void;
  info: AppInfo | null;
  reloadInfo: (refreshExtractor?: boolean) => Promise<void>;
  settings: Settings | null;
  setSettings: (s: Settings) => void;
  toasts: Toast[];
  toast: (text: string, kind?: Toast["kind"]) => void;
  dismissToast: (id: number) => void;
}

const AppContext = createContext<Ctx | null>(null);

export function useApp(): Ctx {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp outside AppProvider");
  return ctx;
}

let toastSeq = 0;

export function AppProvider({ children }: { children: ReactNode }) {
  const [route, setRoute] = useState<Route>(() => parseHash(window.location.hash));
  const [version, setVersion] = useState(0);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [toasts, setToasts] = useState<Toast[]>([]);

  useEffect(() => {
    const onHash = () => setRoute(parseHash(window.location.hash));
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);

  const go = useCallback((r: Route) => {
    const h = routeHash(r);
    if (window.location.hash !== h) window.location.hash = h;
    else setRoute(r);
    document.querySelector("main")?.scrollTo({ top: 0 });
  }, []);

  const dismissToast = useCallback((id: number) => {
    setToasts((t) => t.filter((x) => x.id !== id));
  }, []);

  const toast = useCallback(
    (text: string, kind: Toast["kind"] = "info") => {
      const id = ++toastSeq;
      setToasts((t) => [...t.slice(-3), { id, kind, text }]);
      window.setTimeout(() => dismissToast(id), kind === "error" ? 9000 : 4500);
    },
    [dismissToast],
  );

  const reloadInfo = useCallback(
    async (refreshExtractor = false) => {
      try {
        setInfo(await api.appInfo(refreshExtractor));
      } catch (e) {
        toast(errorMessage(e), "error");
      }
    },
    [toast],
  );

  useEffect(() => {
    (async () => {
      try {
        const [i, s] = await Promise.all([api.appInfo(), api.getSettings()]);
        setInfo(i);
        setSettings(s);
        if (i.start_view && !window.location.hash) {
          window.location.hash = `#/${i.start_view}`;
        }
      } catch (e) {
        toast(errorMessage(e), "error");
      }
    })();
  }, [toast]);

  useEffect(() => {
    const root = document.documentElement;
    const theme = settings?.theme ?? "system";
    if (theme === "system") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", theme);
  }, [settings?.theme]);

  const refresh = useCallback(() => setVersion((v) => v + 1), []);

  return (
    <AppContext.Provider
      value={{
        route,
        go,
        version,
        refresh,
        info,
        reloadInfo,
        settings,
        setSettings,
        toasts,
        toast,
        dismissToast,
      }}
    >
      {children}
    </AppContext.Provider>
  );
}

/** Load data with `fn`, again whenever the ledger changes or `deps` change. */
export function useLoad<T>(fn: () => Promise<T>, deps: unknown[] = []) {
  const { version, toast } = useApp();
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  useEffect(() => {
    let alive = true;
    setLoading(true);
    fn()
      .then((d) => {
        if (alive) {
          setData(d);
          setError(null);
        }
      })
      .catch((e) => {
        if (alive) {
          setError(errorMessage(e));
          toast(errorMessage(e), "error");
        }
      })
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [version, ...deps]);
  return { data, error, loading, setData };
}
