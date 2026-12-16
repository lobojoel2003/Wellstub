"""Layouts the samples don't cover, generated on the fly."""

import pytest

from wellstub_parsers.registry import build_registry
from wellstub_parsers.source import SourceDocument, SourceError

canvas_mod = pytest.importorskip("reportlab.pdfgen.canvas")


def _pdf(path, pages):
    c = canvas_mod.Canvas(str(path), pagesize=(792, 612))
    for lines in pages:
        y = 570
        for items in lines:
            for x, text, align in items:
                (c.drawString if align == "L" else c.drawRightString)(x, y, text)
            y -= 14
        c.showPage()
    c.save()


HEADER = [
    (40, "Prod Date", "L"), (110, "Product", "L"), (240, "Volume", "R"), (300, "Price", "R"),
    (380, "Decimal", "R"), (450, "Owner Value", "R"), (510, "Taxes", "R"), (580, "Gathering", "R"),
    (650, "Net Value", "R"),
]  # fmt: skip


def _row(month, product, vol, price, dec, owner, tax, gath, net):
    vals = [month, product, vol, price, dec, owner, tax, gath, net]
    return [(x, v, a) for (x, _, a), v in zip(HEADER, vals, strict=True)]


def _page(check_no):
    return [
        [(40, "ACME EXAMPLE OIL CO Owner Statement", "L")],
        [(40, f"Check No: {check_no} Check Date: 2025-06-30 Check Amount: $16.30", "L")],
        [(40, "Owner: Example Owner Owner No: A-1", "L")],
        [],
        HEADER,
        [(40, "Property: 55-1 SMITH 1-2H", "L")],
        _row("05/2025", "Oil", "100.00", "60.00", "0.00025000", "1.50", "0.15", "0.00", "1.35"),
        _row("05/2025", "Gas", "1,000.00", "2.00", "0.00025000", "0.50", "0.05", "(0.10)", "0.35"),
        [(40, "Property: 55-2 SMITH 2-2H", "L")],
        _row("05/2025", "Oil", "1,000.00", "60.00", "0.00025000", "15.00", "1.50", "0.00", "13.50"),
        _row("05/2025", "Gas", "2,000.00", "2.50", "0.00025000", "1.25", "0.15", "0.00", "1.10"),
        [(40, "Total", "L"), (650, "16.30", "R")],
    ]


def test_single_line_header_property_headings_and_multi_check(tmp_path):
    path = tmp_path / "acme.pdf"
    _pdf(path, [_page("1001"), _page("1002")])
    out = build_registry(use_entry_points=False).parse(SourceDocument(path))
    assert out.parser.id == "generic-pdf-table"
    assert [st.check_no for st in out.documents] == ["1001", "1002"]
    st = out.documents[0]
    assert st.operator_name == "ACME EXAMPLE OIL CO"
    one, two = ("55-1", "SMITH 1-2H"), ("55-2", "SMITH 2-2H")
    assert [(ln.property_no, ln.well_name) for ln in st.lines] == [one, one, two, two]
    assert round(sum(ln.owner_net for ln in st.lines), 2) == st.check_amount == 16.30
    gas = st.lines[1]
    assert gas.owner_deductions == 0.10
    assert gas.charges[0].category == "gathering"


def test_scanned_pdf_is_reported(tmp_path):
    path = tmp_path / "scan.pdf"
    c = canvas_mod.Canvas(str(path))
    c.rect(10, 10, 100, 100, fill=1)
    c.showPage()
    c.save()
    with pytest.raises(SourceError, match="scanned"):
        _ = SourceDocument(path).pages


def test_not_a_pdf(tmp_path):
    path = tmp_path / "fake.pdf"
    path.write_bytes(b"hello")
    with pytest.raises(SourceError, match="not a PDF"):
        _ = SourceDocument(path).pages


def test_unsupported_suffix(tmp_path):
    with pytest.raises(SourceError, match="Unsupported"):
        SourceDocument(tmp_path / "x.docx")


def test_xlsx_export_with_preamble(tmp_path):
    openpyxl = pytest.importorskip("openpyxl")
    from datetime import date

    wb = openpyxl.Workbook()
    ws = wb.active
    ws.append(["Operator:", "Example Petroleum LP"])
    ws.append(["Check Number:", "77"])
    ws.append(["Check Date:", date(2025, 7, 1)])
    ws.append([])
    ws.append(
        ["Well", "Production Month", "Commodity", "NRI", "Owner Share", "Taxes", "Deducts", "Net"]
    )
    ws.append(["W-1", date(2025, 5, 1), "Oil", 0.001, 100.0, -10.0, -5.0, 85.0])
    ws.append(["W-1", date(2025, 5, 1), "Gas", 0.001, 20.0, -1.0, -4.0, 15.0])
    path = tmp_path / "export.xlsx"
    wb.save(path)
    out = build_registry(use_entry_points=False).parse(SourceDocument(path))
    assert out.parser.id == "generic-table"
    (st,) = out.documents
    assert st.operator_name == "Example Petroleum LP"
    assert st.check_no == "77"
    assert st.check_date == "2025-07-01"
    assert [ln.prod_month for ln in st.lines] == ["2025-05", "2025-05"]
    assert st.lines[0].owner_deductions == 5.0
    assert out.warnings == []


def test_csv_without_operator_warns(tmp_path):
    path = tmp_path / "noop.csv"
    path.write_text("Prod Date,Product,Decimal,Owner Gross,Owner Net\n01/2025,Oil,0.001,10,9\n")
    out = build_registry(use_entry_points=False).parse(SourceDocument(path))
    assert out.documents[0].operator_name == "Unknown operator"
    assert any("Unknown operator" in w for w in out.warnings)


def test_1099_summary_spreadsheet(tmp_path):
    path = tmp_path / "1099s.csv"
    path.write_text(
        'Payer,Tax Year,Royalties,Federal Withheld\nAcme Oil,2025,"1,234.50",0\nBad row,,,\n'
    )
    out = build_registry(use_entry_points=False).parse(SourceDocument(path))
    assert out.parser.id == "form-1099-misc"
    (form,) = out.documents
    assert (form.payer_name, form.tax_year, form.royalties) == ("Acme Oil", 2025, 1234.5)


def test_bank_export_with_credit_column(tmp_path):
    path = tmp_path / "bank.csv"
    path.write_text(
        "Posting Date,Description,Debit,Credit\n"
        "01/05/2026,ACH CREDIT ACME OIL CO CHECK 9911,,512.20\n"
        "01/06/2026,GROCERY,45.00,\n"
    )
    out = build_registry(use_entry_points=False).parse(SourceDocument(path))
    assert out.parser.id == "bank-deposits"
    (dl,) = out.documents
    assert len(dl.deposits) == 1
    assert dl.deposits[0].check_no == "9911"
    assert dl.deposits[0].amount == 512.20


def test_subclass_with_extra_aliases(tmp_path):
    from wellstub_parsers.plugins.generic_table import GenericTableParser

    class Custom(GenericTableParser):
        id = "custom-aliases"
        extra_aliases = {"prod_month": ("svc month",), "owner_net": ("pmt amt",)}  # noqa: RUF012

    path = tmp_path / "custom.csv"
    path.write_text("Svc Month,Product,Owner Gross,Pmt Amt\n02/2025,Gas,10,8\n")
    assert GenericTableParser().detect(SourceDocument(path)) == 0.0
    parser = Custom()
    assert parser.detect(SourceDocument(path)) > 0.5
    (st,) = parser.parse(SourceDocument(path))
    assert st.lines[0].prod_month == "2025-02"
    assert st.lines[0].owner_net == 8.0
