"""Normalized records emitted by every parser.

Conventions (the Wellstub app relies on these):

* Money is in US dollars as ``float``. Taxes and deductions are stored as
  **positive** numbers: the amount taken out of the owner's share.
* ``prod_month`` is ``YYYY-MM``. Dates are ``YYYY-MM-DD``.
* ``decimal`` is the owner's decimal interest as a fraction (``0.00390625``),
  never a percent.
* ``gross_value`` is the value of the whole well (8/8ths); the ``owner_*``
  fields are the owner's share.
* Any field a statement does not print is ``None``; :func:`complete_line`
  fills what can be derived.
"""

from __future__ import annotations

from dataclasses import asdict, dataclass, field
from typing import Any

SCHEMA_VERSION = 1

PRODUCTS = ("oil", "gas", "ngl", "condensate", "other")
INTEREST_TYPES = ("RI", "ORRI", "WI", "UNK")
CHARGE_KINDS = ("tax", "deduction")

TAX_CATEGORIES = ("severance", "extraction", "conservation", "ad_valorem", "other_tax")
DEDUCTION_CATEGORIES = (
    "gathering",
    "compression",
    "processing",
    "transportation",
    "treating",
    "dehydration",
    "fuel",
    "marketing",
    "other",
)


@dataclass
class Charge:
    """One tax or post-production deduction on a line (owner share, positive)."""

    kind: str
    category: str
    label: str
    amount: float


@dataclass
class Line:
    """One well x production month x product x interest row of a statement."""

    prod_month: str
    product: str = "other"
    property_no: str | None = None
    well_name: str | None = None
    interest_type: str = "RI"
    decimal: float | None = None
    volume: float | None = None
    unit: str | None = None
    price: float | None = None
    gross_value: float | None = None
    owner_gross: float | None = None
    owner_taxes: float | None = None
    owner_deductions: float | None = None
    owner_net: float | None = None
    charges: list[Charge] = field(default_factory=list)
    api_no: str | None = None
    county: str | None = None
    state: str | None = None
    page: int | None = None
    raw: str | None = None


@dataclass
class Statement:
    """A revenue statement (check stub) from one operator for one owner."""

    operator_name: str
    lines: list[Line] = field(default_factory=list)
    operator_code: str | None = None
    owner_name: str | None = None
    owner_no: str | None = None
    check_no: str | None = None
    check_date: str | None = None
    check_amount: float | None = None
    kind: str = "statement"


@dataclass
class TaxForm:
    """A year-end tax form, normally a 1099-MISC (royalties in box 2)."""

    payer_name: str
    tax_year: int
    royalties: float
    form: str = "1099-MISC"
    payer_tin: str | None = None
    recipient_name: str | None = None
    federal_withheld: float | None = None
    state_withheld: float | None = None
    kind: str = "tax_form"


@dataclass
class Deposit:
    """A payment received, usually from a bank export."""

    date: str
    amount: float
    payer: str | None = None
    reference: str | None = None
    check_no: str | None = None


@dataclass
class DepositList:
    deposits: list[Deposit] = field(default_factory=list)
    kind: str = "deposits"


Document = Statement | TaxForm | DepositList


def _round(value: float | None, places: int = 2) -> float | None:
    # + 0.0 turns -0.0 into 0.0
    return None if value is None else round(value, places) + 0.0


def complete_line(line: Line) -> Line:
    """Fill fields that can be derived from the ones a statement printed.

    Never overwrites a printed value.
    """
    taxes = [c.amount for c in line.charges if c.kind == "tax"]
    deds = [c.amount for c in line.charges if c.kind == "deduction"]
    if line.owner_taxes is None and taxes:
        line.owner_taxes = _round(sum(taxes))
    if line.owner_deductions is None and deds:
        line.owner_deductions = _round(sum(deds))

    if line.gross_value is None and line.volume is not None and line.price is not None:
        line.gross_value = _round(line.volume * line.price)
    if line.owner_gross is None and line.gross_value is not None and line.decimal is not None:
        line.owner_gross = _round(line.gross_value * line.decimal)

    t = line.owner_taxes or 0.0
    d = line.owner_deductions or 0.0
    if line.owner_net is None and line.owner_gross is not None:
        line.owner_net = _round(line.owner_gross - t - d)
    if line.owner_gross is None and line.owner_net is not None:
        line.owner_gross = _round(line.owner_net + t + d)
    if (
        line.owner_taxes is None
        and line.owner_gross is not None
        and line.owner_net is not None
        and line.owner_deductions is not None
    ):
        line.owner_taxes = _round(line.owner_gross - line.owner_net - line.owner_deductions)
    if (
        line.owner_deductions is None
        and line.owner_gross is not None
        and line.owner_net is not None
        and line.owner_taxes is not None
    ):
        line.owner_deductions = _round(line.owner_gross - line.owner_net - line.owner_taxes)
    if line.price is None and line.gross_value is not None and line.volume:
        line.price = _round(line.gross_value / line.volume, 4)
    return line


def to_json_dict(doc: Any) -> dict[str, Any]:
    """Serialize a record (or list of records) to plain JSON types."""
    return asdict(doc)
