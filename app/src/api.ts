import { invoke } from "@tauri-apps/api/core";
import type {
  AnalysisSummary,
  AppInfo,
  Flag,
  FlagStatus,
  ImportReport,
  Letter,
  OperatorRow,
  Overview,
  ParserList,
  Settings,
  SourceRow,
  StatementDetail,
  StatementSummary,
  TaxYearRow,
  WellDetail,
  WellSummary,
} from "./types";

/** Typed wrappers for the Rust commands in src-tauri/src/commands.rs. */
export const api = {
  appInfo: (refresh = false) => invoke<AppInfo>("app_info", { refresh }),
  overview: () => invoke<Overview>("overview"),
  listFlags: (includeInactive = false) => invoke<Flag[]>("list_flags", { includeInactive }),
  updateFlag: (id: number, status: FlagStatus, note: string | null) =>
    invoke<void>("update_flag", { id, status, note }),
  listWells: () => invoke<WellSummary[]>("list_wells"),
  wellDetail: (id: number) => invoke<WellDetail>("well_detail", { id }),
  listStatements: () => invoke<StatementSummary[]>("list_statements"),
  statementDetail: (id: number) => invoke<StatementDetail>("statement_detail", { id }),
  taxYears: () => invoke<TaxYearRow[]>("tax_years"),
  listOperators: () => invoke<OperatorRow[]>("list_operators"),
  updateOperator: (operator: OperatorRow) => invoke<number>("update_operator", { operator }),
  operatorLetter: (operatorId: number, flagIds?: number[]) =>
    invoke<Letter>("operator_letter", { operatorId, flagIds: flagIds ?? null }),
  listSources: () => invoke<SourceRow[]>("list_sources"),
  deleteSource: (id: number) => invoke<AnalysisSummary>("delete_source", { id }),
  reanalyze: () => invoke<AnalysisSummary>("reanalyze"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<AnalysisSummary>("save_settings", { settings }),
  resetData: () => invoke<void>("reset_data"),
  importFiles: (paths: string[]) => invoke<ImportReport>("import_files", { paths }),
  loadSamples: () => invoke<ImportReport>("load_samples"),
  listParsers: () => invoke<ParserList>("list_parsers"),
  exportLedgerCsv: (path: string) => invoke<number>("export_ledger_csv", { path }),
  exportFlagsCsv: (path: string) => invoke<number>("export_flags_csv", { path }),
  exportWorkbook: (path: string) => invoke<void>("export_workbook", { path }),
  exportReport: (path: string) => invoke<void>("export_report", { path }),
  exportLetter: (operatorId: number, path: string) =>
    invoke<void>("export_letter", { operatorId, path }),
  exportBackup: (path: string) => invoke<void>("export_backup", { path }),
  restoreBackup: (path: string) => invoke<AnalysisSummary>("restore_backup", { path }),
  openFolder: (which: "parsers" | "data" | "samples") => invoke<void>("open_folder", { which }),
};

export function errorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}
