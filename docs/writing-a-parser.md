# Writing a parser

Every operator prints royalty statements its own way. A **parser** teaches
Wellstub one layout. Most operators are already covered by the generic
parsers; a custom parser is for the ones that aren't, and is usually 50 to 100
lines of Python.

> **Before you start:** try the file in Wellstub. The generic parsers read any
> CSV or Excel export with recognizable column headings, and any PDF that prints
> a header row (one or two lines) above one row per well, month and product. If
> Wellstub says *No parser recognized this file*, read on.

## How parsing works

```text
statement.pdf ──► SourceDocument ──► every parser's detect() ──► best parser's parse()
                  (text lines with              (0 to 1)          ──► [Statement, TaxForm, DepositList]
                   word positions,                                     ──► JSON ──► Wellstub's ledger
                   or CSV/XLSX rows)
```

1. Wellstub runs `wellstub-extract parse FILE`.
2. The file is loaded once into a `SourceDocument`.
3. Every parser that accepts the file type scores it with `detect()`.
4. The highest score (at least 0.2) parses it. If that parser raises
   `ParseError`, the next one is tried.
5. The records become JSON, which the app stores and checks.

## The smallest useful parser

```python
# acme_operating.py
from wellstub_parsers import Line, Parser, Statement
from wellstub_parsers.normalize import parse_date, parse_month, parse_number


class AcmeOperatingParser(Parser):
    id = "acme-operating"                 # unique, lowercase, dashes
    name = "Acme Operating"
    version = "1.0.0"
    description = "Monthly owner statements from Acme Operating (PDF)."
    file_types = (".pdf",)
    operators = ("Acme Operating LLC",)

    def detect(self, src):
        first_page = src.pages[0].text.upper() if src.pages else ""
        return 0.95 if "ACME OPERATING" in first_page else 0.0

    def parse(self, src):
        st = Statement(operator_name="Acme Operating LLC")
        for line in src.lines:            # every text line, all pages, top to bottom
            text = line.text
            if text.startswith("Check #"):
                st.check_no = text.split()[1]
            # ... fill st.check_date, st.check_amount and st.lines ...
        return [st]
```

Drop the file in Wellstub's parsers folder (*Import > Open parsers folder*) and
import again. The parser appears under *Import > Parsers* marked "Your folder".
If it fails to load, the error is listed there.

## What you get from `src`

| Attribute | For | Contents |
|---|---|---|
| `src.kind` | all | `"pdf"`, `"csv"` or `"xlsx"` |
| `src.name`, `src.path`, `src.sha256` | all | the file |
| `src.pages` | PDF | list of `Page(number, lines, width)` |
| `src.lines` | PDF | every `TextLine` on every page, in reading order |
| `line.text` | PDF | the line's words joined by single spaces |
| `line.words` | PDF | `Word(text, x0, x1, top)`, for column work |
| `line.page` | PDF | page number, store it in `Line.page` |
| `src.tables` | CSV/XLSX | list of tables (one per sheet), each a list of rows of strings |
| `src.text` | all | all text, for quick `detect()` checks |

A PDF with no text layer (a scan) raises `SourceError` before your parser runs.

## What you return

A list of records from `wellstub_parsers.schema`:

### `Statement`

| Field | Type | Notes |
|---|---|---|
| `operator_name` | str | required; the payor |
| `owner_name`, `owner_no` | str | your name and owner number as printed |
| `check_no` | str | used to skip duplicates and match deposits |
| `check_date` | `YYYY-MM-DD` | decides the 1099 year |
| `check_amount` | float | the printed check total; Wellstub checks lines add up to it |
| `lines` | list of `Line` | |

### `Line`

| Field | Type | Notes |
|---|---|---|
| `prod_month` | `YYYY-MM` | required |
| `product` | str | `oil`, `gas`, `ngl`, `condensate` or `other` (use `parse_product`) |
| `property_no`, `well_name` | str | the property number identifies the well |
| `interest_type` | str | `RI`, `ORRI`, `WI` or `UNK` (use `parse_interest_type`) |
| `decimal` | float | a fraction (`0.00390625`), never a percent |
| `volume`, `unit`, `price` | | whole-well volume and the unit price |
| `gross_value` | float | whole-well (8/8ths) value |
| `owner_gross` | float | your share before taxes and deductions |
| `owner_taxes`, `owner_deductions` | float | **positive** amounts taken out |
| `owner_net` | float | what you were paid for this line |
| `charges` | list of `Charge` | itemized taxes and deductions (see below) |
| `county`, `state`, `api_no`, `page`, `raw` | | optional context |

