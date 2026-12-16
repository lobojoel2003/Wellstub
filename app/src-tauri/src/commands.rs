//! The commands the window calls. Thin wrappers over the library modules.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::analysis::{self, AnalysisSummary};
use crate::build_info::{build_info, BuildInfo};
use crate::error::{AppError, Result};
use crate::extractor::{Extractor, ExtractorStatus, ParserList};
use crate::ingest::{self, FileOutcome};
use crate::ledger::{self, Letter, OperatorRow};
use crate::settings::{self, Settings};
use crate::{db, export, AppState};

const SUPPORTED: [&str; 6] = ["pdf", "csv", "tsv", "txt", "xlsx", "xlsm"];

fn with_db<T>(state: &AppState, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
    let mut conn = state
        .db
        .lock()
        .map_err(|_| AppError::Invalid("The database is busy; try again.".into()))?;
    f(&mut conn)
}

fn reanalyze_locked(conn: &mut Connection) -> Result<AnalysisSummary> {
    let s = settings::load(conn)?;
    analysis::run(conn, &s)
}

// ------------------------------------------------------------------ info

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub build: BuildInfo,
    pub data_dir: String,
    pub db_path: String,
    pub parsers_dir: String,
    pub samples_available: bool,
    pub schema_version: i64,
    pub extractor: ExtractorStatus,
    pub start_view: Option<String>,
}

#[tauri::command]
pub async fn app_info(app: AppHandle, refresh: Option<bool>) -> Result<AppInfo> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let status = {
            let mut cached = state.extractor_status.lock().expect("status lock");
            if refresh.unwrap_or(false) || cached.is_none() {
                *state.extractor.lock().expect("extractor lock") = Extractor::locate()
                    .map(|e| e.with_plugin_dir(Some(state.paths.parsers_dir.clone())));
                *cached = Some(match &*state.extractor.lock().expect("extractor lock") {
                    Some(ex) => ex.status(),
                    None => ExtractorStatus {
                        available: false,
                        command: "wellstub-extract".into(),
                        version: None,
                        error: Some(
                            "The statement reader (wellstub-extract) was not found. Reinstall \
                             Wellstub, or for a source build run `pip install -e parsers`."
                                .into(),
                        ),
                    },
                });
            }
            cached.clone().expect("set above")
        };
        let schema_version = with_db(&state, |c| db::schema_version(c))?;
        Ok(AppInfo {
            build: build_info(),
            data_dir: state.paths.data_dir.display().to_string(),
            db_path: state.paths.db_path.display().to_string(),
            parsers_dir: state.paths.parsers_dir.display().to_string(),
            samples_available: state.paths.samples_dir.as_deref().is_some_and(Path::is_dir),
            schema_version,
            extractor: status,
            start_view: std::env::var("WELLSTUB_START_VIEW").ok(),
        })
    })
    .await
    .map_err(|e| AppError::Invalid(e.to_string()))?
}

// ------------------------------------------------------------------ reads

#[tauri::command]
pub fn overview(state: State<'_, AppState>) -> Result<ledger::Overview> {
    with_db(&state, |c| ledger::overview(c))
}

#[tauri::command]
pub fn list_flags(
    state: State<'_, AppState>,
    include_inactive: Option<bool>,
) -> Result<Vec<ledger::FlagRow>> {
    with_db(&state, |c| {
        ledger::flags(c, include_inactive.unwrap_or(false))
    })
}

#[tauri::command]
pub fn update_flag(
    state: State<'_, AppState>,
    id: i64,
    status: String,
    note: Option<String>,
) -> Result<()> {
    with_db(&state, |c| {
        ledger::update_flag(c, id, &status, note.as_deref())
    })
}

#[tauri::command]
pub fn list_wells(state: State<'_, AppState>) -> Result<Vec<ledger::WellSummary>> {
    with_db(&state, |c| ledger::wells(c))
}

#[tauri::command]
pub fn well_detail(state: State<'_, AppState>, id: i64) -> Result<ledger::WellDetail> {
    with_db(&state, |c| ledger::well_detail(c, id))
}

#[tauri::command]
pub fn list_statements(state: State<'_, AppState>) -> Result<Vec<ledger::StatementSummary>> {
    with_db(&state, |c| ledger::statements(c))
}

#[tauri::command]
pub fn statement_detail(state: State<'_, AppState>, id: i64) -> Result<ledger::StatementDetail> {
    with_db(&state, |c| ledger::statement_detail(c, id))
}

#[tauri::command]
pub fn tax_years(state: State<'_, AppState>) -> Result<Vec<ledger::TaxYearRow>> {
    with_db(&state, |c| {
        let s = settings::load(c)?;
        ledger::tax_years(c, &s)
    })
}

#[tauri::command]
pub fn list_operators(state: State<'_, AppState>) -> Result<Vec<OperatorRow>> {
    with_db(&state, |c| ledger::operators(c))
}

