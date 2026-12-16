"""PDF statements laid out as a table with a recognizable header row."""

from __future__ import annotations

from typing import ClassVar

from wellstub_parsers.base import ParseError, Parser
from wellstub_parsers.meta import find_meta
from wellstub_parsers.pdftable import (
    PdfTable,
    header_from_line,
    header_from_two_lines,
    property_from_line,
)
from wellstub_parsers.schema import Document, Statement
from wellstub_parsers.source import Page, SourceDocument
from wellstub_parsers.table import row_to_line


def _find_table(
    page: Page, start: int, extra: dict[str, tuple[str, ...]] | None = None
) -> tuple[int, PdfTable] | None:
    """Look for a header at line ``start``: one line, or two stacked lines."""
    line = page.lines[start]
    table = header_from_line(line, extra)
    if table:
        return 1, table
    if start + 1 < len(page.lines):
        table = header_from_two_lines(line, page.lines[start + 1], extra)
        if table:
            return 2, table
    return None


class GenericPdfTableParser(Parser):
    id = "generic-pdf-table"
    name = "Generic PDF statement table"
    version = "1.0.0"
    description = (
        "Reads PDF check stubs that print one row per well, month and product under a "
        "header row (Prod Date, Product, Volume, Price, Decimal, Owner Net...). Handles "
        "headers on one or two lines, property headings above rows, and multi-check PDFs."
    )
    file_types = (".pdf",)
    #: Extra header names for subclasses, e.g. ``{"prod_month": ("svc month",)}``.
    extra_aliases: ClassVar[dict[str, tuple[str, ...]]] = {}

    def detect(self, src: SourceDocument) -> float:
        for page in src.pages[:3]:
            for i in range(len(page.lines)):
                if _find_table(page, i, self.extra_aliases):
                    meta = find_meta(src.pages[0].text)
                    return 0.7 if meta.check_no or meta.check_date else 0.6
        return 0.0

    def _groups(self, src: SourceDocument) -> list[list[Page]]:
        """Split a multi-check PDF wherever the printed check number changes."""
        groups: list[list[Page]] = []
        last = None
        for page in src.pages:
            check = find_meta(page.text).check_no
            if groups and (check is None or check == last):
                groups[-1].append(page)
            else:
                groups.append([page])
            last = check or last
        return groups

    def parse(self, src: SourceDocument) -> list[Document]:
        statements: list[Document] = []
        for pages in self._groups(src):
            meta = find_meta("\n".join(p.text for p in pages))
            st = Statement(
                operator_name=meta.operator_name or "Unknown operator",
                owner_name=meta.owner_name,
                owner_no=meta.owner_no,
                check_no=meta.check_no,
                check_date=meta.check_date,
                check_amount=meta.check_amount,
            )
            defaults: dict[str, str | None] = {}
            for page in pages:
                table: PdfTable | None = None
                skip = 0
                for i, line in enumerate(page.lines):
                    if skip:
                        skip -= 1
                        continue
                    found = _find_table(page, i, self.extra_aliases)
                    if found:
                        used, table = found
                        skip = used - 1
                        continue
                    if table is None:
                        continue
                    row = table.cells(line)
                    parsed = row_to_line(row, table.cmap, page=page.number, defaults=defaults)
                    if parsed:
                        st.lines.append(parsed)
                        continue
                    prop = property_from_line(line.text)
                    if prop:
                        defaults = {"property_no": prop[0], "well_name": prop[1]}
            if st.lines:
                statements.append(st)
                if st.check_amount is None:
                    self.warn("No check amount was printed, so the check total cannot be verified.")
        if not statements:
            raise ParseError("Found a table header but no rows with a production month.")
        return statements
