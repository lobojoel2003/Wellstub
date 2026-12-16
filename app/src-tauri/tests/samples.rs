//! End to end: run the real extractor over `samples/`, store everything, analyze, and
//! check that exactly the planted problems are flagged.
//!
//! Needs `wellstub-extract` (or `python3 -m wellstub_parsers`); skipped otherwise.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use wellstub_lib::{analysis, db, extractor::Extractor, ingest, ledger, settings::Settings};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            files(&p, out);
        } else if matches!(p.extension().and_then(|e| e.to_str()), Some("pdf" | "csv")) {
            out.push(p);
        }
    }
}

#[test]
fn sample_statements_produce_the_planted_flags() {
    let Some(ex) = Extractor::locate().filter(|e| e.version().is_ok()) else {
        eprintln!("skipping: wellstub-extract not available");
        return;
    };
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../samples");
    let mut paths = vec![];
    files(&samples, &mut paths);
    assert_eq!(paths.len(), 47, "sample files");

    let mut conn = db::open_in_memory().unwrap();
    let mut outcomes = vec![];
    ex.parse_files(&paths, |r| {
        outcomes.push(ingest::ingest(&mut conn, &r).unwrap())
    })
    .unwrap();
    let failed: Vec<_> = outcomes.iter().filter(|o| o.status != "imported").collect();
    assert!(failed.is_empty(), "{failed:#?}");

    let summary = analysis::run(&mut conn, &Settings::default()).unwrap();
    let flags = ledger::flags(&conn, false).unwrap();
    let mut by_rule: BTreeMap<&str, Vec<&ledger::FlagRow>> = BTreeMap::new();
    for f in &flags {
        by_rule.entry(f.rule.as_str()).or_default().push(f);
    }
    for f in &flags {
        eprintln!(
            "[{}] {} | {}",
            f.rule,
            f.title,
            f.period.as_deref().unwrap_or("")
        );
    }
    let counts: BTreeMap<&str, usize> = by_rule.iter().map(|(k, v)| (*k, v.len())).collect();
    let expected: BTreeMap<&str, usize> = [
        ("check_mismatch", 1),
        ("decimal_changed", 1),
        ("deduction_creep", 1),
        ("deduction_jump", 1),
        ("deduction_new", 1),
        ("form1099_mismatch", 1),
        ("math_error", 1),
        ("missing_month", 1),
        ("payment_mismatch", 1),
        ("price_outlier", 1),
    ]
    .into_iter()
    .collect();
    assert_eq!(counts, expected);
    assert_eq!(summary.active, flags.len());

    let dec = by_rule["decimal_changed"][0];
    assert_eq!(dec.well_name.as_deref(), Some("BUTTE STATE 3-16H"));
    assert_eq!(dec.period.as_deref(), Some("2025-09"));
    let missing = by_rule["missing_month"][0];
    assert_eq!(missing.well_name.as_deref(), Some("NORDBY 15-22H"));
    assert_eq!(missing.period.as_deref(), Some("2025-11"));
    assert!(by_rule["check_mismatch"][0].title.contains("$12.40"));
    assert!(by_rule["payment_mismatch"][0]
        .title
        .contains("$100.00 short"));
    assert!(by_rule["form1099_mismatch"][0]
        .title
        .contains("over-reports by $1,842.17"));
    assert!(by_rule["deduction_new"][0].title.contains("Marketing Fee"));
    assert_eq!(
        by_rule["deduction_new"][0].period.as_deref(),
        Some("2025-08")
    );

    // One operator per company even though the 1099 spells the name differently.
    let ops = ledger::operators(&conn).unwrap();
    assert_eq!(ops.len(), 3);
    let taxes = ledger::tax_years(&conn, &Settings::default()).unwrap();
    let statuses: Vec<(&str, &str)> = taxes
        .iter()
        .filter(|t| t.tax_year == 2025)
        .map(|t| (t.operator_name.as_str(), t.status.as_str()))
        .collect();
    assert_eq!(
        statuses.iter().filter(|(_, s)| *s == "match").count(),
        2,
        "{statuses:?}"
    );

    let ov = ledger::overview(&conn).unwrap();
    assert_eq!(ov.counts.wells, 7);
    assert_eq!(ov.counts.statements, 63);
    assert_eq!(ov.first_month.as_deref(), Some("2025-01"));
    assert_eq!(ov.latest_month.as_deref(), Some("2026-09"));
}
