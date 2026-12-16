# wellstub-parsers

The statement-reading engine behind [Wellstub](https://github.com/lobojoel2003/Wellstub):
it turns oil and gas royalty statements (PDF check stubs, CSV and Excel portal
exports, 1099-MISC forms and bank deposit exports) into one normalized ledger,
one row per well, production month and product.

This package is **MIT licensed** so operators, mineral managers and other
tools can reuse it. The Wellstub desktop app itself is GPL-3.0.

## Install

```bash
pip install wellstub-parsers          # from a release wheel or this folder
wellstub-extract list-parsers
wellstub-extract parse statement.pdf --pretty
```

`parse` prints JSON. With several files it prints one JSON object per line.

## Built-in parsers

| id | Reads |
|---|---|
| `generic-table` | CSV / TSV / XLSX check-detail exports, by column headers |
| `generic-pdf-table` | PDF stubs with a header row (one or two lines), property headings, multi-check PDFs |
| `form-1099-misc` | 1099-MISC PDFs (box 2 royalties) or a 1099 summary spreadsheet |
| `bank-deposits` | bank exports (Date, Description, Amount) |
| `prairie-example-operating` | the fictional sample operator; a template for block-layout plugins |

## Writing a parser

A parser is one Python class. Drop the file in Wellstub's parsers folder
(*Import > Open parsers folder*), or publish it as a package with an entry point
in the `wellstub.parsers` group.

```python
from wellstub_parsers import Parser, Statement, Line


class AcmeOperatingParser(Parser):
    id = "acme-operating"
    name = "Acme Operating"
    file_types = (".pdf",)
    operators = ("Acme Operating LLC",)

    def detect(self, src):
        return 0.95 if "ACME OPERATING" in src.pages[0].text.upper() else 0.0

    def parse(self, src):
        st = Statement(operator_name="Acme Operating LLC")
        ...
        return [st]
```

The full guide, with the record fields and conventions, is
[docs/writing-a-parser.md](https://github.com/lobojoel2003/Wellstub/blob/main/docs/writing-a-parser.md).

## Develop

```bash
pip install -e ".[dev]"
pytest
ruff check . && ruff format --check .
```
