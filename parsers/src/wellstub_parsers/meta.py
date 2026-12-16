"""Find statement header fields (check number, date, amount, owner, operator) in text."""

from __future__ import annotations

import re
from dataclasses import dataclass

from wellstub_parsers.normalize import clean_text, parse_date, parse_number

_STOP = r"(?=\s+(?:owner|check|chk|payment|date|dated|amount|operator|payor|page)\b|\s*$)"

CHECK_NO_RE = re.compile(
    r"\b(?:check|chk|payment|remittance)\s*(?:no\.?|number|num|#)\s*[:#]?\s*([A-Z0-9][A-Z0-9\-]*)",
    re.IGNORECASE,
)
CHECK_DATE_RE = re.compile(
    r"\b(?:check|chk|payment|remittance)\s*date\s*[:#]?\s*"
    r"(\d{1,4}[-/.]\d{1,2}[-/.]\d{1,4}|[A-Za-z]{3,9}\.?\s+\d{1,2},?\s+\d{4})",
    re.IGNORECASE,
)
CHECK_AMOUNT_RE = re.compile(
    r"\b(?:check|chk|payment|remittance|net\s+check)\s*(?:amount|amt|total)\s*[:#]?\s*"
    r"(\(?-?\$?\s*[\d,]+\.\d{2}\)?-?)",
    re.IGNORECASE,
)
OWNER_NO_RE = re.compile(
    r"\bowner\s*(?:no\.?|number|num|#|id|code)\s*[:#]?\s*([A-Z0-9][A-Z0-9\-]*)", re.IGNORECASE
)
OWNER_NAME_RE = re.compile(r"\bowner(?:\s*name)?\s*:\s*(.+?)" + _STOP, re.IGNORECASE | re.MULTILINE)
OPERATOR_RE = re.compile(
    r"\b(?:operator|payor|payer|remitter)(?:\s*name)?\s*:\s*(.+?)" + _STOP,
    re.IGNORECASE | re.MULTILINE,
)
_TITLE_WORDS = re.compile(
    r"\s+(?:owner|revenue|royalty|remittance|check|payment|joint interest)?\s*"
    r"(?:statement|stub|detail|remittance advice)\b.*$",
    re.IGNORECASE,
)


@dataclass
class StatementMeta:
    operator_name: str | None = None
    owner_name: str | None = None
    owner_no: str | None = None
    check_no: str | None = None
    check_date: str | None = None
    check_amount: float | None = None


def find_meta(text: str) -> StatementMeta:
    meta = StatementMeta()
    if m := CHECK_NO_RE.search(text):
        meta.check_no = m.group(1)
    if m := CHECK_DATE_RE.search(text):
        meta.check_date = parse_date(m.group(1))
    if m := CHECK_AMOUNT_RE.search(text):
        meta.check_amount = parse_number(m.group(1))
    if m := OWNER_NO_RE.search(text):
        meta.owner_no = m.group(1)
    if m := OWNER_NAME_RE.search(text):
        meta.owner_name = clean_text(m.group(1))
    if m := OPERATOR_RE.search(text):
        meta.operator_name = clean_text(m.group(1))
    else:
        meta.operator_name = guess_operator(text)
    return meta


def guess_operator(text: str) -> str | None:
    """The operator's name is nearly always the first line of a statement."""
    for raw in text.splitlines()[:5]:
        line = clean_text(raw)
        if not line or not re.search(r"[A-Za-z]{3}", line):
            continue
        if re.match(r"^(?:page|date|owner|check|statement)\b", line, re.IGNORECASE):
            continue
        name = _TITLE_WORDS.sub("", line).strip(" -:")
        if name:
            return name
    return None
