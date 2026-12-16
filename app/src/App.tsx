import { useEffect, useState, type ReactNode } from "react";
import { api } from "./api";
import { useApp, type Route } from "./context";
import { useImporter } from "./importer";
import { About } from "./views/About";
import { ExportView } from "./views/Export";
import { Flags } from "./views/Flags";
import { ImportView } from "./views/Import";
import { Operators } from "./views/Operators";
import { OverviewView } from "./views/Overview";
import { SettingsView } from "./views/Settings";
import { StatementDetailView, Statements } from "./views/Statements";
import { Taxes } from "./views/Taxes";
import { WellDetailView, Wells } from "./views/Wells";

interface NavItem {
  route: Route;
  label: string;
  icon: ReactNode;
  match: Route["view"][];
}

const I = (d: string) => (
  <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">
    <path
      d={d}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
);

const REVIEW: NavItem[] = [
  { route: { view: "overview" }, label: "Overview", icon: I("M4 13h6V4H4zM14 20h6v-9h-6zM4 20h6v-3H4zM14 7h6V4h-6z"), match: ["overview"] },
  { route: { view: "flags" }, label: "Flags", icon: I("M5 21V4m0 0h11l-2 4 2 4H5"), match: ["flags"] },
  { route: { view: "wells" }, label: "Wells", icon: I("M12 3s-5 6-5 9.5a5 5 0 0 0 10 0C17 9 12 3 12 3z"), match: ["wells", "well"] },
  { route: { view: "statements" }, label: "Statements", icon: I("M6 3h12v18l-3-2-3 2-3-2-3 2zM9 8h6M9 12h6"), match: ["statements", "statement"] },
  { route: { view: "taxes" }, label: "1099s", icon: I("M5 4h14v16H5zM9 9h6M9 13h6M9 17h3"), match: ["taxes"] },
]; // prettier-ignore

const MANAGE: NavItem[] = [
  { route: { view: "operators" }, label: "Operators", icon: I("M4 21V8l8-5 8 5v13M9 21v-6h6v6"), match: ["operators"] },
  { route: { view: "import" }, label: "Import", icon: I("M12 3v12m0 0l-4-4m4 4l4-4M4 17v3h16v-3"), match: ["import"] },
  { route: { view: "export" }, label: "Export", icon: I("M12 21V9m0 0l-4 4m4-4l4 4M4 7V4h16v3"), match: ["export"] },
]; // prettier-ignore

const FOOT: NavItem[] = [
  { route: { view: "settings" }, label: "Settings", icon: I("M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19 12a7 7 0 0 0-.1-1l2-1.6-2-3.4-2.4 1a7 7 0 0 0-1.7-1L14.5 3h-5l-.3 3a7 7 0 0 0-1.7 1l-2.4-1-2 3.4 2 1.6a7 7 0 0 0 0 2l-2 1.6 2 3.4 2.4-1a7 7 0 0 0 1.7 1l.3 3h5l.3-3a7 7 0 0 0 1.7-1l2.4 1 2-3.4-2-1.6c.1-.3.1-.7.1-1z"), match: ["settings"] },
  { route: { view: "about" }, label: "About", icon: I("M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 8h.01"), match: ["about"] },
]; // prettier-ignore

function NavList({ items, flagCount }: { items: NavItem[]; flagCount: number }) {
  const { route, go } = useApp();
  return (
    <ul className="nav-list">
      {items.map((it) => {
        const active = it.match.includes(route.view);
        return (
          <li key={it.label}>
            <button
              className={`nav-item ${active ? "active" : ""}`}
              aria-current={active ? "page" : undefined}
              onClick={() => go(it.route)}
            >
              {it.icon}
              <span>{it.label}</span>
              {it.route.view === "flags" && flagCount > 0 && (
                <span className="nav-count" aria-label={`${flagCount} open`}>
                  {flagCount}
                </span>
              )}
            </button>
          </li>
        );
      })}
    </ul>
  );
}

function View() {
  const { route } = useApp();
  switch (route.view) {
    case "overview":
      return <OverviewView />;
    case "flags":
      return <Flags />;
    case "wells":
      return <Wells />;
    case "well":
      return <WellDetailView id={route.id} />;
    case "statements":
      return <Statements />;
    case "statement":
      return <StatementDetailView id={route.id} />;
    case "taxes":
      return <Taxes />;
    case "operators":
      return <Operators />;
    case "import":
      return <ImportView />;
    case "export":
      return <ExportView />;
    case "settings":
      return <SettingsView />;
    case "about":
      return <About />;
  }
}

export function App() {
  const { version, toasts, dismissToast, info } = useApp();
  const { chooseFiles, busy } = useImporter();
  const [openFlags, setOpenFlags] = useState(0);

  useEffect(() => {
    api
      .listFlags()
      .then((f) => setOpenFlags(f.filter((x) => x.status === "open").length))
      .catch(() => undefined);
  }, [version]);

  return (
    <div className="shell">
      <nav className="sidebar" aria-label="Main">
        <div className="brand">
          <img src="/icon.svg" alt="" width={30} height={30} />
          <div>
            <div className="brand-name">Wellstub</div>
            <div className="brand-sub">{info ? `v${info.build.version}` : " "}</div>
          </div>
        </div>
        <button
          className="btn primary import-btn"
          onClick={() => void chooseFiles()}
          disabled={busy}
        >
          + Import statements
        </button>
        <div className="nav-section">Review</div>
        <NavList items={REVIEW} flagCount={openFlags} />
        <div className="nav-section">Manage</div>
        <NavList items={MANAGE} flagCount={0} />
        <div className="nav-spacer" />
        <NavList items={FOOT} flagCount={0} />
        <div className="privacy-note" title="Wellstub has no network access.">
          <span aria-hidden="true">🔒</span> Stays on this computer
        </div>
      </nav>
      <main>
        <View />
      </main>
      <div className="toasts" aria-live="polite">
        {toasts.map((t) => (
          <div
            key={t.id}
            className={`toast toast-${t.kind}`}
            role={t.kind === "error" ? "alert" : "status"}
          >
            <span>{t.text}</span>
            <button className="icon-btn" aria-label="Dismiss" onClick={() => dismissToast(t.id)}>
              ×
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}
