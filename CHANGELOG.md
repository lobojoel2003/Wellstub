# Changelog

All notable changes to Wellstub are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Wellstub uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). The public API
covered by SemVer is the parser plugin interface (`wellstub_parsers.Parser`
and the records in `wellstub_parsers.schema`) and the `wellstub-extract`
JSON output.

## [Unreleased]

## [1.0.0] - 2026-12-16

First public release.

### Added

- **Desktop app** for Windows, macOS (Apple silicon and Intel) and Linux, built with Tauri
  and SQLite. Everything stays on the owner's computer: no network access, no
  accounts, no telemetry.
- **Import** of PDF check stubs, CSV/TSV/Excel portal exports, Form 1099-MISC
  (PDF or spreadsheet) and bank deposit exports, by drag and drop, file picker,
  folder, or `wellstub --import PATH` on the command line. Duplicate files and
  statements already loaded from another file are skipped.
- **One ledger** per well, production month and product across every operator,
  with operators matched across name spellings ("Sample Butte Energy, Inc." and
  "SAMPLE BUTTE ENERGY INC.") and a rename-to-merge for "Unknown operator".
- **Thirteen checks**, each with a plain explanation and a question to send the
  operator: decimal interest changed, missing month, payments stopped, check
  doesn't match its statement, deposit doesn't match the check, check never
  deposited, 1099 doesn't match the year, deductions jumped, deductions creeping
  up, deductions high, new deduction type, statement arithmetic, and low price
  against the operator's other wells. Thresholds are adjustable; statuses and
  notes survive re-imports.
- **Charts** of deductions as a share of gross by operator and by well, where
  the gross went each month, decimal history and well volumes, each with a
  table view. Light and dark themes.
- **Letters to operators** with every open question, ready to copy, email or save.
- **Exports**: Excel workbook (summary, ledger, statements, deductions, 1099
  check, flags), printable HTML report, ledger and flags CSV, and full backups
  with restore.
- **wellstub-parsers** (MIT): the Python parser engine, with generic parsers for
  table exports, PDF statement tables (one- or two-line headers, property
  headings, multi-check PDFs), 1099-MISC and bank exports, an example
  block-layout operator plugin, and plugin loading from a folder or from
  installed packages.
- Fictional sample statements from three operators that exercise every check,
  and a *Load sample statements* button.
- Release builds stamped with version, CI build number, commit and date
  (shown under About), produced for every tag by GitHub Actions.

[Unreleased]: https://github.com/lobojoel2003/Wellstub/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/lobojoel2003/Wellstub/releases/tag/v1.0.0
