"""Example operator plugin: the fictional "Prairie Example Operating LLC".

Prairie Example does not exist. Its statements (in ``samples/``) use a
"block" layout that no table parser can read: each well/month/product is a
small block of labelled values rather than a row. This file is the reference
for writing a parser for a real operator's layout; copy it, change the
regular expressions, and drop it in Wellstub's parsers folder.
"""

from __future__ import annotations

import re

from wellstub_parsers.base import ParseError, Parser
from wellstub_parsers.normalize import (
    default_unit,
    normalize_header,
    parse_date,
    parse_decimal_interest,
    parse_interest_type,
    parse_month,
    parse_number,
    parse_product,
)
from wellstub_parsers.schema import Charge, Document, Line, Statement, complete_line
from wellstub_parsers.source import SourceDocument
from wellstub_parsers.table import CHARGE_ALIASES

AMT = r"([\d,]*\.\d{2}-?)"
OWNER_RE = re.compile(r"^Owner (?P<name>.+?) Owner # (?P<no>\S+)$")
CHECK_RE = re.compile(r"^Check (?P<no>\S+) Dated (?P<date>\S+) Amount " + AMT + "$")
PROPERTY_RE = re.compile(
    r"^PROPERTY (?P<no>\d\S*) (?P<name>.+) (?P<county>[A-Z]+) (?P<st>[A-Z]{2})$"
)
PROD_RE = re.compile(
    r"^PROD (?P<month>\d{2}/\d{2}) (?P<product>[A-Z]+) (?P<itype>[A-Z]+) DEC (?P<dec>[\d.]+)$"
)
VOLUME_RE = re.compile(
    r"^VOL (?P<vol>[\d,.]+) (?P<unit>[A-Z]+) PRICE (?P<price>[\d,.]+) "
    r"VALUE (?P<value>[\d,.]+) OWNER " + AMT + "$"
)
NET_RE = re.compile(r"^NET " + AMT + "$")
CHARGE_RE = re.compile(r"([A-Z][A-Z ]*?[A-Z]) " + AMT)


class PrairieExampleParser(Parser):
    id = "prairie-example-operating"
    name = "Prairie Example Operating (sample operator)"
    version = "1.0.0"
    description = (
        "Example plugin for a fictional operator whose statements use a block layout. "
        "Read its source to learn how to write a parser for a real operator."
    )
    file_types = (".pdf",)
    operators = ("Prairie Example Operating LLC",)
    priority = 10

    def detect(self, src: SourceDocument) -> float:
        first = src.pages[0].text.upper() if src.pages else ""
        if "PRAIRIE EXAMPLE OPERATING" in first and "OWNER REMITTANCE DETAIL" in first:
            return 0.97
        return 0.0

    def parse(self, src: SourceDocument) -> list[Document]:
        st = Statement(operator_name="Prairie Example Operating LLC")
        prop: dict[str, str | None] = {}
        line: Line | None = None

        def finish() -> None:
            nonlocal line
            if line is not None:
                st.lines.append(complete_line(line))
                line = None

        for text_line in src.lines:
            text = text_line.text.strip()
            if m := OWNER_RE.match(text):
                st.owner_name, st.owner_no = m.group("name"), m.group("no")
            elif m := CHECK_RE.match(text):
                st.check_no = m.group("no")
                st.check_date = parse_date(m.group("date"))
                st.check_amount = parse_number(m.group(3))
            elif m := PROPERTY_RE.match(text):
                finish()
                prop = {
                    "property_no": m.group("no"),
                    "well_name": m.group("name"),
                    "county": m.group("county"),
                    "state": m.group("st"),
                }
            elif m := PROD_RE.match(text):
                finish()
                product = parse_product(m.group("product"))
                line = Line(
                    prod_month=parse_month(m.group("month")) or "",
                    product=product,
                    interest_type=parse_interest_type(m.group("itype")),
                    decimal=parse_decimal_interest(m.group("dec")),
                    unit=default_unit(product),
                    page=text_line.page,
                    **prop,
                )
            elif line is not None and (m := VOLUME_RE.match(text)):
                line.volume = parse_number(m.group("vol"))
                line.unit = m.group("unit")
                line.price = parse_number(m.group("price"))
                line.gross_value = parse_number(m.group("value"))
                line.owner_gross = parse_number(m.group(5))
            elif line is not None and (m := NET_RE.match(text)):
                line.owner_net = parse_number(m.group(1))
                finish()
            elif line is not None:
                for label, amount in CHARGE_RE.findall(text):
                    kind, category = CHARGE_ALIASES.get(
                        normalize_header(label), ("deduction", "other")
                    )
                    value = parse_number(amount)
                    if value:
                        line.charges.append(
                            Charge(
                                kind=kind,
                                category=category,
                                label=label.title(),
                                amount=round(abs(value), 2),
                            )
                        )
        finish()
        st.lines = [ln for ln in st.lines if ln.prod_month]
        if not st.lines:
            raise ParseError("No PROD blocks were found.")
        return [st]