#[tauri::command]
pub fn update_operator(state: State<'_, AppState>, operator: OperatorRow) -> Result<i64> {
    with_db(&state, |c| {
        let id = ledger::update_operator(c, &operator)?;
        reanalyze_locked(c)?;
        Ok(id)
    })
}

#[tauri::command]
pub fn operator_letter(
    state: State<'_, AppState>,
    operator_id: i64,
    flag_ids: Option<Vec<i64>>,
) -> Result<Letter> {
    with_db(&state, |c| {
        let s = settings::load(c)?;
        ledger::operator_letter(c, operator_id, &s, flag_ids.as_deref())
    })
}

#[tauri::command]
pub fn list_sources(state: State<'_, AppState>) -> Result<Vec<ledger::SourceRow>> {
    with_db(&state, |c| ledger::sources(c))
}

#[tauri::command]
pub fn delete_source(state: State<'_, AppState>, id: i64) -> Result<AnalysisSummary> {
    with_db(&state, |c| {
        if !ingest::delete_source(c, id)? {
            return Err(AppError::NotFound(format!("Import {id} not found.")));
        }
        reanalyze_locked(c)
    })
}

#[tauri::command]
pub fn reanalyze(state: State<'_, AppState>) -> Result<AnalysisSummary> {
    with_db(&state, reanalyze_locked)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<Settings> {
    with_db(&state, |c| settings::load(c))
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<AnalysisSummary> {
    with_db(&state, |c| {
        settings::save(c, &settings)?;
        reanalyze_locked(c)
    })
}

#[tauri::command]
pub fn reset_data(state: State<'_, AppState>) -> Result<()> {
    with_db(&state, |c| db::reset(c))
}

// ------------------------------------------------------------------ import

#[derive(Debug, Clone, Serialize)]
pub struct ImportProgress {
    pub done: usize,
    pub total: usize,
    pub file_name: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportReport {
    pub files: Vec<FileOutcome>,
    pub analysis: AnalysisSummary,
}

fn is_supported(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SUPPORTED.contains(&e.to_ascii_lowercase().as_str()))
}

/// Files, and the supported files inside folders (recursively), skipping hidden ones.
pub fn expand_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        if depth > 8 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        entries.sort();
        for p in entries {
            let hidden = p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('.'));
            if hidden {
                continue;
            }
            if p.is_dir() {
                walk(&p, out, depth + 1);
            } else if is_supported(&p) {
                out.push(p);
            }
        }
    }
    let mut out = vec![];
    for p in paths {
        if p.is_dir() {
            walk(p, &mut out, 0);
        } else {
            out.push(p.clone());
        }
    }
    out.dedup();
    out
}

pub(crate) fn run_import(app: &AppHandle, files: Vec<PathBuf>) -> Result<ImportReport> {
    let state = app.state::<AppState>();
    let extractor = {
        let mut ex = state.extractor.lock().expect("extractor lock");
        if ex.is_none() {
            *ex = Extractor::locate()
                .map(|e| e.with_plugin_dir(Some(state.paths.parsers_dir.clone())));
        }
        ex.clone()
    };
    let total = files.len();
    let mut outcomes: Vec<FileOutcome> = Vec::with_capacity(total);
    let mut to_parse = vec![];
    for f in files {
        if is_supported(&f) {
            to_parse.push(f);
        } else {
            outcomes.push(FileOutcome {
                file_name: f
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                path: f.display().to_string(),
                status: "failed".into(),
                message: Some(
                    "Not a statement file. Wellstub reads PDF, CSV, TSV, TXT and XLSX.".into(),
                ),
                ..Default::default()
            });
        }
    }
    let Some(extractor) = extractor else {
        return Err(AppError::Extractor(
            "The statement reader (wellstub-extract) was not found, so files cannot be read. \
             See About for details."
                .into(),
        ));
    };
    let mut ingest_err: Option<AppError> = None;
    extractor.parse_files(&to_parse, |result| {
        if ingest_err.is_some() {
            return;
        }
        let outcome = with_db(&state, |c| ingest::ingest(c, &result));
        match outcome {
            Ok(o) => {
                let _ = app.emit(
                    "import-progress",
                    ImportProgress {
                        done: outcomes.len() + 1,
                        total,
                        file_name: o.file_name.clone(),
                        status: o.status.clone(),
                    },
                );
                outcomes.push(o);
            }
            Err(e) => ingest_err = Some(e),
        }
    })?;
    if let Some(e) = ingest_err {
        return Err(e);
    }
    let analysis = with_db(&state, reanalyze_locked)?;
    Ok(ImportReport {
        files: outcomes,
        analysis,
    })
}

#[tauri::command]
pub async fn import_files(app: AppHandle, paths: Vec<String>) -> Result<ImportReport> {
    let files = expand_paths(&paths.into_iter().map(PathBuf::from).collect::<Vec<_>>());
    if files.is_empty() {
        return Err(AppError::Invalid(
            "No statement files found (PDF, CSV, TSV, TXT or XLSX).".into(),
        ));
    }
    tauri::async_runtime::spawn_blocking(move || run_import(&app, files))
        .await
        .map_err(|e| AppError::Invalid(e.to_string()))?
}

