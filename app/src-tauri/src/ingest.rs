//! Store one extractor result in the ledger, in a single transaction.

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use crate::error::Result;
use crate::extractor::{Document, ExtractResult, LineDoc, StatementDoc};
use crate::util::{now_iso, operator_key, well_key};

#[derive(Debug, Clone, Serialize, Default)]
pub struct FileOutcome {
    pub file_name: String,
    pub path: String,
    /// `imported`, `duplicate`, `nothing_new` or `failed`.
    pub status: String,
    pub parser_id: Option<String>,
    pub parser_name: Option<String>,
    pub message: Option<String>,
    pub statements: usize,
    pub lines: usize,
    pub tax_forms: usize,
    pub deposits: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

fn is_mixed_case(s: &str) -> bool {
    s.chars().any(|c| c.is_lowercase()) && s.chars().any(|c| c.is_uppercase())
}

/// Find the operator a printed name refers to, creating it on first sight.
pub fn resolve_operator(tx: &Connection, name: &str) -> Result<i64> {
    let name = name.trim();
    let name = if name.is_empty() {
        "Unknown operator"
    } else {
        name
    };
    let key = operator_key(name);
    let existing: Option<(i64, String)> = tx
        .query_row(
            "SELECT o.id, o.name FROM operator_aliases a JOIN operators o ON o.id = a.operator_id
             WHERE a.match_key = ?1",
            [&key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((id, current)) = existing {
        // Prefer "Sample Butte Energy, Inc." over "SAMPLE BUTTE ENERGY INC." for display.
        if !is_mixed_case(&current) && is_mixed_case(name) {
            tx.execute(
                "UPDATE operators SET name = ?1 WHERE id = ?2",
                params![name, id],
            )?;
        }
        return Ok(id);
    }
    tx.execute("INSERT INTO operators (name) VALUES (?1)", [name])?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO operator_aliases (match_key, operator_id) VALUES (?1, ?2)",
        params![key, id],
    )?;
    Ok(id)
}

fn resolve_well(tx: &Transaction, operator_id: i64, line: &LineDoc) -> Result<i64> {
    let key = well_key(line.property_no.as_deref(), line.well_name.as_deref());
    let name = line
        .well_name
        .clone()
        .or_else(|| line.property_no.clone().map(|p| format!("Property {p}")))
        .unwrap_or_else(|| "Unknown well".into());
    let existing: Option<i64> = tx
        .query_row(
            "SELECT id FROM wells WHERE operator_id = ?1 AND well_key = ?2",
            params![operator_id, key],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        tx.execute(
            "UPDATE wells SET
                api_no = COALESCE(api_no, ?2),
                county = COALESCE(county, ?3),
                state  = COALESCE(state, ?4)
             WHERE id = ?1",
            params![id, line.api_no, line.county, line.state],
        )?;
        return Ok(id);
    }
    tx.execute(
        "INSERT INTO wells (operator_id, well_key, property_no, name, api_no, county, state)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            operator_id,
            key,
            line.property_no,
            name,
            line.api_no,
            line.county,
            line.state
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

fn insert_statement(
    tx: &Transaction,
    source_id: i64,
    sha: &str,
    index: usize,
    st: &StatementDoc,
    out: &mut FileOutcome,
) -> Result<()> {
    let operator_id = resolve_operator(tx, &st.operator_name)?;
    if let Some(no) = st.owner_no.as_deref().filter(|s| !s.is_empty()) {
        tx.execute(
            "UPDATE operators SET owner_no = COALESCE(owner_no, ?1) WHERE id = ?2",
            params![no, operator_id],
        )?;
    }
    let dedupe_key = match (&st.check_no, &st.check_date) {
        (Some(no), date) if !no.is_empty() => {
            format!("{operator_id}|{no}|{}", date.as_deref().unwrap_or(""))
        }
        _ => format!("{sha}|{index}"),
    };
    let inserted = tx.execute(
        "INSERT OR IGNORE INTO statements
            (source_id, operator_id, owner_name, owner_no, check_no, check_date, check_amount, dedupe_key)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            source_id,
            operator_id,
            st.owner_name,
            st.owner_no,
            st.check_no,
            st.check_date,
            st.check_amount,
            dedupe_key
        ],
    )?;
    if inserted == 0 {
        out.skipped += 1;
        return Ok(());
    }
    let statement_id = tx.last_insert_rowid();
    out.statements += 1;

    let mut line_stmt = tx.prepare_cached(
        "INSERT INTO lines (statement_id, well_id, prod_month, product, interest_type, decimal,
            volume, unit, price, gross_value, owner_gross, owner_taxes, owner_deductions,
            owner_net, page, raw)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
    )?;
    let mut charge_stmt = tx.prepare_cached(
        "INSERT INTO charges (line_id, kind, category, label, amount) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for line in &st.lines {
        let well_id = resolve_well(tx, operator_id, line)?;
        line_stmt.execute(params![
            statement_id,
            well_id,
            line.prod_month,
            line.product,
            line.interest_type,
            line.decimal,
            line.volume,
            line.unit,
            line.price,
            line.gross_value,
            line.owner_gross,
            line.owner_taxes,
            line.owner_deductions,
            line.owner_net,
            line.page,
            line.raw
        ])?;
        let line_id = tx.last_insert_rowid();
        for c in &line.charges {
            charge_stmt.execute(params![line_id, c.kind, c.category, c.label, c.amount])?;
        }
        out.lines += 1;
    }
    Ok(())
}

pub fn ingest(conn: &mut Connection, r: &ExtractResult) -> Result<FileOutcome> {
    let mut out = FileOutcome {
        file_name: r.source.file_name.clone(),
        path: r.source.path.clone(),
        parser_id: r.parser.as_ref().map(|p| p.id.clone()),
        parser_name: r.parser.as_ref().map(|p| p.name.clone()),
        warnings: r.warnings.clone(),
        ..Default::default()
    };
    out.warnings.extend(
        r.plugin_errors
            .iter()
            .map(|e| format!("Parser plugin problem: {e}")),
    );

    let (true, Some(parser), Some(sha)) = (r.ok, r.parser.as_ref(), r.source.sha256.as_deref())
    else {
        out.status = "failed".into();
        out.message = Some(
            r.error
                .as_ref()
                .map(|e| e.message.clone())
                .unwrap_or_else(|| "The extractor did not return a result.".into()),
        );
        return Ok(out);
    };

    let already: Option<String> = conn
        .query_row(
            "SELECT imported_at FROM sources WHERE sha256 = ?1",
            [sha],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(when) = already {
        out.status = "duplicate".into();
        out.message = Some(format!(
            "This exact file was already imported on {}.",
            when.replace('T', " at ")
        ));
        return Ok(out);
    }

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO sources (sha256, file_name, original_path, kind, pages, parser_id,
            parser_name, parser_version, confidence, warnings, imported_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            sha,
            r.source.file_name,
            r.source.path,
            r.source.kind.as_deref().unwrap_or("unknown"),
            r.source.pages,
            parser.id,
            parser.name,
            parser.version,
            parser.confidence,
            serde_json::to_string(&r.warnings)?,
            now_iso()
        ],
    )?;
    let source_id = tx.last_insert_rowid();

    for (index, doc) in r.documents.iter().enumerate() {
        match doc {
            Document::Statement(st) => insert_statement(&tx, source_id, sha, index, st, &mut out)?,
            Document::TaxForm(t) => {
                let operator_id = resolve_operator(&tx, &t.payer_name)?;
                let n = tx.execute(
                    "INSERT OR IGNORE INTO tax_forms (source_id, operator_id, form, tax_year,
                        royalties, federal_withheld, state_withheld, payer_tin, recipient_name)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        source_id,
                        operator_id,
                        t.form,
                        t.tax_year,
                        t.royalties,
                        t.federal_withheld,
                        t.state_withheld,
                        t.payer_tin,
                        t.recipient_name
                    ],
                )?;
                if n == 0 {
                    out.skipped += 1;
                    out.warnings.push(format!(
                        "A {} from {} for {} is already loaded. Delete the earlier file on the \
                         Import page to replace it with this one.",
                        t.form, t.payer_name, t.tax_year
                    ));
                } else {
                    out.tax_forms += 1;
                }
            }
            Document::Deposits(d) => {
                let mut stmt = tx.prepare_cached(
                    "INSERT OR IGNORE INTO deposits (source_id, date, amount, payer, reference, check_no)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )?;
                for dep in &d.deposits {
                    let n = stmt.execute(params![
                        source_id,
                        dep.date,
                        dep.amount,
                        dep.payer,
                        dep.reference,
                        dep.check_no
                    ])?;
                    if n == 0 {
                        out.skipped += 1;
                    } else {
                        out.deposits += 1;
                    }
                }
            }
        }
    }

    if out.statements + out.tax_forms + out.deposits == 0 {
        tx.rollback()?;
        out.status = "nothing_new".into();
        out.message = Some(format!(
            "Everything in this file ({} item{}) was already imported from another file.",
            out.skipped,
            if out.skipped == 1 { "" } else { "s" }
        ));
        return Ok(out);
    }
    tx.commit()?;
    out.status = "imported".into();
    let mut parts = vec![];
    if out.statements > 0 {
        parts.push(format!(
            "{} statement{} ({} lines)",
            out.statements,
            if out.statements == 1 { "" } else { "s" },
            out.lines
        ));
    }
    if out.tax_forms > 0 {
        parts.push(format!(
            "{} tax form{}",
            out.tax_forms,
            if out.tax_forms == 1 { "" } else { "s" }
        ));
    }
    if out.deposits > 0 {
        parts.push(format!(
            "{} deposit{}",
            out.deposits,
            if out.deposits == 1 { "" } else { "s" }
        ));
    }
    let mut msg = format!("Imported {}", parts.join(", "));
    if out.skipped > 0 {
        msg.push_str(&format!("; skipped {} already loaded", out.skipped));
    }
    msg.push('.');
    out.message = Some(msg);
    Ok(out)
}

/// Delete an imported file and everything that came from it.
pub fn delete_source(conn: &Connection, source_id: i64) -> Result<bool> {
    let n = conn.execute("DELETE FROM sources WHERE id = ?1", [source_id])?;
    crate::db::prune_orphans(conn)?;
    Ok(n > 0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::db;
    use crate::extractor::ExtractResult;

    pub fn statement_json(
        sha: &str,
        operator: &str,
        check_no: &str,
        check_date: &str,
        lines: &str,
    ) -> String {
        format!(
            r#"{{"ok":true,"source":{{"path":"/t/{sha}.csv","file_name":"{sha}.csv","sha256":"{sha}","kind":"csv"}},
            "parser":{{"id":"generic-table","name":"Generic","version":"1.0.0","confidence":0.7}},
            "documents":[{{"kind":"statement","operator_name":"{operator}","owner_name":"O","owner_no":"9",
              "check_no":"{check_no}","check_date":"{check_date}","check_amount":null,"lines":[{lines}]}}],
            "warnings":[]}}"#
        )
    }

