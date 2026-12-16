import pytest

from wellstub_parsers.schema import Charge, Line, complete_line
from wellstub_parsers.table import find_header, map_header, match_header_cell, row_to_line

HEADER = [
    "Property #", "Well Name", "Prod Date", "Product", "Int Type", "Owner Decimal (%)",
    "Gross Volume", "Unit Price", "Gross Value", "Owner Gross Value", "Severance Tax",
    "Gathering", "Marketing Fee", "Owner Net Value ($)",
]  # fmt: skip


def test_match_header_cell_prefers_longest_alias():
    assert match_header_cell("Owner Net Value ($)") == ("field", "owner_net")
    assert match_header_cell("Net Check Amount") == ("field", "check_amount")
    assert match_header_cell("Gross Value") == ("field", "gross_value")
    assert match_header_cell("Owner Gross") == ("field", "owner_gross")
    assert match_header_cell("Severance Tax") == ("charge", "severance tax")
    assert match_header_cell("Compression Charges") == ("charge", "compression")
    assert match_header_cell("") is None
    assert match_header_cell("Zebra") is None


def test_map_header_and_percent_decimal():
    cmap = map_header(HEADER)
    assert cmap.is_ledger()
    assert cmap.fields["decimal"] == 5
    assert cmap.percent_decimal is True
    assert {c[1] for c in cmap.charges.values()} == {"severance", "gathering", "marketing"}


def test_extra_aliases():
    cmap = map_header(["Mes de produccion", "Neto"], {"prod_month": ("mes de produccion",)})
    assert cmap.fields["prod_month"] == 0


def test_find_header_skips_preamble():
    rows = [["Operator", "Acme"], ["", ""], HEADER]
    found = find_header(rows)
    assert found is not None
    assert found[0] == 2


def test_row_to_line_normalizes_signs_percent_and_charges():
    cmap = map_header(HEADER)
    row = [
        "4410", "COULEE 7-9H", "01/2025", "OIL", "RI", "0.25%", "1,000.00", "70.0000",
        "70,000.00", "175.00", "-17.50", "(3.00)", "1.50-", "153.00",
    ]  # fmt: skip
    line = row_to_line(row, cmap)
    assert line is not None
    assert line.decimal == pytest.approx(0.0025)
    assert line.unit == "BBL"
    assert line.owner_taxes == 17.5
    assert line.owner_deductions == 4.5
    assert [(c.kind, c.category, c.amount) for c in line.charges] == [
        ("tax", "severance", 17.5),
        ("deduction", "gathering", 3.0),
        ("deduction", "marketing", 1.5),
    ]


def test_row_to_line_skips_totals_and_blanks():
    cmap = map_header(HEADER)
    assert (
        row_to_line(["Total", "", "", "", "", "", "", "", "", "", "", "", "", "9.00"], cmap) is None
    )
    assert row_to_line(["", "", "01/2025"] + [""] * 11, cmap) is None
    assert row_to_line(["Subtotal", "", "01/2025"] + [""] * 10 + ["5"], cmap) is None


def test_decimal_over_one_is_treated_as_percent():
    cmap = map_header(["Prod Date", "Decimal", "Owner Gross", "Owner Net", "Product"])
    line = row_to_line(["01/2025", "1.5", "10", "9", "GAS"], cmap)
    assert line.decimal == pytest.approx(0.015)


def test_complete_line_derives_missing_values():
    line = complete_line(
        Line(
            prod_month="2025-01",
            volume=100,
            price=2.5,
            decimal=0.01,
            charges=[
                Charge("tax", "severance", "Sev", 0.25),
                Charge("deduction", "gathering", "G", 0.5),
            ],
        )
    )
    assert line.gross_value == 250
    assert line.owner_gross == 2.5
    assert line.owner_taxes == 0.25
    assert line.owner_deductions == 0.5
    assert line.owner_net == 1.75


def test_complete_line_back_fills_gross_and_deductions():
    line = complete_line(
        Line(prod_month="2025-01", owner_net=8.0, owner_taxes=1.0, owner_deductions=1.0)
    )
    assert line.owner_gross == 10.0
    line = complete_line(
        Line(prod_month="2025-01", owner_gross=10.0, owner_net=7.0, owner_taxes=1.0)
    )
    assert line.owner_deductions == 2.0
    line = complete_line(Line(prod_month="2025-01", gross_value=50.0, volume=10.0))
    assert line.price == 5.0
    line = complete_line(
        Line(prod_month="2025-01", owner_gross=1.0, owner_net=0.5, owner_deductions=0.3)
    )
    assert line.owner_taxes == 0.2
    assert complete_line(Line(prod_month="2025-01", owner_gross=1.0, owner_net=1.0, owner_taxes=0.0,
                              owner_deductions=None)).owner_deductions == 0.0  # fmt: skip
