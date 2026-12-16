"""Parsing helpers for the formats royalty statements print numbers, dates and codes in."""

from __future__ import annotations

import re
from datetime import date, datetime

_MONTHS = {
    "jan": 1,
    "feb": 2,
    "mar": 3,
    "apr": 4,
    "may": 5,
    "jun": 6,
    "jul": 7,
    "aug": 8,
    "sep": 9,
    "sept": 9,
    "oct": 10,
    "nov": 11,
    "dec": 12,
}

_NUMBER_RE = re.compile(r"^[+-]?\d*\.?\d+(?:[eE][+-]?\d+)?$")


def parse_number(text: object) -> float | None:
    """Parse numbers as statements print them.

    Handles ``$1,234.56``, ``(12.34)``, ``12.34-``, ``12.34 CR``, ``-$5.00``,
    ``0.390625%`` (returned as printed, without dividing) and blanks.
    """
    if text is None:
        return None
    if isinstance(text, bool):
        return None
    if isinstance(text, (int, float)):
        return float(text)
    s = str(text).strip()
    if not s or s in {"-", "--", "—", "N/A", "n/a", "NA", "*"}:
        return None
    negative = False
    upper = s.upper()
    for suffix in (" CR", "CR"):
        if upper.endswith(suffix):
            negative = True
            s = s[: -len(suffix)].strip()
            break
    if s.startswith("(") and s.endswith(")"):
        negative = True
        s = s[1:-1].strip()
    if s.endswith("-"):
        negative = True
        s = s[:-1].strip()
    if s.startswith("-"):
        negative = not negative
        s = s[1:].strip()
    s = s.replace("$", "").replace(",", "").replace("%", "").replace(" ", "")
    if s.startswith("-"):
        negative = not negative
        s = s[1:]
    if not _NUMBER_RE.match(s):
        return None
    value = float(s)
    return -value if negative else value


def parse_decimal_interest(text: object, *, percent: bool = False) -> float | None:
    """Parse an owner decimal interest. Percent values (``0.390625%``) become fractions."""
    raw = str(text).strip() if text is not None else ""
    value = parse_number(raw)
    if value is None:
        return None
    if percent or raw.endswith("%"):
        value = value / 100.0
    return value


def _year(y: int) -> int:
    if y < 100:
        return 2000 + y if y < 70 else 1900 + y
    return y


def parse_month(text: object) -> str | None:
    """Parse a production month to ``YYYY-MM``.

    Accepts ``01/2025``, ``1/25``, ``2025-01``, ``2025/01``, ``JAN 2025``, ``Jan-25``,
    ``January 2025``, ``01/15/2025`` and ``202501``.
    """
    if text is None:
        return None
    if isinstance(text, (datetime, date)):
        return f"{text.year:04d}-{text.month:02d}"
    s = str(text).strip()
    if not s:
        return None
    m = re.fullmatch(r"(\d{4})[-/.](\d{1,2})(?:[-/.]\d{1,2})?", s)
    if m:
        y, mo = int(m.group(1)), int(m.group(2))
        return f"{y:04d}-{mo:02d}" if 1 <= mo <= 12 else None
    m = re.fullmatch(r"(\d{1,2})[-/.](\d{1,2})[-/.](\d{2,4})", s)
    if m:
        mo, y = int(m.group(1)), _year(int(m.group(3)))
        return f"{y:04d}-{mo:02d}" if 1 <= mo <= 12 else None
    m = re.fullmatch(r"(\d{1,2})[-/.](\d{2}|\d{4})", s)
    if m:
        mo, y = int(m.group(1)), _year(int(m.group(2)))
        return f"{y:04d}-{mo:02d}" if 1 <= mo <= 12 else None
    m = re.fullmatch(r"(\d{4})(\d{2})", s)
    if m:
        y, mo = int(m.group(1)), int(m.group(2))
        return f"{y:04d}-{mo:02d}" if 1 <= mo <= 12 and 1950 < y < 2100 else None
    m = re.fullmatch(r"([A-Za-z]{3,9})\.?[\s\-/']*(\d{2}|\d{4})", s)
    if m:
        mo = _MONTHS.get(m.group(1).lower()[:4]) or _MONTHS.get(m.group(1).lower()[:3])
        if mo:
            return f"{_year(int(m.group(2))):04d}-{mo:02d}"
    return None


