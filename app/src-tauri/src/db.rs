//! SQLite storage. One file in the app's data folder; schema versions via `PRAGMA user_version`.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::Result;

pub const SCHEMA_VERSION: i64 = 1;

const MIGRATION_1: &str = r#"
CREATE TABLE sources (
    id              INTEGER PRIMARY KEY,
    sha256          TEXT NOT NULL UNIQUE,
    file_name       TEXT NOT NULL,
    original_path   TEXT,
    kind            TEXT NOT NULL,
    pages           INTEGER,
    parser_id       TEXT NOT NULL,
    parser_name     TEXT NOT NULL,
    parser_version  TEXT NOT NULL,
    confidence      REAL,
    warnings        TEXT NOT NULL DEFAULT '[]',
    imported_at     TEXT NOT NULL
);

CREATE TABLE operators (
    id              INTEGER PRIMARY KEY,
    name            TEXT NOT NULL,
    contact_name    TEXT,
    contact_email   TEXT,
    contact_phone   TEXT,
    address         TEXT,
    owner_no        TEXT,
    notes           TEXT
);

-- Every spelling of an operator's name we have seen, normalized, points at one operator.
CREATE TABLE operator_aliases (
    match_key       TEXT PRIMARY KEY,
    operator_id     INTEGER NOT NULL REFERENCES operators(id) ON DELETE CASCADE
);

CREATE TABLE wells (
    id              INTEGER PRIMARY KEY,
    operator_id     INTEGER NOT NULL REFERENCES operators(id) ON DELETE CASCADE,
    well_key        TEXT NOT NULL,
    property_no     TEXT,
    name            TEXT NOT NULL,
    api_no          TEXT,
    county          TEXT,
    state           TEXT,
    UNIQUE (operator_id, well_key)
);

CREATE TABLE statements (
    id              INTEGER PRIMARY KEY,
    source_id       INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    operator_id     INTEGER NOT NULL REFERENCES operators(id) ON DELETE CASCADE,
    owner_name      TEXT,
    owner_no        TEXT,
    check_no        TEXT,
    check_date      TEXT,
    check_amount    REAL,
    dedupe_key      TEXT NOT NULL UNIQUE
);
CREATE INDEX statements_operator ON statements(operator_id, check_date);

CREATE TABLE lines (
    id               INTEGER PRIMARY KEY,
    statement_id     INTEGER NOT NULL REFERENCES statements(id) ON DELETE CASCADE,
    well_id          INTEGER NOT NULL REFERENCES wells(id) ON DELETE CASCADE,
    prod_month       TEXT NOT NULL,
    product          TEXT NOT NULL,
    interest_type    TEXT NOT NULL,
    decimal          REAL,
    volume           REAL,
    unit             TEXT,
    price            REAL,
    gross_value      REAL,
    owner_gross      REAL,
    owner_taxes      REAL,
    owner_deductions REAL,
    owner_net        REAL,
    page             INTEGER,
    raw              TEXT
);
CREATE INDEX lines_well_month ON lines(well_id, prod_month);
CREATE INDEX lines_statement ON lines(statement_id);

CREATE TABLE charges (
    id              INTEGER PRIMARY KEY,
    line_id         INTEGER NOT NULL REFERENCES lines(id) ON DELETE CASCADE,
    kind            TEXT NOT NULL,
    category        TEXT NOT NULL,
    label           TEXT NOT NULL,
    amount          REAL NOT NULL
);
CREATE INDEX charges_line ON charges(line_id);

CREATE TABLE tax_forms (
    id               INTEGER PRIMARY KEY,
    source_id        INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    operator_id      INTEGER NOT NULL REFERENCES operators(id) ON DELETE CASCADE,
    form             TEXT NOT NULL,
    tax_year         INTEGER NOT NULL,
    royalties        REAL NOT NULL,
    federal_withheld REAL,
    state_withheld   REAL,
    payer_tin        TEXT,
    recipient_name   TEXT,
    UNIQUE (operator_id, tax_year, form)
);

CREATE TABLE deposits (
    id              INTEGER PRIMARY KEY,
    source_id       INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    date            TEXT NOT NULL,
    amount          REAL NOT NULL,
    payer           TEXT,
    reference       TEXT,
    check_no        TEXT,
    UNIQUE (date, amount, reference)
);

CREATE TABLE flags (
    id              INTEGER PRIMARY KEY,
    fingerprint     TEXT NOT NULL UNIQUE,
    rule            TEXT NOT NULL,
    severity        TEXT NOT NULL,
    operator_id     INTEGER REFERENCES operators(id) ON DELETE CASCADE,
    well_id         INTEGER REFERENCES wells(id) ON DELETE SET NULL,
    statement_id    INTEGER REFERENCES statements(id) ON DELETE SET NULL,
    period          TEXT,
    title           TEXT NOT NULL,
    detail          TEXT NOT NULL,
    question        TEXT NOT NULL,
    evidence        TEXT NOT NULL DEFAULT '{}',
    status          TEXT NOT NULL DEFAULT 'open',
    note            TEXT,
    active          INTEGER NOT NULL DEFAULT 1,
    first_seen      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE TABLE settings (
    key             TEXT PRIMARY KEY,
    value           TEXT NOT NULL
);
"#;

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    configure(&conn)?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    configure(&conn)?;
    migrate(&conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(())
}

pub fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

pub fn migrate(conn: &Connection) -> Result<()> {
    let version = schema_version(conn)?;
    if version < 1 {
        conn.execute_batch(&format!(
            "BEGIN; {MIGRATION_1} PRAGMA user_version = 1; COMMIT;"
        ))?;
    }
    Ok(())
}

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// Remove wells and operators nothing refers to any more (after a source is deleted).
pub fn prune_orphans(conn: &Connection) -> Result<()> {
    conn.execute(
        "DELETE FROM wells WHERE id NOT IN (SELECT DISTINCT well_id FROM lines)",
        [],
    )?;
    conn.execute(
        "DELETE FROM operators
         WHERE id NOT IN (SELECT operator_id FROM statements)
           AND id NOT IN (SELECT operator_id FROM tax_forms)
           AND COALESCE(contact_email, '') = '' AND COALESCE(contact_phone, '') = ''
           AND COALESCE(contact_name, '') = '' AND COALESCE(notes, '') = ''",
        [],
    )?;
    Ok(())
}

/// Delete every imported record, keeping settings and operator contacts.
pub fn reset(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "BEGIN;
         DELETE FROM flags;
         DELETE FROM sources;
         DELETE FROM wells;
         DELETE FROM operators;
         COMMIT;",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_and_is_idempotent() {
        let conn = open_in_memory().unwrap();
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
        migrate(&conn).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
    }

    #[test]
    fn settings_round_trip() {
        let conn = open_in_memory().unwrap();
        assert_eq!(get_setting(&conn, "x").unwrap(), None);
        set_setting(&conn, "x", "1").unwrap();
        set_setting(&conn, "x", "2").unwrap();
        assert_eq!(get_setting(&conn, "x").unwrap().as_deref(), Some("2"));
    }

    #[test]
    fn file_database_persists() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("w.sqlite3");
        {
            let conn = open(&path).unwrap();
            set_setting(&conn, "k", "v").unwrap();
        }
        let conn = open(&path).unwrap();
        assert_eq!(get_setting(&conn, "k").unwrap().as_deref(), Some("v"));
    }
}
