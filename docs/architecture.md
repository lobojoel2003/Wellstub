# Architecture

```mermaid
flowchart LR
    subgraph Files["Your files"]
        PDF["PDF check stubs"]
        CSV["CSV / Excel exports"]
        T1099["1099-MISC"]
        BANK["Bank deposits"]
    end

    subgraph Sidecar["wellstub-extract (Python, MIT)"]
        SRC["SourceDocument<br/>text lines + word positions<br/>or table rows"]
        REG["Registry<br/>built-in, installed and<br/>folder plugins"]
        PAR["Parser plugins<br/>detect() / parse()"]
        SRC --> REG --> PAR
    end

    subgraph App["Wellstub desktop app (Tauri, GPL)"]
        ING["ingest.rs<br/>dedupe, match operators and wells"]
        DB[("SQLite<br/>wellstub.sqlite3")]
        ANA["analysis.rs<br/>13 checks + questions"]
        LED["ledger.rs<br/>read models"]
        EXP["export.rs<br/>XLSX, CSV, HTML, letters, backup"]
        UI["React UI<br/>charts, flags, letters"]
        ING --> DB
        DB --> ANA --> DB
        DB --> LED --> UI
        DB --> EXP
    end

    Files --> SRC
    PAR -- "JSON lines" --> ING
```

## Pieces

**`parsers/` (`wellstub-parsers`, MIT).** Loads a file once (`source.py`),
offers it to every parser plugin, and prints normalized JSON. Generic parsers
map column headings to fields (`table.py`) and rebuild PDF tables from word
positions (`pdftable.py`) so they work without ruled cells. Frozen with
PyInstaller into the `wellstub-extract` sidecar that ships next to the app, so
owners don't need Python. Users add parsers by dropping `.py` files in the app's
parsers folder, which the app passes as `--plugin-dir`.

**`app/src-tauri/` (Rust).** Runs the sidecar (one process per batch of files,
reading results as they stream), stores them in SQLite, re-runs the checks after
every change, and serves the UI through Tauri commands. No network access: the
content security policy only allows Tauri's IPC.

**`app/src/` (React + TypeScript).** Hash-routed views, hand-written SVG charts
(no chart library), and every chart has a table view.

## Data model

| Table | One row per |
|---|---|
| `sources` | imported file (SHA-256 identifies duplicates) |
| `operators`, `operator_aliases` | payor; every normalized spelling of its name points at it |
| `wells` | operator x property number (or name when no number is printed) |
| `statements` | check stub; `dedupe_key` = operator + check number + date |
| `lines` | well x production month x product x interest type on a statement |
| `charges` | itemized tax or deduction on a line |
| `tax_forms` | operator x tax year x form |
| `deposits` | bank deposit |
| `flags` | check result; `fingerprint` is built from names and months so status and notes survive re-imports |
| `settings` | thresholds, owner name, theme |

Schema changes go through numbered migrations in `db.rs` (`PRAGMA user_version`).

## Build metadata

`build.rs` stamps the binary with the version (from `Cargo.toml`), the CI run
number (`WELLSTUB_BUILD_NUMBER`), the commit (`WELLSTUB_COMMIT`) and the build
date, shown under *About* as `1.0.0+build.42.abc1234`.
