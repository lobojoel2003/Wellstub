"""Form 1099-MISC (royalties in box 2), as a PDF or a summary spreadsheet."""

from __future__ import annotations

import re

from wellstub_parsers.base import ParseError, Parser
from wellstub_parsers.normalize import clean_text, normalize_header, parse_number
from wellstub_parsers.schema import Document, TaxForm
from wellstub_parsers.source import SourceDocument

_MONEY = r"\$?\s*(\(?-?[\d,]+\.\d{2}\)?)"
ROYALTIES_RE = re.compile(r"\b2\s*\.?\s*Royalties[^\d$\n]{0,40}" + _MONEY, re.IGNORECASE)
ROYALTIES_LOOSE_RE = re.compile(r"Royalties[^\d$]{0,60}" + _MONEY, re.IGNORECASE)
FED_RE = re.compile(r"\b4\s*\.?\s*Federal income tax withheld[^\d$\n]{0,40}" + _MONEY, re.I)
STATE_RE = re.compile(r"\b16\s*\.?\s*State tax withheld[^\d$\n]{0,40}" + _MONEY, re.I)
YEAR_RES = (
    re.compile(r"(?:calendar|tax)\s+year\s*:?\s*(20\d{2})", re.IGNORECASE),
    re.compile(r"\bfor\s+(20\d{2})\b", re.IGNORECASE),
    re.compile(r"\b(20\d{2})\s+Form\s+1099", re.IGNORECASE),
    re.compile(r"1099-?MISC\D{0,30}(20\d{2})", re.IGNORECASE),
)
PAYER_TIN_RE = re.compile(r"PAYER'?S\s+TIN\s*:?\s*([0-9X*]{2}-?[0-9X*]{7})", re.IGNORECASE)


def _after_label(text: str, label: str) -> str | None:
    lines = [ln.strip() for ln in text.splitlines()]
    for i, line in enumerate(lines):
        m = re.search(label + r"[^:]*:?\s*(.*)$", line, re.IGNORECASE)
        if not m:
            continue
        inline = clean_text(m.group(1))
        if (
            inline
            and len(inline) > 3
            and not re.search(r"\b(street|city|tin|address)\b", inline, re.I)
        ):
            return inline
        for nxt in lines[i + 1 : i + 3]:
            if nxt and re.search(r"[A-Za-z]{3}", nxt):
                return clean_text(nxt)
    return None


class Form1099Parser(Parser):
    id = "form-1099-misc"
    name = "Form 1099-MISC"
    version = "1.0.0"
    description = (
        "Reads royalty 1099-MISC forms (box 2, plus withholding in boxes 4 and 16) from "
        "PDFs, or a spreadsheet with Payer, Tax Year and Royalties columns."
    )
    file_types = (".pdf", ".csv", ".tsv", ".txt", ".xlsx", ".xlsm")

    def detect(self, src: SourceDocument) -> float:
        if src.kind == "pdf":
            text = "\n".join(p.text for p in src.pages[:4])
            if re.search(r"1099\s*-?\s*MISC", text, re.I) and re.search(r"royalt", text, re.I):
                return 0.95
            return 0.0
        for table in src.tables:
            if self._summary_columns(table[0]) is not None:
                return 0.85
        return 0.0

    @staticmethod
    def _summary_columns(header: list[str]) -> dict[str, int] | None:
        cols: dict[str, int] = {}
        for i, cell in enumerate(header):
            h = normalize_header(cell)
            if h in {"payer", "payer name", "operator", "payor", "company"}:
                cols.setdefault("payer", i)
            elif h in {"tax year", "year"}:
                cols.setdefault("year", i)
            elif "royalt" in h:
                cols.setdefault("royalties", i)
            elif "federal" in h and "withh" in h:
                cols.setdefault("federal", i)
            elif "state" in h and "withh" in h:
                cols.setdefault("state", i)
            elif h in {"payer tin", "tin", "ein"}:
                cols.setdefault("tin", i)
        if {"payer", "year", "royalties"} <= cols.keys():
            return cols
        return None

    def parse(self, src: SourceDocument) -> list[Document]:
        forms = self._parse_pdf(src) if src.kind == "pdf" else self._parse_table(src)
        if not forms:
            raise ParseError("No 1099 royalty amount was found.")
        return forms

    def _parse_pdf(self, src: SourceDocument) -> list[Document]:
        forms: list[Document] = []
        for page in src.pages:
            text = page.text
            m = ROYALTIES_RE.search(text) or ROYALTIES_LOOSE_RE.search(text)
            if not m:
                continue
            royalties = parse_number(m.group(1))
            year = None
            for rx in YEAR_RES:
                if ym := rx.search(text):
                    year = int(ym.group(1))
                    break
            if year is None or royalties is None:
                self.warn(f"Page {page.number}: found a royalty amount but no tax year.")
                continue
            payer = _after_label(text, r"PAYER'?S\s+name") or "Unknown payer"
            payer = re.split(r"\s+(?:\d+\s|PAYER|RECIPIENT|OMB)", payer)[0].strip(" ,")
            recipient = _after_label(text, r"RECIPIENT'?S\s+name")
            if recipient:
                recipient = re.split(r"\s+(?:\d+\s|PAYER|RECIPIENT)", recipient)[0].strip(" ,")
            fed = FED_RE.search(text)
            state = STATE_RE.search(text)
            tin = PAYER_TIN_RE.search(text)
            forms.append(
                TaxForm(
                    payer_name=payer,
                    tax_year=year,
                    royalties=royalties,
                    recipient_name=recipient,
                    federal_withheld=parse_number(fed.group(1)) if fed else None,
                    state_withheld=parse_number(state.group(1)) if state else None,
                    payer_tin=tin.group(1) if tin else None,
                )
            )
        return forms

    def _parse_table(self, src: SourceDocument) -> list[Document]:
        forms: list[Document] = []
        for table in src.tables:
            cols = self._summary_columns(table[0])
            if cols is None:
                continue
            for row in table[1:]:

                def cell(key: str, row: list[str] = row, cols: dict[str, int] = cols) -> str | None:
                    idx = cols.get(key)
                    return row[idx] if idx is not None and idx < len(row) else None

                royalties = parse_number(cell("royalties"))
                year = parse_number(cell("year"))
                payer = clean_text(cell("payer"))
                if royalties is None or year is None or not payer:
                    continue
                forms.append(
                    TaxForm(
                        payer_name=payer,
                        tax_year=int(year),
                        royalties=royalties,
                        federal_withheld=parse_number(cell("federal")),
                        state_withheld=parse_number(cell("state")),
                        payer_tin=clean_text(cell("tin")),
                    )
                )
        return forms
