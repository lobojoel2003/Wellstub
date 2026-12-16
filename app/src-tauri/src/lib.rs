//! Wellstub: reads oil and gas royalty statements and flags changes.
//!
//! Copyright (C) 2026 Wellstub contributors
//!
//! This program is free software: you can redistribute it and/or modify it under the
//! terms of the GNU General Public License as published by the Free Software Foundation,
//! either version 3 of the License, or (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful, but WITHOUT ANY
//! WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A
//! PARTICULAR PURPOSE. See the GNU General Public License for more details.

pub mod analysis;
pub mod build_info;
mod commands;
pub mod db;
pub mod error;
pub mod export;
pub mod extractor;
pub mod ingest;
pub mod ledger;
pub mod settings;
pub mod util;

use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::Connection;
use tauri::path::BaseDirectory;
use tauri::Manager;

use crate::extractor::{Extractor, ExtractorStatus};

pub struct Paths {
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub parsers_dir: PathBuf,
    pub samples_dir: Option<PathBuf>,
}

pub struct AppState {
    pub db: Mutex<Connection>,
    pub paths: Paths,
    pub extractor: Mutex<Option<Extractor>>,
    pub extractor_status: Mutex<Option<ExtractorStatus>>,
}

const PARSERS_README: &str = "Wellstub parser plugins\n\
=======================\n\n\
Put community parser files (*.py) in this folder and Wellstub will use them the\n\
next time you import. A parser teaches Wellstub one operator's statement layout.\n\n\
Only add parsers from people you trust: a parser is a small Python program and\n\
runs on your computer with your permissions.\n\n\
How to write one: https://github.com/lobojoel2003/Wellstub/blob/main/docs/writing-a-parser.md\n";

fn resolve_paths(app: &tauri::App) -> Result<Paths, Box<dyn std::error::Error>> {
    let data_dir = match std::env::var_os("WELLSTUB_DATA_DIR") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => app.path().app_data_dir()?,
    };
    std::fs::create_dir_all(&data_dir)?;
    let parsers_dir = data_dir.join("parsers");
    std::fs::create_dir_all(&parsers_dir)?;
    let readme = parsers_dir.join("README.txt");
    if !readme.exists() {
        std::fs::write(&readme, PARSERS_README)?;
    }
    let samples_dir = std::env::var_os("WELLSTUB_SAMPLES_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            app.path()
                .resolve("samples", BaseDirectory::Resource)
                .ok()
                .filter(|p| p.is_dir())
        })
        .or_else(|| {
            // Running from a source checkout.
            let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../samples");
            dev.is_dir().then_some(dev)
        });
    Ok(Paths {
        db_path: data_dir.join("wellstub.sqlite3"),
        data_dir,
        parsers_dir,
        samples_dir,
    })
}

/// Paths given with `--import PATH` or `--import=PATH`.
pub fn import_args(args: impl Iterator<Item = String>) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut args = args.peekable();
    while let Some(a) = args.next() {
        if a == "--import" {
            if let Some(p) = args.next() {
                out.push(PathBuf::from(p));
            }
        } else if let Some(p) = a.strip_prefix("--import=") {
            out.push(PathBuf::from(p));
        }
    }
    out
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let paths = resolve_paths(app)?;
            let conn = db::open(&paths.db_path)?;
            app.manage(AppState {
                db: Mutex::new(conn),
                paths,
                extractor: Mutex::new(None),
                extractor_status: Mutex::new(None),
            });
            // `wellstub --import PATH [--import PATH ...]` imports files or folders before the
            // window opens, for scripted or scheduled imports.
            let to_import = import_args(std::env::args().skip(1));
            if !to_import.is_empty() {
                let files = commands::expand_paths(&to_import);
                match commands::run_import(app.handle(), files) {
                    Ok(report) => {
                        for f in &report.files {
                            println!(
                                "{:<12} {}  {}",
                                f.status,
                                f.file_name,
                                f.message.as_deref().unwrap_or("")
                            );
                        }
                        println!(
                            "{} open flags ({} new)",
                            report.analysis.open, report.analysis.new
                        );
                    }
                    Err(e) => eprintln!("Import failed: {e}"),
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::overview,
            commands::list_flags,
            commands::update_flag,
            commands::list_wells,
            commands::well_detail,
            commands::list_statements,
            commands::statement_detail,
            commands::tax_years,
            commands::list_operators,
            commands::update_operator,
            commands::operator_letter,
            commands::list_sources,
            commands::delete_source,
            commands::reanalyze,
            commands::get_settings,
            commands::save_settings,
            commands::reset_data,
            commands::import_files,
            commands::load_samples,
            commands::list_parsers,
            commands::export_ledger_csv,
            commands::export_flags_csv,
            commands::export_workbook,
            commands::export_report,
            commands::export_letter,
            commands::export_backup,
            commands::restore_backup,
            commands::open_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Wellstub");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_import_arguments() {
        let args = ["--import", "/a", "--other", "--import=/b c", "--import"]
            .iter()
            .map(|s| s.to_string());
        assert_eq!(
            import_args(args),
            vec![PathBuf::from("/a"), PathBuf::from("/b c")]
        );
    }
}
