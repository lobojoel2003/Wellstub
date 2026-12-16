"""Bank or brokerage exports listing the royalty payments that actually arrived."""

from __future__ import annotations

import re

from wellstub_parsers.base import ParseError, Parser
from wellstub_parsers.normalize import clean_text, normalize_header, parse_date, parse_number
from wellstub_parsers.schema import Deposit, DepositList, Document
from wellstub_parsers.source import SourceDocument

CHECK_RE = re.compile(r"\b(?:check|chk|ck|item)\s*(?:no\.?|number|#)?\s*#?\s*(\d{3,})", re.I)
_NOISE = re.compile(
    r"\b(?:mobile|remote|atm|branch|counter)?\s*(?:deposit|dep|credit|ach|eft|"
    r"check|chk|ck|item|no|number|ppd|ccd|co entry|descr|id)\b[#:.]?",
    re.I,
)


def _columns(header: list[str]) -> dict[str, int] | None:
    cols: dict[str, int] = {}
    for i, cell in enumerate(header):
        h = normalize_header(cell)
        if h in {"date", "posting date", "posted date", "transaction date", "post date"}:
            cols.setdefault("date", i)
        elif h in {"description", "memo", "payee", "details", "transaction", "name"}:
            cols.setdefault("description", i)
        elif h in {"amount", "transaction amount"}:
            cols.setdefault("amount", i)
        elif h in {"credit", "credits", "deposit", "deposits", "deposit amount"}:
            cols.setdefault("credit", i)
        elif h in {"check no", "check number", "check #", "reference", "ref", "ref no"}:
            cols.setdefault("reference", i)
        elif h in {"prod date", "production date", "product", "decimal", "owner net"}:
            return None  # a statement, not a bank export
    if "date" in cols and "description" in cols and ("amount" in cols or "credit" in cols):
        return cols
    return None


class BankDepositsParser(Parser):
    id = "bank-deposits"
    name = "Bank deposit export"
    version = "1.0.0"
    description = (
        "Reads a bank CSV or Excel export (Date, Description, Amount or Credit) so Wellstub "
        "can match each royalty check to the money that reached the account."
    )
    file_types = (".csv", ".tsv", ".txt", ".xlsx", ".xlsm")

    def detect(self, src: SourceDocument) -> float:
        for table in src.tables:
            if table and _columns(table[0]) is not None:
                text = " ".join(" ".join(r) for r in table[1:50]).lower()
                return 0.8 if ("deposit" in text or "check" in text) else 0.65
        return 0.0

    def parse(self, src: SourceDocument) -> list[Document]:
        deposits: list[Deposit] = []
        for table in src.tables:
            cols = _columns(table[0]) if table else None
            if cols is None:
                continue
            for row in table[1:]:

                def cell(key: str, row: list[str] = row, cols: dict[str, int] = cols) -> str | None:
                    idx = cols.get(key)
                    return row[idx] if idx is not None and idx < len(row) else None

                date = parse_date(cell("date"))
                amount = parse_number(cell("credit")) if "credit" in cols else None
                if amount is None:
                    amount = parse_number(cell("amount"))
                if date is None or amount is None or amount <= 0:
                    continue
                desc = clean_text(cell("description")) or ""
                ref = clean_text(cell("reference"))
                m = CHECK_RE.search(desc) or (CHECK_RE.search(f"check {ref}") if ref else None)
                payer = clean_text(_NOISE.sub(" ", CHECK_RE.sub(" ", desc)))
                deposits.append(
                    Deposit(
                        date=date,
                        amount=round(amount, 2),
                        payer=payer,
                        reference=desc or ref,
                        check_no=m.group(1) if m else None,
                    )
                )
        if not deposits:
            raise ParseError("No deposits (positive amounts with a date) were found.")
        return [DepositList(deposits=deposits)]
