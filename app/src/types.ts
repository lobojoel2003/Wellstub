// Mirrors the Rust structs the commands return (src-tauri/src/ledger.rs and friends).

export type Severity = "high" | "medium" | "low";
export type FlagStatus = "open" | "asked" | "resolved" | "dismissed";

export interface BuildInfo {
  version: string;
  build_number: string;
  commit: string;
  build_date: string;
  target: string;
  full_version: string;
}

export interface ExtractorStatus {
  available: boolean;
  command: string;
  version: string | null;
  error: string | null;
}

export interface AppInfo {
  build: BuildInfo;
  data_dir: string;
  db_path: string;
  parsers_dir: string;
  samples_available: boolean;
  schema_version: number;
  extractor: ExtractorStatus;
  start_view: string | null;
}

export interface Totals {
  gross: number;
  taxes: number;
  deductions: number;
  net: number;
  deduction_share: number | null;
}

export interface MonthTotals {
  month: string;
  gross: number;
  taxes: number;
  deductions: number;
  net: number;
}

export interface SharePoint {
  month: string;
  gross: number;
  deductions: number;
  share: number | null;
}

export interface OperatorSeries {
  operator_id: number;
  name: string;
  points: SharePoint[];
  net: number;
  latest_share: number | null;
}

export interface FlagCounts {
  high: number;
  medium: number;
  low: number;
  open: number;
  asked: number;
  resolved: number;
}

export interface Counts {
  operators: number;
  wells: number;
  statements: number;
  sources: number;
  tax_forms: number;
  deposits: number;
}

export interface Overview {
  has_data: boolean;
  first_month: string | null;
  latest_month: string | null;
  totals: Totals;
  trailing: Totals;
  prior: Totals;
  monthly: MonthTotals[];
  operators: OperatorSeries[];
  flag_counts: FlagCounts;
  top_flags: Flag[];
  counts: Counts;
}

export interface Flag {
  id: number;
  rule: string;
  rule_label: string;
  severity: Severity;
  status: FlagStatus;
  active: boolean;
  operator_id: number | null;
  operator_name: string | null;
  operator_email: string | null;
  well_id: number | null;
  well_name: string | null;
  statement_id: number | null;
  check_no: string | null;
  period: string | null;
  title: string;
  detail: string;
  question: string;
  evidence: Record<string, unknown>;
  note: string | null;
  first_seen: string;
  updated_at: string;
}

export interface WellSummary {
  id: number;
  operator_id: number;
  operator_name: string;
  property_no: string | null;
  name: string;
  county: string | null;
  state: string | null;
  api_no: string | null;
  first_month: string | null;
  last_month: string | null;
  months: number;
  products: string[];
  latest_decimal: number | null;
  gross: number;
  taxes: number;
  deductions: number;
  net: number;
  deduction_share: number | null;
  open_flags: number;
  net_by_month: number[];
}

export interface WellMonth {
  month: string;
  gross: number;
  taxes: number;
  deductions: number;
  net: number;
  deduction_share: number | null;
  decimal: number | null;
  oil_volume: number;
  gas_volume: number;
  ngl_volume: number;
  oil_price: number | null;
  gas_price: number | null;
}

export interface LedgerRow {
  line_id: number;
  statement_id: number;
  check_no: string | null;
  check_date: string | null;
  month: string;
  product: string;
  interest_type: string;
  decimal: number | null;
  volume: number | null;
  unit: string | null;
  price: number | null;
  gross_value: number | null;
  owner_gross: number | null;
  taxes: number | null;
  deductions: number | null;
  net: number | null;
}

export interface CategoryTotal {
  kind: string;
  category: string;
  label: string;
  amount: number;
}

export interface WellDetail {
  well: WellSummary;
  months: WellMonth[];
  rows: LedgerRow[];
  charges: CategoryTotal[];
  flags: Flag[];
}

export interface StatementSummary {
  id: number;
  operator_id: number;
  operator_name: string;
  owner_name: string | null;
  owner_no: string | null;
  check_no: string | null;
  check_date: string | null;
  check_amount: number | null;
  lines_total: number;
  gross: number;
  deductions: number;
  taxes: number;
  difference: number | null;
  line_count: number;
  well_count: number;
  first_month: string | null;
  last_month: string | null;
  source_id: number;
  source_file: string;
  parser_name: string;
  deposit_date: string | null;
  deposit_amount: number | null;
  open_flags: number;
}

export interface ChargeItem {
  kind: string;
  category: string;
  label: string;
  amount: number;
}

export interface StatementLine {
  id: number;
  well_id: number;
  well_name: string;
  property_no: string | null;
  month: string;
  product: string;
  interest_type: string;
  decimal: number | null;
  volume: number | null;
  unit: string | null;
  price: number | null;
  gross_value: number | null;
  owner_gross: number | null;
  taxes: number | null;
  deductions: number | null;
  net: number | null;
  page: number | null;
  charges: ChargeItem[];
}

export interface StatementDetail {
  summary: StatementSummary;
  lines: StatementLine[];
  flags: Flag[];
}

export interface TaxYearRow {
  operator_id: number;
  operator_name: string;
  tax_year: number;
  form: string | null;
  reported: number | null;
  federal_withheld: number | null;
  state_withheld: number | null;
  ledger_gross: number;
  ledger_taxes: number;
  ledger_deductions: number;
  ledger_net: number;
  statements: number;
  difference: number | null;
  status: "match" | "mismatch" | "no_form" | "no_statements";
  matched_basis: "gross" | "after_deductions" | "net" | null;
}

export interface OperatorRow {
  id: number;
  name: string;
  contact_name: string | null;
  contact_email: string | null;
  contact_phone: string | null;
  address: string | null;
  owner_no: string | null;
  notes: string | null;
  statements: number;
  wells: number;
  first_check: string | null;
  last_check: string | null;
  net: number;
  open_flags: number;
}

export interface Letter {
  operator_id: number;
  operator_name: string;
  to: string | null;
  subject: string;
  body: string;
  flag_ids: number[];
}

export interface SourceRow {
  id: number;
  file_name: string;
  original_path: string | null;
  kind: string;
  pages: number | null;
  parser_id: string;
  parser_name: string;
  parser_version: string;
  confidence: number | null;
  warnings: string[];
  imported_at: string;
  statements: number;
  lines: number;
  tax_forms: number;
  deposits: number;
}

export interface ParserInfo {
  id: string;
  name: string;
  version: string;
  description: string;
  file_types: string[];
  operators: string[];
  origin: "builtin" | "package" | "folder";
  location: string | null;
}

export interface ParserList {
  parsers: ParserInfo[];
  load_errors: string[];
}

export interface FileOutcome {
  file_name: string;
  path: string;
  status: "imported" | "duplicate" | "nothing_new" | "failed";
  parser_id: string | null;
  parser_name: string | null;
  message: string | null;
  statements: number;
  lines: number;
  tax_forms: number;
  deposits: number;
  skipped: number;
  warnings: string[];
}

export interface AnalysisSummary {
  active: number;
  new: number;
  open: number;
}

export interface ImportReport {
  files: FileOutcome[];
  analysis: AnalysisSummary;
}

export interface ImportProgress {
  done: number;
  total: number;
  file_name: string;
  status: string;
}

export interface Settings {
  deduction_jump_points: number;
  deduction_alert_share: number;
  deduction_creep_points: number;
  check_tolerance: number;
  math_tolerance_pct: number;
  price_outlier_pct: number;
  tax1099_tolerance: number;
  stopped_after_months: number;
  owner_name: string;
  theme: "system" | "light" | "dark";
}
