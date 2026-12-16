<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
    <img src="docs/images/logo.svg" alt="Wellstub" width="460">
  </picture>
</p>

<p align="center">
  <b>Reads oil and gas royalty statements and flags changes.</b><br>
  Drop in your operators' statements. Get one ledger, a chart of what deductions take,<br>
  and a plain question for every number that changed when it shouldn't have.
</p>

<p align="center">
  <a href="https://github.com/lobojoel2003/Wellstub/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/lobojoel2003/Wellstub/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/lobojoel2003/Wellstub/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/lobojoel2003/Wellstub?label=release"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/app-GPL--3.0--or--later-blue"></a>
  <a href="parsers/LICENSE"><img alt="Parsers: MIT" src="https://img.shields.io/badge/parsers-MIT-green"></a>
  <img alt="Windows, macOS, Linux" src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey">
</p>

<p align="center">
  <img src="docs/images/overview.png" alt="Wellstub overview: deductions as a share of gross by operator, where the gross went each month, and open flags" width="900">
</p>

## Why

Families who own mineral rights get a statement every month from each operator
that drills on their land: volumes, prices, the owner's decimal interest, taxes,
and post-production deductions. Every operator formats them differently, and a
single statement can run to dozens of pages. Deductions creep up and decimal
errors go unnoticed for years, because there is no simple way to compare one
month with the next.

