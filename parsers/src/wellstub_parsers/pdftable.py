"""Rebuild statement tables from PDF text positions.

Royalty statements are rarely clean ruled tables, so instead of relying on
cell borders this module finds the header line by its words (``Prod Date``,
``Owner Net``...), takes each header phrase's horizontal span as a column, and
drops every word of the following lines into the column it sits under.
"""

from __future__ import annotations

import re
from dataclasses import dataclass

from wellstub_parsers.normalize import normalize_header, parse_number
from wellstub_parsers.source import TextLine, Word
from wellstub_parsers.table import CHARGE_ALIASES, ColumnMap, _alias_index


@dataclass
class Column:
    x0: float
    x1: float
    label: str


@dataclass
class PdfTable:
    columns: list[Column]
    cmap: ColumnMap

    def cells(self, line: TextLine) -> list[str]:
        buckets: list[list[str]] = [[] for _ in self.columns]
        limit = _gap_limit(line.words) if line.words else 0.0
        prev: tuple[Word, int] | None = None
        for word in line.words:
            idx = self._overlapping(word)
            if idx is None and prev is not None and word.x0 - prev[0].x1 <= limit:
                idx = prev[1]  # "OLD BUTTE 1": a word continuing the previous cell
            if idx is None:
                idx = self._column_for(word)
            if idx is not None:
                buckets[idx].append(word.text)
                prev = (word, idx)
        return [" ".join(b) for b in buckets]

    def _overlapping(self, word: Word) -> int | None:
        best_idx, best_overlap = None, 0.0
        for i, col in enumerate(self.columns):
            overlap = min(word.x1, col.x1) - max(word.x0, col.x0)
            if overlap > best_overlap:
                best_idx, best_overlap = i, overlap
        return best_idx

    def _column_for(self, word: Word) -> int | None:
        best_idx = self._overlapping(word)
        if best_idx is not None:
            return best_idx
        if parse_number(word.text) is not None:
            # Numbers are right-aligned: the nearest column whose right edge is past the word.
            right = [i for i, c in enumerate(self.columns) if c.x1 >= word.x1]
            if right:
                return min(right, key=lambda i: self.columns[i].x1 - word.x1)
        # Text is left-aligned: the column the word starts in.
        left = [i for i, c in enumerate(self.columns) if c.x0 <= word.x0]
        if left:
            return max(left, key=lambda i: self.columns[i].x0)
        return 0 if self.columns else None


def _gap_limit(words: list[Word]) -> float:
    chars = sum(len(w.text) for w in words) or 1
    width = sum(w.x1 - w.x0 for w in words)
    return max(3.5, 1.3 * width / chars)


def _phrases(
    words: list[Word], extra_aliases: dict[str, tuple[str, ...]] | None
) -> list[tuple[Column, tuple[str, str] | None]]:
    """Greedily join neighbouring header words into the longest known alias."""
    fields = _alias_index(extra_aliases)
    limit = _gap_limit(words)
    out: list[tuple[Column, tuple[str, str] | None]] = []
    i = 0
    while i < len(words):
        matched = False
        for n in (4, 3, 2, 1):
            group = words[i : i + n]
            if len(group) < n:
                continue
            if any(group[k + 1].x0 - group[k].x1 > limit for k in range(n - 1)):
                continue
            label = " ".join(w.text for w in group)
            h = normalize_header(label)
            match: tuple[str, str] | None = None
            if h in fields:
                match = ("field", fields[h])
            elif h in CHARGE_ALIASES:
                match = ("charge", h)
            if match:
                out.append((Column(group[0].x0, group[-1].x1, label), match))
                i += n
                matched = True
                break
        if not matched:
            w = words[i]
            out.append((Column(w.x0, w.x1, w.text), None))
            i += 1
    return out


def _build(
    phrases: list[tuple[Column, tuple[str, str] | None]],
) -> PdfTable:
    cmap = ColumnMap()
    columns = []
    for idx, (col, match) in enumerate(phrases):
        columns.append(col)
        cmap.headers.append(col.label)
        if match is None:
            continue
        kind, name = match
        if kind == "field":
            if name not in cmap.fields:
                cmap.fields[name] = idx
                if name == "decimal":
                    h = normalize_header(col.label)
                    cmap.percent_decimal = "%" in h or "percent" in h
        else:
            ckind, category = CHARGE_ALIASES[name]
            cmap.charges[idx] = (ckind, category, col.label)
    return PdfTable(columns=columns, cmap=cmap)


def header_from_line(
    line: TextLine, extra_aliases: dict[str, tuple[str, ...]] | None = None
) -> PdfTable | None:
    table = _build(_phrases(line.words, extra_aliases))
    return table if table.cmap.is_ledger() else None


def header_from_two_lines(
    upper: TextLine,
    lower: TextLine,
    extra_aliases: dict[str, tuple[str, ...]] | None = None,
) -> PdfTable | None:
    """Headers printed on two lines (``Owner`` above ``Net``): stack words that overlap."""
    if lower.top - upper.top > 16:
        return None
    groups: list[list[Word]] = []
    for word in sorted(upper.words + lower.words, key=lambda w: w.x0):
        for g in groups:
            gx0 = min(w.x0 for w in g)
            gx1 = max(w.x1 for w in g)
            if min(word.x1, gx1) - max(word.x0, gx0) > 0:
                g.append(word)
                break
        else:
            groups.append([word])
    fields = _alias_index(extra_aliases)
    groups.sort(key=lambda g: min(w.x0 for w in g))
    limit = _gap_limit(upper.words + lower.words)

    def label_of(gs: list[list[Word]]) -> str:
        words = [w for g in gs for w in g]
        return " ".join(w.text for w in sorted(words, key=lambda w: (round(w.top), w.x0)))

    def lookup(label: str) -> tuple[str, str] | None:
        h = normalize_header(label)
        if h in fields:
            return ("field", fields[h])
        if h in CHARGE_ALIASES:
            return ("charge", h)
        return None

    phrases: list[tuple[Column, tuple[str, str] | None]] = []
    i = 0
    while i < len(groups):
        # Neighbouring single-line groups ("Well" "Name") may form one header.
        for n in (3, 2, 1):
            run = groups[i : i + n]
            if len(run) < n:
                continue
            spans = [(min(w.x0 for w in g), max(w.x1 for w in g)) for g in run]
            if any(spans[k + 1][0] - spans[k][1] > limit for k in range(n - 1)):
                continue
            label = label_of(run)
            match = lookup(label)
            if match or n == 1:
                col = Column(spans[0][0], spans[-1][1], label)
                phrases.append((col, match))
                i += n
                break
    table = _build(phrases)
    return table if table.cmap.is_ledger() else None


PROPERTY_LINE_RE = re.compile(
    r"^(?:property|prop|well|lease)\s*(?:#|no\.?|number|id)?\s*[:\-]?\s*"
    r"(?P<no>[A-Z0-9][A-Z0-9\-./]*)\s+(?P<name>.+?)\s*$",
    re.IGNORECASE,
)


def property_from_line(text: str) -> tuple[str, str] | None:
    m = PROPERTY_LINE_RE.match(text.strip())
    if not m:
        return None
    name = re.sub(r"\s+(?:total|subtotal)\b.*$", "", m.group("name"), flags=re.IGNORECASE)
    if re.match(r"^(?:sub)?total\b", m.group("no"), re.IGNORECASE):
        return None
    return m.group("no"), name.strip()