#[tauri::command]
pub async fn load_samples(app: AppHandle) -> Result<ImportReport> {
    let dir = app
        .state::<AppState>()
        .paths
        .samples_dir
        .clone()
        .filter(|d| d.is_dir())
        .ok_or_else(|| AppError::NotFound("The sample statements are not installed.".into()))?;
    let files = expand_paths(&[dir]);
    tauri::async_runtime::spawn_blocking(move || run_import(&app, files))
        .await
        .map_err(|e| AppError::Invalid(e.to_string()))?
}

#[tauri::command]
pub async fn list_parsers(app: AppHandle) -> Result<ParserList> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let ex = state.extractor.lock().expect("extractor lock").clone();
        match ex.or_else(|| {
            Extractor::locate().map(|e| e.with_plugin_dir(Some(state.paths.parsers_dir.clone())))
        }) {
            Some(ex) => ex.list_parsers(),
            None => Err(AppError::Extractor(
                "The statement reader (wellstub-extract) was not found.".into(),
            )),
        }
    })
    .await
    .map_err(|e| AppError::Invalid(e.to_string()))?
}

// ------------------------------------------------------------------ exports

#[tauri::command]
pub fn export_ledger_csv(state: State<'_, AppState>, path: String) -> Result<usize> {
    with_db(&state, |c| export::ledger_csv(c, Path::new(&path)))
}

#[tauri::command]
pub fn export_flags_csv(state: State<'_, AppState>, path: String) -> Result<usize> {
    with_db(&state, |c| export::flags_csv(c, Path::new(&path)))
}

#[tauri::command]
pub fn export_workbook(state: State<'_, AppState>, path: String) -> Result<()> {
    with_db(&state, |c| {
        let s = settings::load(c)?;
        export::workbook(c, &s, Path::new(&path))
    })
}

#[tauri::command]
pub fn export_report(state: State<'_, AppState>, path: String) -> Result<()> {
    with_db(&state, |c| {
        let s = settings::load(c)?;
        export::report_file(c, &s, Path::new(&path))
    })
}

#[tauri::command]
pub fn export_letter(state: State<'_, AppState>, operator_id: i64, path: String) -> Result<()> {
    with_db(&state, |c| {
        let s = settings::load(c)?;
        export::letter_file(c, operator_id, &s, Path::new(&path))
    })
}

#[tauri::command]
pub fn export_backup(state: State<'_, AppState>, path: String) -> Result<()> {
    with_db(&state, |c| export::backup(c, Path::new(&path)))
}

#[tauri::command]
pub fn restore_backup(state: State<'_, AppState>, path: String) -> Result<AnalysisSummary> {
    let src = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| AppError::Invalid("That file is not a Wellstub backup.".into()))?;
    let version = db::schema_version(&src)
        .map_err(|_| AppError::Invalid("That file is not a Wellstub backup.".into()))?;
    let has_tables: i64 = src
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('sources','statements','lines')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if version < 1 || has_tables != 3 {
        return Err(AppError::Invalid(
            "That file is not a Wellstub backup.".into(),
        ));
    }
    if version > db::SCHEMA_VERSION {
        return Err(AppError::Invalid(
            "That backup was made by a newer Wellstub. Update Wellstub to restore it.".into(),
        ));
    }
    with_db(&state, |c| {
        {
            let backup = rusqlite::backup::Backup::new(&src, c)?;
            backup.run_to_completion(256, std::time::Duration::from_millis(0), None)?;
        }
        db::migrate(c)?;
        c.pragma_update(None, "foreign_keys", "ON")?;
        reanalyze_locked(c)
    })
}

// ------------------------------------------------------------------ folders

#[tauri::command]
pub fn open_folder(app: AppHandle, which: String) -> Result<()> {
    let state = app.state::<AppState>();
    let dir = match which.as_str() {
        "parsers" => state.paths.parsers_dir.clone(),
        "data" => state.paths.data_dir.clone(),
        "samples" => state
            .paths
            .samples_dir
            .clone()
            .ok_or_else(|| AppError::NotFound("Samples are not installed.".into()))?,
        other => return Err(AppError::Invalid(format!("Unknown folder '{other}'."))),
    };
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| AppError::Invalid(format!("Could not open {}: {e}", dir.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_folders_and_filters_types() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        for name in ["a.pdf", "b.CSV", "c.docx", ".hidden.pdf"] {
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        std::fs::write(sub.join("d.xlsx"), b"x").unwrap();
        let got = expand_paths(&[dir.path().to_path_buf()]);
        let names: Vec<String> = got
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["a.pdf", "b.CSV", "d.xlsx"]);
        // An explicit file is kept even if unsupported, so it can be reported.
        let explicit = expand_paths(&[dir.path().join("c.docx")]);
        assert_eq!(explicit.len(), 1);
    }
}