About 300,000 people receive oil and gas royalties in North Dakota alone.
[ProPublica and the North Dakota Monitor](https://www.propublica.org/article/north-dakota-oil-gas-oversight-mineral-rights)
(August 2025) reported one family whose deductions rose from under 1 percent to
nearly 25 percent and later 42 percent, and a 39-page statement of calculations
for a single well that paid $1.15 that month. The state's voluntary oversight
program had 147 cases, about half unresolved.

Mineral management firms sell platforms and audits, priced in a consultation;
free tools like Valor's
[check stub decoder](https://www.onevalor.com/tools/royalty-check-decoder/)
explain a *sample* stub but don't read yours. Wellstub reads yours, on your own
computer, for free.

## What it does

- **Reads your statements.** PDF check stubs, CSV and Excel exports from owner
  portals, Form 1099-MISC and bank deposit exports. Drag files or whole folders
  onto the window. Community parsers handle operator-specific layouts.
- **Builds one ledger** per well, per production month, per product, across
  every operator, however each one formats its statements.
- **Charts what deductions take** as a share of your gross, by operator and by
  well, and where each month's gross went.
- **Flags what changed**, with what it costs you:

  | | |
  |---|---|
  | 📉 Decimal interest changed | 🗓️ A month went unpaid, or a well stopped paying |
  | 🧾 Check doesn't match its statement | 🏦 Deposit doesn't match the check, or never arrived |
  | 📄 1099 doesn't match the year | 📈 Deductions jumped, crept up, or a new one appeared |
  | ➗ Statement arithmetic doesn't add up | 🛢️ One well paid far below your others |

- **Writes the question.** Every flag comes with a plain, specific question for
  the operator. Copy it, email it, or collect every open question into one
  letter, then track each as *asked* and *resolved* with your notes.
- **Exports for your accountant or attorney**: an Excel workbook, a printable
  report, CSV ledger, and full backups.
- **Stays on your computer.** No account, no cloud, no network access at all.

<table>
  <tr>
    <td width="50%"><img src="docs/images/flags.png" alt="Flags with plain questions for the operator"><br><sub><b>Flags</b>: what changed, what it costs, and the question to ask.</sub></td>
    <td width="50%"><img src="docs/images/well.png" alt="Well detail with deduction share, decimal history and volumes"><br><sub><b>Each well</b>: where the gross went, deductions, decimal and volumes.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/statement.png" alt="A statement whose check is $12.40 short of its lines"><br><sub><b>Each statement</b>: checked against its own lines and your bank deposit.</sub></td>
    <td width="50%"><img src="docs/images/taxes.png" alt="1099 reconciliation by operator and year"><br><sub><b>1099 check</b>: each operator's 1099-MISC against the year's statements.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/import.png" alt="Import page with parsers and history"><br><sub><b>Import</b>: drop files or folders; undo any import.</sub></td>
    <td width="50%"><img src="docs/images/overview-dark.png" alt="Overview in dark mode"><br><sub><b>Dark mode</b>, following your system or set in Settings.</sub></td>
  </tr>
</table>

## Download

Get the latest installer from **[Releases](https://github.com/lobojoel2003/Wellstub/releases/latest)**:

| Platform | File |
|---|---|
| Windows 10 and 11 (64-bit) | `Wellstub_<version>_x64-setup.exe`, or the `.msi` |
| macOS 11+ on Apple silicon | `Wellstub_<version>_aarch64.dmg` |
| macOS 11+ on Intel | `Wellstub_<version>_x64.dmg` |
| Ubuntu, Debian | `Wellstub_<version>_amd64.deb` |
| Fedora, openSUSE | `Wellstub-<version>-1.x86_64.rpm` |
| Any Linux | `Wellstub_<version>_amd64.AppImage` |

The installers are not code-signed yet, so your system will warn you the first
time:

- **Windows**: in the SmartScreen dialog choose *More info*, then *Run anyway*.
- **macOS**: right-click Wellstub in Applications and choose *Open*. If macOS
  says the app is damaged, run `xattr -cr /Applications/Wellstub.app` once.
- Check any download against `SHA256SUMS.txt` on the release page.

## Quick start

1. Open Wellstub and click **Try it with sample statements**. Three made-up
   operators' statements load, with every kind of problem planted in them.
2. Look at **Flags**. Each card says what was found and gives the question to send.
3. When you're ready, choose **Delete all imported data** in *Settings* and
   import your own statements: drop the PDFs, CSVs and Excel files your
   operators send (and your 1099s and a bank export, if you have them).

Re-importing a file is harmless; duplicates are skipped. The more months you
import, the more Wellstub can compare.

## Reading statements: parsers

Built-in parsers read most statements without any setup:

| Parser | Reads |
|---|---|
| Generic CSV / Excel | portal exports, by recognizing column headings (*Prod Date*, *Decimal*, *Owner Net*, ...) |
| Generic PDF table | check stubs with a header row (on one line or two), property headings, multi-check PDFs |
| Form 1099-MISC | royalty 1099s as PDF, or a spreadsheet of them |
| Bank deposits | bank exports with *Date*, *Description* and *Amount* |

When an operator's layout isn't recognized, a parser for it is usually 50 to
100 lines of Python. Put the file in the parsers folder (*Import > Open parsers
folder*), no installation needed. See **[Writing a parser](docs/writing-a-parser.md)**,
and please share it: the parser engine, [`wellstub-parsers`](parsers/), is MIT
licensed so parsers can be reused anywhere. Can't write one?
[Request a parser](https://github.com/lobojoel2003/Wellstub/issues/new?template=parser_request.yml)
(never post an unredacted statement).

## What is checked

The thirteen checks, their thresholds and what each question asks are in
**[docs/flags.md](docs/flags.md)**. Thresholds such as the deduction alert
level are adjustable in *Settings*. Wellstub reads statements as printed and
points out what looks wrong; it is not legal, tax or accounting advice.

## Privacy

Wellstub makes no network requests: no accounts, telemetry, analytics or update
checks, enforced by the app's content security policy. Your statements are read
on your computer and stored in one SQLite file in your data folder (shown in
*Settings*). Nothing leaves unless you export it or send an email yourself.

## How it works

```mermaid
flowchart LR
    F["PDF, CSV, Excel,<br/>1099s, bank exports"] --> X["wellstub-extract<br/>(Python parser plugins)"]
    X -- JSON --> I["Import<br/>dedupe, match wells"]
    I --> D[("SQLite ledger")]
    D --> C["13 checks<br/>+ questions"]
    C --> D
    D --> U["Desktop app<br/>charts, flags, letters"]
    D --> E["Exports<br/>XLSX, CSV, HTML"]
```

A [Tauri](https://tauri.app) desktop app (Rust backend, React UI) stores the
ledger in SQLite and runs the checks; the statement reader is a Python package
frozen into a small sidecar program that ships with the app. More in
[docs/architecture.md](docs/architecture.md).

## Build from source

Requirements: Rust (stable), Node.js 22+, Python 3.10+, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```bash
git clone https://github.com/lobojoel2003/Wellstub.git
cd Wellstub
pip install -e "parsers[dev]"          # the statement reader, used by the app in development
cd app
npm install
npm run tauri dev                      # run the app
```

To build installers with the bundled reader:

```bash
pip install "./parsers[sidecar]"
python scripts/build_sidecar.py        # from the repository root
cd app
npm run tauri build -- --config src-tauri/tauri.bundle.conf.json
```

Useful environment variables: `WELLSTUB_DATA_DIR` (use another data folder),
`WELLSTUB_EXTRACTOR` (another reader command). `wellstub --import PATH`
imports files or folders at launch.

### Repository layout

```text
app/            desktop app: React UI (src/) and Rust backend (src-tauri/)       GPL-3.0-or-later
parsers/        wellstub-parsers: statement reader and parser plugin API         MIT
samples/        fictional statements that exercise every check
scripts/        sample generator, sidecar build, version tool, screenshots
docs/           guides and images
```

## Versions and releases

Wellstub uses [Semantic Versioning](https://semver.org); the version is in
[`VERSION`](VERSION) and changes are listed in [CHANGELOG.md](CHANGELOG.md).
Every build is stamped with its CI build number and commit, shown under *About*
(for example `1.0.0+build.42.abc1234`). Tagging `vX.Y.Z` builds and publishes
installers for every platform; see [docs/releasing.md](docs/releasing.md).

## Contributing

Parsers for more operators are the most useful contribution. Bug reports,
checks and fixes are welcome too. Start with [CONTRIBUTING.md](CONTRIBUTING.md)
and please follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report security
issues privately as described in [SECURITY.md](SECURITY.md).

## License

The Wellstub app is free software under the [GNU General Public License v3.0 or later](LICENSE).
The parser engine and plugins in [`parsers/`](parsers/) are under the [MIT License](parsers/LICENSE).
The sample statements are fictional: every company, owner, well and number in them is made up.
