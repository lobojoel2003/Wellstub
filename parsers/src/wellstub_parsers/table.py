"""Map statement table headers to ledger fields, and table rows to ledger lines.

Shared by the CSV/XLSX parser and the PDF table parser. Operator plugins can
extend the alias tables by passing ``extra_aliases`` to :func:`map_header`.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field

from wellstub_parsers.normalize import (
    clean_text,
    default_unit,
    normalize_header,
    parse_date,
    parse_decimal_interest,
    parse_interest_type,
    parse_month,
    parse_number,
    parse_product,
)
from wellstub_parsers.schema import Charge, Line, complete_line

FIELD_ALIASES: dict[str, tuple[str, ...]] = {
    "property_no": (
        "property",
        "property no",
        "property number",
        "property #",
        "prop no",
        "prop #",
        "property id",
        "property code",
        "well no",
        "well number",
        "well #",
        "lease no",
        "lease number",
        "cost center",
        "venture",
        "dpi",
    ),
    "well_name": (
        "well name",
        "property name",
        "well",
        "lease name",
        "lease",
        "property description",
        "well description",
    ),
    "api_no": ("api", "api no", "api number", "api #", "api well number"),
    "county": ("county",),
    "state": ("state", "st"),
    "prod_month": (
        "prod date",
        "production date",
        "prod month",
        "production month",
        "prod period",
        "production period",
        "sales date",
        "sale date",
        "sales month",
        "prd date",
        "prod dt",
        "period",
        "month",
    ),
    "product": ("product", "product code", "product type", "prod code", "commodity", "prd"),
    "interest_type": (
        "int type",
        "interest type",
        "int typ",
        "owner type",
        "interest code",
        "type",
    ),
    "decimal": (
        "decimal",
        "owner decimal",
        "decimal interest",
        "owner decimal interest",
        "interest",
        "owner interest",
        "dec int",
        "net revenue interest",
        "nri",
        "owner %",
        "owner percent",
        "distribution interest",
    ),
    "volume": (
        "volume",
        "gross volume",
        "well volume",
        "property volume",
        "sales volume",
        "gross vol",
        "vol",
        "quantity",
        "qty",
    ),
    "unit": ("unit", "units", "uom", "unit of measure"),
    "price": ("price", "unit price", "avg price", "average price", "price/unit", "sales price"),
    "gross_value": (
        "gross value",
        "well value",
        "property value",
        "gross amount",
        "gross sales",
        "8/8 value",
        "8/8ths value",
        "100% value",
        "total value",
        "value",
        "gross",
    ),
    "owner_gross": (
        "owner gross",
        "owner gross value",
        "owner value",
        "owner amount",
        "owner share",
        "your gross",
        "gross owner value",
        "owner gross amount",
        "owner sales",
    ),
    "owner_taxes": (
        "taxes",
        "tax",
        "owner taxes",
        "owner tax",
        "total taxes",
        "total tax",
        "production taxes",
    ),
    "owner_deductions": (
        "deductions",
        "owner deductions",
        "total deductions",
        "deducts",
        "deduct",
        "post production",
        "post production costs",
        "post production deductions",
        "ppc",
    ),
    "owner_net": (
        "owner net",
        "owner net value",
        "net value",
        "net amount",
        "net owner value",
        "net revenue",
        "net due",
        "amount paid",
        "your net",
        "net",
    ),
    "check_no": ("check no", "check number", "check #", "chk no", "chk #", "check"),
    "check_date": ("check date", "chk date", "payment date", "pay date"),
    "check_amount": ("check amount", "chk amount", "check total", "payment amount"),
    "operator_name": ("operator", "operator name", "payor", "payor name", "payer", "remitter"),
    "owner_name": ("owner name", "owner"),
    "owner_no": ("owner no", "owner number", "owner #", "owner id", "owner code"),
}

CHARGE_ALIASES: dict[str, tuple[str, str]] = {
    # taxes
    "severance": ("tax", "severance"),
    "severance tax": ("tax", "severance"),
    "sev tax": ("tax", "severance"),
    "gross prod tax": ("tax", "severance"),
    "gross production tax": ("tax", "severance"),
    "production tax": ("tax", "severance"),
    "prod tax": ("tax", "severance"),
    "gas prod tax": ("tax", "severance"),
    "oil prod tax": ("tax", "severance"),
    "extraction tax": ("tax", "extraction"),
    "oil extraction tax": ("tax", "extraction"),
    "conservation": ("tax", "conservation"),
    "conservation tax": ("tax", "conservation"),
    "ad valorem": ("tax", "ad_valorem"),
    "ad valorem tax": ("tax", "ad_valorem"),
    "ad val": ("tax", "ad_valorem"),
    "other taxes": ("tax", "other_tax"),
    "other tax": ("tax", "other_tax"),
    # deductions
    "gathering": ("deduction", "gathering"),
    "gathering fee": ("deduction", "gathering"),
    "gath": ("deduction", "gathering"),
    "compression": ("deduction", "compression"),
    "comp": ("deduction", "compression"),
    "processing": ("deduction", "processing"),
    "processing fee": ("deduction", "processing"),
    "proc": ("deduction", "processing"),
    "transportation": ("deduction", "transportation"),
    "transport": ("deduction", "transportation"),
    "trans": ("deduction", "transportation"),
    "trucking": ("deduction", "transportation"),
    "treating": ("deduction", "treating"),
    "dehydration": ("deduction", "dehydration"),
    "dehy": ("deduction", "dehydration"),
    "fuel": ("deduction", "fuel"),
    "fuel gas": ("deduction", "fuel"),
    "marketing": ("deduction", "marketing"),
    "marketing fee": ("deduction", "marketing"),
    "mktg": ("deduction", "marketing"),
    "other deductions": ("deduction", "other"),
    "other deduction": ("deduction", "other"),
    "other": ("deduction", "other"),
}

LINE_FIELDS = (
    "property_no",
    "well_name",
    "api_no",
    "county",
    "state",
    "prod_month",
    "product",
    "interest_type",
    "decimal",
    "volume",
    "unit",
    "price",
    "gross_value",
    "owner_gross",
    "owner_taxes",
    "owner_deductions",
    "owner_net",
)
MONEY_FIELDS = ("gross_value", "owner_gross", "owner_taxes", "owner_deductions", "owner_net")


def _alias_index(
    extra: dict[str, tuple[str, ...]] | None = None,
) -> dict[str, str]:
    index: dict[str, str] = {}
    for fld, aliases in FIELD_ALIASES.items():
        for a in aliases:
            index.setdefault(a, fld)
    if extra:
        for fld, aliases in extra.items():
            for a in aliases:
                index[normalize_header(a)] = fld
    return index


def match_header_cell(
    text: str, extra: dict[str, tuple[str, ...]] | None = None
) -> tuple[str, str] | None:
    """Return ``("field", name)`` or ``("charge", alias)`` for one header cell, or ``None``."""
    h = normalize_header(text)
    if not h:
        return None
    fields = _alias_index(extra)
    if h in fields:
        return ("field", fields[h])
    if h in CHARGE_ALIASES:
        return ("charge", h)
    # "Owner Net Value ($)" or "Severance Tax Amount": longest alias contained as whole words.
    best: tuple[int, tuple[str, str]] | None = None
    for alias, fld in fields.items():
        if len(alias) > 2 and re.search(rf"(?<![a-z0-9]){re.escape(alias)}(?![a-z0-9])", h):
            cand = (len(alias), ("field", fld))
            if best is None or cand[0] > best[0]:
                best = cand
    for alias in CHARGE_ALIASES:
        if len(alias) > 3 and re.search(rf"(?<![a-z0-9]){re.escape(alias)}(?![a-z0-9])", h):
            cand = (len(alias), ("charge", alias))
            if best is None or cand[0] > best[0]:
                best = cand
    return best[1] if best else None


@dataclass
class ColumnMap:
    """Which column index holds which field."""

    fields: dict[str, int] = field(default_factory=dict)
    charges: dict[int, tuple[str, str, str]] = field(default_factory=dict)
    headers: list[str] = field(default_factory=list)
    percent_decimal: bool = False

    @property
    def score(self) -> int:
        return len(self.fields) + len(self.charges)

    def is_ledger(self) -> bool:
        has_money = any(f in self.fields for f in ("owner_net", "owner_gross", "gross_value"))
        return "prod_month" in self.fields and has_money and len(self.fields) >= 4


def map_header(
    cells: list[str], extra_aliases: dict[str, tuple[str, ...]] | None = None
) -> ColumnMap:
    cmap = ColumnMap(headers=[str(c) for c in cells])
    for i, cell in enumerate(cells):
        match = match_header_cell(cell, extra_aliases)
        if match is None:
            continue
        kind, name = match
        if kind == "field":
            if name in cmap.fields:
                continue
            cmap.fields[name] = i
            if name == "decimal":
                h = normalize_header(cell)
                cmap.percent_decimal = "%" in h or "percent" in h
        else:
            ckind, category = CHARGE_ALIASES[name]
            cmap.charges[i] = (ckind, category, clean_text(cell) or name)
    return cmap


def find_header(
    rows: list[list[str]],
    extra_aliases: dict[str, tuple[str, ...]] | None = None,
    max_scan: int = 40,
) -> tuple[int, ColumnMap] | None:
    """Find the first row that looks like a ledger header."""
    best: tuple[int, ColumnMap] | None = None
    for i, row in enumerate(rows[:max_scan]):
        cmap = map_header(row, extra_aliases)
        if cmap.is_ledger() and (best is None or cmap.score > best[1].score):
            best = (i, cmap)
            if cmap.score >= 8:
                break
    return best


def _cell(row: list[str], idx: int | None) -> str | None:
    if idx is None or idx >= len(row):
        return None
    value = row[idx]
    return value if value not in ("", None) else None


def row_value(row: list[str], cmap: ColumnMap, name: str) -> str | None:
    return _cell(row, cmap.fields.get(name))


def row_to_line(
    row: list[str],
    cmap: ColumnMap,
    *,
    page: int | None = None,
    defaults: dict[str, str | None] | None = None,
) -> Line | None:
    """Convert one table row to a :class:`Line`; ``None`` for totals and blank rows."""
    get = lambda name: row_value(row, cmap, name)  # noqa: E731
    defaults = defaults or {}

    prod_month = parse_month(get("prod_month"))
    if prod_month is None:
        return None
    first = (row[0] if row else "") or ""
    if re.match(r"^\s*(sub)?total", str(first), re.IGNORECASE):
        return None

    product = parse_product(get("product"))
    decimal_raw = get("decimal")
    decimal = parse_decimal_interest(decimal_raw, percent=cmap.percent_decimal)
    if decimal is not None and decimal > 1:
        decimal = decimal / 100.0

    line = Line(
        prod_month=prod_month,
        product=product,
        property_no=clean_text(get("property_no")) or defaults.get("property_no"),
        well_name=clean_text(get("well_name")) or defaults.get("well_name"),
        api_no=clean_text(get("api_no")) or defaults.get("api_no"),
        county=clean_text(get("county")) or defaults.get("county"),
        state=clean_text(get("state")) or defaults.get("state"),
        interest_type=parse_interest_type(get("interest_type")),
        decimal=decimal,
        volume=parse_number(get("volume")),
        unit=(clean_text(get("unit")) or default_unit(product)),
        price=parse_number(get("price")),
        gross_value=parse_number(get("gross_value")),
        owner_gross=parse_number(get("owner_gross")),
        owner_taxes=_abs(parse_number(get("owner_taxes"))),
        owner_deductions=_abs(parse_number(get("owner_deductions"))),
        owner_net=parse_number(get("owner_net")),
        page=page,
        raw=" | ".join(str(c) for c in row if c not in (None, "")),
    )
    for idx, (kind, category, label) in cmap.charges.items():
        amount = parse_number(_cell(row, idx))
        if amount:
            line.charges.append(
                Charge(kind=kind, category=category, label=label, amount=round(abs(amount), 2))
            )
    if line.unit:
        line.unit = line.unit.upper()
    if all(getattr(line, f) is None for f in MONEY_FIELDS) and not line.charges:
        return None
    return complete_line(line)


def _abs(value: float | None) -> float | None:
    return None if value is None else abs(value)


def statement_fields(row: list[str], cmap: ColumnMap) -> dict[str, object]:
    """Statement-level values a CSV export repeats on every row."""
    return {
        "operator_name": clean_text(row_value(row, cmap, "operator_name")),
        "owner_name": clean_text(row_value(row, cmap, "owner_name")),
        "owner_no": clean_text(row_value(row, cmap, "owner_no")),
        "check_no": clean_text(row_value(row, cmap, "check_no")),
        "check_date": parse_date(row_value(row, cmap, "check_date")),
        "check_amount": parse_number(row_value(row, cmap, "check_amount")),
    }
