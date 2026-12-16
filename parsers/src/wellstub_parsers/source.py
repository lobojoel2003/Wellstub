"""Load an input file once and expose it in the shapes parsers need."""

from __future__ import annotations

import csv
import hashlib
import io
import re
from dataclasses import dataclass, field
from datetime import date, datetime
from functools import cached_property
from pathlib import Path

PDF_SUFFIXES = {".pdf"}
CSV_SUFFIXES = {".csv", ".tsv", ".txt"}
XLSX_SUFFIXES = {".xlsx", ".xlsm"}
SUPPORTED_SUFFIXES = PDF_SUFFIXES | CSV_SUFFIXES | XLSX_SUFFIXES


class SourceError(Exception):
    """The file cannot be read at all (wrong type, encrypted, empty, scanned)."""


@dataclass
class Word:
    text: str
    x0: float
    x1: float
    top: float

    @property
    def center(self) -> float:
        return (self.x0 + self.x1) / 2


@dataclass
class TextLine:
    words: list[Word]
    top: float
    page: int

    @property
    def text(self) -> str:
        return " ".join(w.text for w in self.words)


@dataclass
class Page:
    number: int
    lines: list[TextLine] = field(default_factory=list)
    width: float = 0.0

    @property
    def text(self) -> str:
        return "\n".join(line.text for line in self.lines)


def _cell_to_str(value: object) -> str:
    if value is None:
        return ""
    if isinstance(value, datetime):
        if value.hour or value.minute or value.second:
            return value.isoformat(sep=" ")
        return value.date().isoformat()
    if isinstance(value, date):
        return value.isoformat()
    if isinstance(value, float) and value.is_integer() and abs(value) < 1e15:
        return str(int(value))
    return str(value).strip()


def _group_lines(words: list[dict], page_no: int, tolerance: float = 2.5) -> list[TextLine]:
    words = sorted(words, key=lambda w: (round(w["top"], 1), w["x0"]))
    lines: list[TextLine] = []
    for w in words:
        word = Word(text=w["text"], x0=w["x0"], x1=w["x1"], top=w["top"])
        if lines and abs(lines[-1].top - word.top) <= tolerance:
            lines[-1].words.append(word)
        else:
            lines.append(TextLine(words=[word], top=word.top, page=page_no))
    for line in lines:
        line.words.sort(key=lambda w: w.x0)
    lines.sort(key=lambda ln: ln.top)
    return lines


class SourceDocument:
    """A statement file loaded lazily: PDF pages and text lines, or CSV/XLSX tables."""

    def __init__(self, path: str | Path, data: bytes | None = None):
        self.path = Path(path)
        self.name = self.path.name
        self.suffix = self.path.suffix.lower()
        if self.suffix not in SUPPORTED_SUFFIXES:
            raise SourceError(
                f"Unsupported file type '{self.suffix or '(none)'}'. "
                "Wellstub reads PDF, CSV, TSV, TXT and XLSX statements."
            )
        self._data = data

    # ------------------------------------------------------------------ basics
    @cached_property
    def data(self) -> bytes:
        if self._data is not None:
            return self._data
        try:
            return self.path.read_bytes()
        except OSError as exc:
            raise SourceError(f"Cannot read {self.name}: {exc.strerror or exc}") from exc

    @cached_property
    def sha256(self) -> str:
        return hashlib.sha256(self.data).hexdigest()

    @property
    def kind(self) -> str:
        if self.suffix in PDF_SUFFIXES:
            return "pdf"
        if self.suffix in XLSX_SUFFIXES:
            return "xlsx"
        return "csv"

    # --------------------------------------------------------------------- PDF
    @cached_property
    def pages(self) -> list[Page]:
        if self.kind != "pdf":
            return []
        import pdfplumber
        from pdfminer.pdfdocument import PDFPasswordIncorrect

        if not self.data.startswith(b"%PDF"):
            raise SourceError(f"{self.name} is not a PDF file.")
        pages: list[Page] = []
        try:
            with pdfplumber.open(io.BytesIO(self.data)) as pdf:
                for i, page in enumerate(pdf.pages, start=1):
                    words = page.extract_words(
                        x_tolerance=1.5, y_tolerance=2, keep_blank_chars=False
                    )
                    pages.append(
                        Page(number=i, lines=_group_lines(words, i), width=float(page.width))
                    )
        except PDFPasswordIncorrect as exc:
            raise SourceError(f"{self.name} is password protected.") from exc
        except SourceError:
            raise
        except Exception as exc:
            raise SourceError(f"{self.name} could not be opened as a PDF: {exc}") from exc
        if pages and not any(p.lines for p in pages):
            raise SourceError(
                f"{self.name} has no text layer; it looks like a scanned image. "
                "Ask the operator for the digital statement or a CSV export."
            )
        return pages

    @cached_property
    def lines(self) -> list[TextLine]:
        return [line for page in self.pages for line in page.lines]

    # ----------------------------------------------------------------- tables
    @cached_property
    def tables(self) -> list[list[list[str]]]:
        """CSV: one table. XLSX: one table per sheet. PDF: empty."""
        if self.kind == "csv":
            return [self._read_csv()]
        if self.kind == "xlsx":
            return self._read_xlsx()
        return []

    def _decode(self) -> str:
        for encoding in ("utf-8-sig", "cp1252", "latin-1"):
            try:
                return self.data.decode(encoding)
            except UnicodeDecodeError:
                continue
        raise SourceError(f"{self.name} is not a text file.")  # pragma: no cover

    def _read_csv(self) -> list[list[str]]:
        text = self._decode()
        if "\x00" in text:
            raise SourceError(f"{self.name} looks like a binary file, not CSV.")
        sample = text[:8192]
        if self.suffix == ".tsv":
            delimiter = "\t"
        else:
            try:
                delimiter = csv.Sniffer().sniff(sample, delimiters=",;\t|").delimiter
            except csv.Error:
                delimiter = ","
        rows = [
            [cell.strip() for cell in row]
            for row in csv.reader(io.StringIO(text), delimiter=delimiter)
        ]
        return [row for row in rows if any(cell for cell in row)]

    def _read_xlsx(self) -> list[list[list[str]]]:
        import openpyxl

        try:
            wb = openpyxl.load_workbook(io.BytesIO(self.data), read_only=True, data_only=True)
        except Exception as exc:
            raise SourceError(f"{self.name} could not be opened as a workbook: {exc}") from exc
        tables = []
        for ws in wb.worksheets:
            rows = [[_cell_to_str(v) for v in row] for row in ws.iter_rows(values_only=True)]
            rows = [row for row in rows if any(cell for cell in row)]
            if rows:
                tables.append(rows)
        wb.close()
        return tables

    # ------------------------------------------------------------------- text
    @cached_property
    def text(self) -> str:
        if self.kind == "pdf":
            return "\n".join(p.text for p in self.pages)
        return "\n".join(",".join(row) for table in self.tables for row in table)

    def search(self, pattern: str, flags: int = re.IGNORECASE) -> re.Match[str] | None:
        return re.search(pattern, self.text, flags)