Fill what the statement prints and leave the rest `None`. Call
`complete_line(line)` (from `wellstub_parsers.schema`) to derive what can be
derived: owner gross from value x decimal, net from gross less charges, and so
on. It never overwrites printed values.

### `Charge`

`Charge(kind, category, label, amount)` with `kind` `"tax"` or `"deduction"`,
a `category` from `TAX_CATEGORIES` / `DEDUCTION_CATEGORIES` in the schema
(`severance`, `gathering`, `compression`, `processing`, `transportation`,
`marketing`, ...), the label as printed, and a positive amount. Categories let
Wellstub notice when a new kind of deduction appears. `CHARGE_ALIASES` in
`wellstub_parsers.table` maps common labels to categories.

### `TaxForm` and `DepositList`

For 1099s: `TaxForm(payer_name, tax_year, royalties, federal_withheld=..., state_withheld=...)`.
For bank exports: `DepositList(deposits=[Deposit(date, amount, payer, reference, check_no)])`.

## Helpers

`wellstub_parsers.normalize` handles the formats statements print:

| Helper | Reads |
|---|---|
| `parse_number` | `1,234.56`, `$1,234.56`, `(12.34)`, `12.34-`, `12.34 CR` |
| `parse_month` | `01/2025`, `1/25`, `2025-01`, `JAN 2025`, `Jan-25`, `202501` |
| `parse_date` | `03/25/2025`, `2025-03-25`, `March 25, 2025`, `25-Mar-2025` |
| `parse_decimal_interest` | `.00390625`, `0.390625%` |
| `parse_product`, `parse_interest_type`, `default_unit` | codes and words |

For table layouts, reuse the generic machinery instead of writing your own:

- `wellstub_parsers.table.map_header(cells, extra_aliases)` maps header cells to
  fields; `row_to_line(row, cmap)` turns a row into a `Line`.
- `wellstub_parsers.pdftable.header_from_line(text_line)` finds columns in a PDF
  header line by word position; `table.cells(line)` splits a data line into them.

If an operator only differs from the generic parsers by its column names,
subclass and pass `extra_aliases`:

```python
from wellstub_parsers.plugins.generic_table import GenericTableParser


class AcmeExportParser(GenericTableParser):
    id = "acme-export"
    name = "Acme Operating portal export"
    operators = ("Acme Operating LLC",)
    extra_aliases = {"owner_net": ("pmt amt",), "prod_month": ("svc month",)}
```

`GenericPdfTableParser` takes `extra_aliases` the same way.

## A full example

[`prairie_example.py`](../parsers/src/wellstub_parsers/plugins/prairie_example.py)
reads the fictional *Prairie Example Operating* statements in
`samples/prairie-example-operating/`, a "block" layout where each well and
month is a little block of labelled values. It is the best template for a real
operator: regular expressions per line type, a `Line` built up across lines, and
`complete_line` at the end.

## Scoring in `detect()`

| Score | Meaning |
|---|---|
| 0 | not this parser's file (return fast) |
| 0.6 to 0.75 | generic parsers that recognized the structure |
| 0.9 to 1.0 | an operator-specific parser that saw its operator's name **and** layout |

Set `priority` to break ties between parsers with equal scores. A parser in the
folder with the same `id` as a built-in replaces it.

## Testing

```python
from wellstub_parsers.registry import build_registry
from wellstub_parsers.source import SourceDocument

def test_acme(tmp_path):
    out = build_registry(["path/to/folder"]).parse(SourceDocument("acme-sample.pdf"))
    (st,) = out.documents
    assert round(sum(l.owner_net for l in st.lines), 2) == st.check_amount
```

From the command line:

```bash
wellstub-extract detect statement.pdf --plugin-dir ./my-parsers
wellstub-extract parse statement.pdf --plugin-dir ./my-parsers --pretty
```

## Sharing your parser

Open a pull request adding it to `parsers/src/wellstub_parsers/plugins/` with
a fictional sample and a test (see [CONTRIBUTING.md](../CONTRIBUTING.md)), or
publish it as a package with an entry point:

```toml
[project.entry-points."wellstub.parsers"]
acme = "acme_wellstub:AcmeOperatingParser"
```

Parsers are MIT licensed so they can be shared freely.
