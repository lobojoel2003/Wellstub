"""CSV, TSV and Excel exports from operator owner portals."""

from __future__ import annotations

import re
from typing import ClassVar

from wellstub_parsers.base import ParseError, Parser
from wellstub_parsers.meta import find_meta
from wellstub_parsers.normalize import clean_text
from wellstub_parsers.schema import Document, Statement
from wellstub_parsers.source import SourceDocument
from wellstub_parsers.table import find_header, row_to_line, statement_fields


class GenericTableParser(Parser):
    id = "generic-table"
    name = "Generic CSV / Excel statement"
    version = "1.0.0"
    description = (
        "Reads check-detail exports (CSV, TSV, XLSX) from owner portals by recognizing "
        "column headers such as Prod Date, Product, Decimal, Owner Gross and Owner Net."
    )
    file_types = (".csv", ".tsv", ".txt", ".xlsx", ".xlsm")
    #: Extra header names for subclasses, e.g. ``{"owner_net": ("pmt amt",)}``.
    extra_aliases: ClassVar[dict[str, tuple[str, ...]]] = {}

    def detect(self, src: SourceDocument) -> float:
        best = 0.0
        for table in src.tables:
            found = find_header(table, self.extra_aliases)
            if not found:
                continue
            _, cmap = found
            score = 0.6
            if "check_no" in cmap.fields or "check_date" in cmap.fields:
                score += 0.1
            if "operator_name" in cmap.fields:
                score += 0.05
            best = max(best, score)
        return best

    def parse(self, src: SourceDocument) -> list[Document]:
        statements: dict[tuple, Statement] = {}
        for table in src.tables:
            found = find_header(table, self.extra_aliases)
            if not found:
                continue
            header_idx, cmap = found
            preamble = "\n".join(
                " ".join(c for c in row if c).replace(" :", ":") for row in table[:header_idx]
            )
            preamble = re.sub(r"(?im)^(\w[\w #]*?),\s*", r"\1: ", preamble)
            meta = find_meta(preamble) if preamble.strip() else None
            for row in table[header_idx + 1 :]:
                line = row_to_line(row, cmap)
                if line is None:
                    continue
                sf = statement_fields(row, cmap)
                operator = sf["operator_name"] or (meta.operator_name if meta else None)
                check_no = sf["check_no"] or (meta.check_no if meta else None)
                check_date = sf["check_date"] or (meta.check_date if meta else None)
                key = (operator, check_no, check_date)
                st = statements.get(key)
                if st is None:
                    st = Statement(
                        operator_name=str(operator or "Unknown operator"),
                        owner_name=sf["owner_name"] or (meta.owner_name if meta else None),
                        owner_no=sf["owner_no"] or (meta.owner_no if meta else None),
                        check_no=check_no,
                        check_date=check_date,
                        check_amount=sf["check_amount"]
                        if sf["check_amount"] is not None
                        else (meta.check_amount if meta else None),
                    )
                    statements[key] = st
                elif st.check_amount is None and sf["check_amount"] is not None:
                    st.check_amount = sf["check_amount"]
                st.lines.append(line)
        if not statements:
            raise ParseError("Found a statement header but no rows with a production month.")
        for st in statements.values():
            if st.operator_name == "Unknown operator":
                self.warn(
                    "The file does not name the operator, so its lines were filed under "
                    "'Unknown operator'. Rename it in Settings > Operators."
                )
            if not st.check_no:
                self.warn("No check number column was found; statements are grouped by date.")
            st.operator_name = clean_text(st.operator_name) or "Unknown operator"
        return list(statements.values())
