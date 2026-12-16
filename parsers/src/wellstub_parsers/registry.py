"""Discover parser plugins and choose the best one for a file.

Plugins come from three places, in this order:

1. the parsers built into this package;
2. installed packages that declare an entry point in the ``wellstub.parsers`` group;
3. ``*.py`` files in a plugin folder (Wellstub passes its own parsers folder), so a
   community parser can be used by dropping one file in, without installing Python.

A later plugin with the same ``id`` replaces an earlier one, so a newer community
parser can override a built-in.
"""

from __future__ import annotations

import importlib.util
import inspect
import sys
from collections.abc import Iterable
from dataclasses import dataclass, field
from importlib.metadata import entry_points
from pathlib import Path

from wellstub_parsers.base import ParseError, ParseOutcome, Parser, ParserInfo
from wellstub_parsers.plugins import BUILTIN_PARSERS
from wellstub_parsers.source import SourceDocument, SourceError

MIN_CONFIDENCE = 0.2
ENTRY_POINT_GROUP = "wellstub.parsers"


class UnrecognizedFile(Exception):
    def __init__(self, message: str, candidates: list[tuple[str, float]]):
        super().__init__(message)
        self.candidates = candidates


@dataclass
class Registry:
    parsers: dict[str, tuple[type[Parser], ParserInfo]] = field(default_factory=dict)
    load_errors: list[str] = field(default_factory=list)

    def add(self, cls: type[Parser], origin: str, location: str | None = None) -> None:
        if not cls.id:
            self.load_errors.append(f"{cls.__name__} from {location or origin} has no id")
            return
        self.parsers[cls.id] = (cls, cls.info(origin, location))

    def infos(self) -> list[ParserInfo]:
        return [info for _, info in self.parsers.values()]

    def get(self, parser_id: str) -> type[Parser]:
        try:
            return self.parsers[parser_id][0]
        except KeyError:
            raise KeyError(f"No parser with id '{parser_id}'") from None

    def rank(self, src: SourceDocument) -> list[tuple[float, type[Parser]]]:
        scored: list[tuple[float, int, type[Parser]]] = []
        for cls, _info in self.parsers.values():
            if src.suffix not in cls.file_types:
                continue
            try:
                score = float(cls().detect(src))
            except SourceError:
                raise
            except Exception as exc:  # a broken plugin must not stop the import
                self.load_errors.append(f"{cls.id}.detect failed: {exc}")
                score = 0.0
            scored.append((max(0.0, min(1.0, score)), cls.priority, cls))
        scored.sort(key=lambda t: (t[0], t[1]), reverse=True)
        return [(s, cls) for s, _, cls in scored]

    def parse(self, src: SourceDocument, parser_id: str | None = None) -> ParseOutcome:
        if parser_id:
            cls = self.get(parser_id)
            parser = cls()
            docs = parser.parse(src)
            return ParseOutcome(self.parsers[cls.id][1], 1.0, docs, parser.warnings)

        ranked = self.rank(src)
        candidates = [(cls.id, round(score, 3)) for score, cls in ranked]
        errors: list[str] = []
        for score, cls in ranked:
            if score < MIN_CONFIDENCE:
                break
            parser = cls()
            try:
                docs = parser.parse(src)
            except ParseError as exc:
                errors.append(f"{cls.id}: {exc}")
                continue
            if docs:
                warnings = list(parser.warnings)
                return ParseOutcome(self.parsers[cls.id][1], round(score, 3), docs, warnings)
        detail = f" ({'; '.join(errors)})" if errors else ""
        raise UnrecognizedFile(
            f"No parser recognized {src.name}{detail}. If this operator's layout is new, "
            "see 'Writing a parser' in the Wellstub docs or open a parser request.",
            candidates,
        )


def _parser_classes(module: object) -> Iterable[type[Parser]]:
    for _, obj in inspect.getmembers(module, inspect.isclass):
        if (
            issubclass(obj, Parser)
            and obj is not Parser
            and obj.__module__ == getattr(module, "__name__", None)
            and getattr(obj, "id", "")
        ):
            yield obj


def load_plugin_file(path: Path) -> list[type[Parser]]:
    name = f"wellstub_user_plugin_{path.stem.replace('-', '_')}"
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise ImportError(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    try:
        spec.loader.exec_module(module)
    except Exception:
        sys.modules.pop(name, None)
        raise
    return list(_parser_classes(module))


def build_registry(
    plugin_dirs: Iterable[str | Path] = (), use_entry_points: bool = True
) -> Registry:
    reg = Registry()
    for cls in BUILTIN_PARSERS:
        reg.add(cls, "builtin")

    if use_entry_points:
        try:
            eps = entry_points(group=ENTRY_POINT_GROUP)
        except Exception as exc:  # pragma: no cover - broken environment
            reg.load_errors.append(f"entry points: {exc}")
            eps = ()
        for ep in eps:
            try:
                obj = ep.load()
                classes = (
                    [obj]
                    if inspect.isclass(obj) and issubclass(obj, Parser)
                    else list(_parser_classes(obj))
                )
                for cls in classes:
                    reg.add(cls, "package", ep.value)
            except Exception as exc:
                reg.load_errors.append(f"{ep.name}: {exc}")

    for d in plugin_dirs:
        folder = Path(d)
        if not folder.is_dir():
            continue
        for path in sorted(folder.glob("*.py")):
            if path.name.startswith("_"):
                continue
            try:
                for cls in load_plugin_file(path):
                    reg.add(cls, "folder", str(path))
            except Exception as exc:
                reg.load_errors.append(f"{path.name}: {type(exc).__name__}: {exc}")
    return reg