def parse_date(text: object) -> str | None:
    """Parse a calendar date to ``YYYY-MM-DD``."""
    if text is None:
        return None
    if isinstance(text, datetime):
        return text.date().isoformat()
    if isinstance(text, date):
        return text.isoformat()
    s = str(text).strip()
    if not s:
        return None
    m = re.fullmatch(r"(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})(?:[ T].*)?", s)
    if m:
        y, mo, d = (int(g) for g in m.groups())
        return _safe_date(y, mo, d)
    m = re.fullmatch(r"(\d{1,2})[-/.](\d{1,2})[-/.](\d{2,4})", s)
    if m:
        mo, d, y = int(m.group(1)), int(m.group(2)), _year(int(m.group(3)))
        return _safe_date(y, mo, d)
    m = re.fullmatch(r"([A-Za-z]{3,9})\.?\s+(\d{1,2}),?\s+(\d{4})", s)
    if m:
        mo = _MONTHS.get(m.group(1).lower()[:4]) or _MONTHS.get(m.group(1).lower()[:3])
        if mo:
            return _safe_date(int(m.group(3)), mo, int(m.group(2)))
    m = re.fullmatch(r"(\d{1,2})[\s-]([A-Za-z]{3,9})[\s-](\d{2,4})", s)
    if m:
        mo = _MONTHS.get(m.group(2).lower()[:4]) or _MONTHS.get(m.group(2).lower()[:3])
        if mo:
            return _safe_date(_year(int(m.group(3))), mo, int(m.group(1)))
    return None


def _safe_date(y: int, mo: int, d: int) -> str | None:
    try:
        return date(y, mo, d).isoformat()
    except ValueError:
        return None


_PRODUCT_MAP = {
    "oil": "oil",
    "o": "oil",
    "crude": "oil",
    "crude oil": "oil",
    "10": "oil",
    "100": "oil",
    "gas": "gas",
    "g": "gas",
    "natural gas": "gas",
    "residue": "gas",
    "residue gas": "gas",
    "res gas": "gas",
    "plant gas": "gas",
    "wellhead gas": "gas",
    "casinghead gas": "gas",
    "csg gas": "gas",
    "20": "gas",
    "200": "gas",
    "ngl": "ngl",
    "ngls": "ngl",
    "natural gas liquids": "ngl",
    "plant products": "ngl",
    "plant prod": "ngl",
    "pp": "ngl",
    "liquids": "ngl",
    "400": "ngl",
    "cond": "condensate",
    "condensate": "condensate",
    "c": "condensate",
    "300": "condensate",
}


def parse_product(text: object) -> str:
    if text is None:
        return "other"
    s = re.sub(r"\s+", " ", str(text).strip().lower())
    if s in _PRODUCT_MAP:
        return _PRODUCT_MAP[s]
    for key in ("ngl", "liquid", "plant prod"):
        if key in s:
            return "ngl"
    if "cond" in s:
        return "condensate"
    if "gas" in s:
        return "gas"
    if "oil" in s or "crude" in s:
        return "oil"
    return "other"


_UNIT_BY_PRODUCT = {"oil": "BBL", "condensate": "BBL", "gas": "MCF", "ngl": "GAL"}


def default_unit(product: str) -> str | None:
    return _UNIT_BY_PRODUCT.get(product)


def parse_interest_type(text: object) -> str:
    if text is None:
        return "RI"
    s = str(text).strip().upper().replace(".", "")
    if not s:
        return "RI"
    if s in {"RI", "R", "ROY", "ROYALTY", "LANDOWNER ROYALTY", "LOR", "MI", "MINERAL", "1"}:
        return "RI"
    if s in {"ORRI", "OR", "ORI", "OVERRIDE", "OVERRIDING ROYALTY", "2"}:
        return "ORRI"
    if s in {"WI", "W", "WORKING", "WORKING INTEREST", "3"}:
        return "WI"
    if "OVERRID" in s:
        return "ORRI"
    if "WORK" in s:
        return "WI"
    if "ROY" in s:
        return "RI"
    return "UNK"


def normalize_header(text: object) -> str:
    """Lowercase a header cell and squeeze punctuation so aliases match."""
    s = "" if text is None else str(text)
    s = s.replace("\n", " ").lower()
    s = re.sub(r"[_:.\-]+", " ", s)
    s = re.sub(r"[^a-z0-9#%/& ]+", " ", s)
    return re.sub(r"\s+", " ", s).strip()


_SUFFIXES = {
    "INC",
    "LLC",
    "LP",
    "LLP",
    "LTD",
    "CO",
    "CORP",
    "CORPORATION",
    "COMPANY",
    "THE",
    "PLLC",
}


def operator_key(name: str) -> str:
    """Matching key: ``Sample Butte Energy, Inc.`` and ``SAMPLE BUTTE ENERGY`` are alike."""
    s = re.sub(r"[^A-Z0-9 ]+", " ", name.upper())
    words = [w for w in s.split() if w not in _SUFFIXES]
    return " ".join(words)


def clean_text(text: object) -> str | None:
    if text is None:
        return None
    s = re.sub(r"\s+", " ", str(text)).strip()
    return s or None
