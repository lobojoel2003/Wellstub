"""The parser plugin interface."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import TYPE_CHECKING, ClassVar

if TYPE_CHECKING:
    from wellstub_parsers.schema import Document
    from wellstub_parsers.source import SourceDocument


class ParseError(Exception):
    """The parser recognized the file but could not read usable records from it."""


@dataclass
class ParserInfo:
    id: str
    name: str
    version: str
    description: str
    file_types: list[str]
    operators: list[str]
    origin: str = "builtin"
    location: str | None = None


class Parser:
    """Base class for statement parsers.

    Subclasses set the class attributes and implement :meth:`detect` and
    :meth:`parse`. A fresh instance is created for every file, so a parser may
    keep per-file state on ``self``.

    ``detect`` returns a confidence from 0 to 1. Return 0 quickly for files
    that are clearly not yours; an operator-specific parser that sees its
    operator's name and layout should return 0.9 or more so it wins over the
    generic parsers.
    """

    id: ClassVar[str] = ""
    name: ClassVar[str] = ""
    version: ClassVar[str] = "1.0.0"
    description: ClassVar[str] = ""
    file_types: ClassVar[tuple[str, ...]] = (".pdf",)
    operators: ClassVar[tuple[str, ...]] = ()
    priority: ClassVar[int] = 0

    def __init__(self) -> None:
        self.warnings: list[str] = []

    def warn(self, message: str) -> None:
        if message not in self.warnings:
            self.warnings.append(message)

    def detect(self, src: SourceDocument) -> float:  # pragma: no cover - interface
        raise NotImplementedError

    def parse(self, src: SourceDocument) -> list[Document]:  # pragma: no cover - interface
        raise NotImplementedError

    @classmethod
    def info(cls, origin: str = "builtin", location: str | None = None) -> ParserInfo:
        return ParserInfo(
            id=cls.id,
            name=cls.name,
            version=cls.version,
            description=cls.description,
            file_types=list(cls.file_types),
            operators=list(cls.operators),
            origin=origin,
            location=location,
        )


@dataclass
class ParseOutcome:
    parser: ParserInfo
    confidence: float
    documents: list[Document] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)