    pub fn line_json(
        well: &str,
        month: &str,
        product: &str,
        gross: f64,
        ded: f64,
        net: f64,
    ) -> String {
        format!(
            r#"{{"prod_month":"{month}","product":"{product}","property_no":"{well}","well_name":"WELL {well}",
              "interest_type":"RI","decimal":0.01,"volume":100.0,"unit":"BBL","price":{gross},
              "gross_value":{gv},"owner_gross":{gross},"owner_taxes":0.0,"owner_deductions":{ded},
              "owner_net":{net},"charges":[{{"kind":"deduction","category":"gathering","label":"Gathering","amount":{ded}}}]}}"#,
            gv = gross * 100.0
        )
    }

    pub fn load(conn: &mut Connection, json: &str) -> FileOutcome {
        let r: ExtractResult = serde_json::from_str(json).unwrap();
        ingest(conn, &r).unwrap()
    }

    #[test]
    fn imports_and_detects_duplicates() {
        let mut conn = db::open_in_memory().unwrap();
        let json = statement_json(
            "a1",
            "Acme Oil, Inc.",
            "100",
            "2025-03-01",
            &line_json("1", "2025-01", "oil", 10.0, 1.0, 9.0),
        );
        let out = load(&mut conn, &json);
        assert_eq!(out.status, "imported");
        assert_eq!((out.statements, out.lines), (1, 1));
        assert_eq!(load(&mut conn, &json).status, "duplicate");

        // Same statement from another file (e.g. the CSV of a PDF already loaded).
        let again = statement_json(
            "b2",
            "ACME OIL INC",
            "100",
            "2025-03-01",
            &line_json("1", "2025-01", "oil", 10.0, 1.0, 9.0),
        );
        let out = load(&mut conn, &again);
        assert_eq!(out.status, "nothing_new");
        let operators: i64 = conn
            .query_row("SELECT COUNT(*) FROM operators", [], |r| r.get(0))
            .unwrap();
        assert_eq!(operators, 1);
        let name: String = conn
            .query_row("SELECT name FROM operators", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "Acme Oil, Inc.");
    }

    #[test]
    fn failed_results_are_reported() {
        let mut conn = db::open_in_memory().unwrap();
        let json = r#"{"ok":false,"source":{"path":"/x.pdf","file_name":"x.pdf"},
            "error":{"code":"unrecognized","message":"No parser recognized x.pdf"}}"#;
        let out = load(&mut conn, json);
        assert_eq!(out.status, "failed");
        assert!(out.message.unwrap().contains("No parser"));
    }

    #[test]
    fn tax_forms_and_deposits() {
        let mut conn = db::open_in_memory().unwrap();
        let json = r#"{"ok":true,"source":{"path":"/f.pdf","file_name":"f.pdf","sha256":"f1","kind":"pdf","pages":1},
          "parser":{"id":"form-1099-misc","name":"1099","version":"1.0.0","confidence":0.95},
          "documents":[{"kind":"tax_form","payer_name":"Acme Oil","tax_year":2025,"royalties":100.0},
                       {"kind":"deposits","deposits":[{"date":"2025-03-03","amount":9.0,"payer":"ACME","reference":"CHECK 100","check_no":"100"}]}],
          "warnings":[]}"#;
        let out = load(&mut conn, json);
        assert_eq!((out.tax_forms, out.deposits), (1, 1));
        let dup = json.replace("\"f1\"", "\"f2\"");
        let out = load(&mut conn, &dup);
        assert_eq!(out.status, "nothing_new");
    }

    #[test]
    fn delete_source_prunes_orphans() {
        let mut conn = db::open_in_memory().unwrap();
        load(
            &mut conn,
            &statement_json(
                "a1",
                "Acme",
                "1",
                "2025-03-01",
                &line_json("1", "2025-01", "oil", 10.0, 1.0, 9.0),
            ),
        );
        let id: i64 = conn
            .query_row("SELECT id FROM sources", [], |r| r.get(0))
            .unwrap();
        assert!(delete_source(&conn, id).unwrap());
        for table in ["statements", "lines", "charges", "wells", "operators"] {
            let n: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0, "{table} should be empty");
        }
    }
}
