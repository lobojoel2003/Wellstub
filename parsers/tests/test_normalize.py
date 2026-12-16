import pytest

from wellstub_parsers.normalize import (
    normalize_header,
    operator_key,
    parse_date,
    parse_decimal_interest,
    parse_interest_type,
    parse_month,
    parse_number,
    parse_product,
)


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("1,234.56", 1234.56),
        ("$1,234.56", 1234.56),
        ("(12.34)", -12.34),
        ("12.34-", -12.34),
        ("12.34 CR", -12.34),
        ("-$5.00", -5.0),
        ("$-5.00", -5.0),
        ("0.390625%", 0.390625),
        (".00390625", 0.00390625),
        ("", None),
        ("--", None),
        ("N/A", None),
        ("abc", None),
        (None, None),
        (7, 7.0),
        (True, None),
    ],
)
def test_parse_number(text, expected):
    assert parse_number(text) == expected


def test_parse_decimal_interest_percent():
    assert parse_decimal_interest("0.390625%") == pytest.approx(0.00390625)
    assert parse_decimal_interest("0.390625", percent=True) == pytest.approx(0.00390625)
    assert parse_decimal_interest(".00390625") == pytest.approx(0.00390625)
    assert parse_decimal_interest(None) is None


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("01/2025", "2025-01"),
        ("1/25", "2025-01"),
        ("2025-01", "2025-01"),
        ("2025/1", "2025-01"),
        ("JAN 2025", "2025-01"),
        ("Jan-25", "2025-01"),
        ("September 2025", "2025-09"),
        ("Sept 25", "2025-09"),
        ("01/15/2025", "2025-01"),
        ("202501", "2025-01"),
        ("2025-01-31", "2025-01"),
        ("13/2025", None),
        ("total", None),
        ("", None),
        (None, None),
    ],
)
def test_parse_month(text, expected):
    assert parse_month(text) == expected


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("03/25/2025", "2025-03-25"),
        ("3/5/25", "2025-03-05"),
        ("2025-03-25", "2025-03-25"),
        ("2025-03-25 00:00:00", "2025-03-25"),
        ("March 25, 2025", "2025-03-25"),
        ("Mar. 5 2025", "2025-03-05"),
        ("25-Mar-2025", "2025-03-25"),
        ("02/30/2025", None),
        ("soon", None),
        (None, None),
    ],
)
def test_parse_date(text, expected):
    assert parse_date(text) == expected


def test_parse_month_and_date_accept_date_objects():
    from datetime import date, datetime

    assert parse_month(date(2025, 4, 1)) == "2025-04"
    assert parse_date(datetime(2025, 4, 1, 12, 0)) == "2025-04-01"
    assert parse_date(date(2025, 4, 1)) == "2025-04-01"


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("OIL", "oil"),
        ("Crude Oil", "oil"),
        ("GAS", "gas"),
        ("Residue Gas", "gas"),
        ("NGL", "ngl"),
        ("Plant Products", "ngl"),
        ("Natural Gas Liquids", "ngl"),
        ("COND", "condensate"),
        ("sulfur", "other"),
        (None, "other"),
    ],
)
def test_parse_product(text, expected):
    assert parse_product(text) == expected


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("RI", "RI"),
        ("Royalty", "RI"),
        ("ORRI", "ORRI"),
        ("Overriding royalty interest", "ORRI"),
        ("WI", "WI"),
        ("working int", "WI"),
        ("", "RI"),
        (None, "RI"),
        ("ZZ", "UNK"),
    ],
)
def test_parse_interest_type(text, expected):
    assert parse_interest_type(text) == expected


def test_operator_key_ignores_suffixes_and_punctuation():
    assert operator_key("Sample Butte Energy, Inc.") == operator_key("SAMPLE BUTTE ENERGY INC.")
    assert operator_key("The Acme Co.") == "ACME"


def test_normalize_header():
    assert normalize_header("Owner Net Value ($)") == "owner net value"
    assert normalize_header("Check #") == "check #"
    assert normalize_header("Prod_Date:") == "prod date"
    assert normalize_header(None) == ""
