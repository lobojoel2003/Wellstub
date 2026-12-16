"""``wellstub-extract``: the command the Wellstub app runs to read statement files.

Every command prints JSON on stdout so the app never has to scrape text:

    wellstub-extract parse FILE [FILE ...] [--parser ID] [--plugin-dir DIR]
    wellstub-extract detect FILE [--plugin-dir DIR]
    wellstub-extract list-parsers [--plugin-dir DIR]
    wellstub-extract version

``parse`` with several files prints one JSON object per line (JSON Lines), so
the app can import a folder of statements with a single process start.
"""

from __future__ import annotations

import argparse
import json
import sys
from dataclasses import asdict
from pathlib import Path
from typing import Any

from wellstub_parsers import __version__
from wellstub_parsers.base import ParseError
from wellstub_parsers.registry import Registry, UnrecognizedFile, build_registry
from wellstub_parsers.schema import SCHEMA_VERSION
from wellstub_parsers.source import SourceDocument, SourceError


def _emit(obj: dict[str, Any], pretty: bool) -> None:
    sys.stdout.write(json.dumps(obj, indent=2 if pretty else None, ensure_ascii=False))
    sys.stdout.write("\n")
    sys.stdout.flush()


def _error(path: str, code: str, message: str, **extra: Any) -> dict[str, Any]:
    return {
        "ok": False,
        "schema_version": SCHEMA_VERSION,
        "extractor_version": __version__,
        "source": {"path": path, "file_name": Path(path).name},
        "error": {"code": code, "message": message},
        **extra,
    }


def parse_file(reg: Registry, path: str, parser_id: str | None = None) -> dict[str, Any]:
    p = Path(path)
    if not p.is_file():
        return _error(path, "not_found", f"File not found: {path}")
    try:
        src = SourceDocument(p)
        outcome = reg.parse(src, parser_id)
    except SourceError as exc:
        return _error(path, "unreadable", str(exc))
    except UnrecognizedFile as exc:
        cands = [{"id": i, "confidence": c} for i, c in exc.candidates]
        return _error(path, "unrecognized", str(exc), candidates=cands)
    except KeyError as exc:
        return _error(path, "unknown_parser", str(exc.args[0]))
    except ParseError as exc:
        return _error(path, "parse_failed", str(exc))
    except Exception as exc:  # pragma: no cover - last resort so one file never kills a batch
        return _error(path, "internal", f"{type(exc).__name__}: {exc}")

    return {
        "ok": True,
        "schema_version": SCHEMA_VERSION,
        "extractor_version": __version__,
        "source": {
            "path": str(p),
            "file_name": p.name,
            "sha256": src.sha256,
            "kind": src.kind,
            "pages": len(src.pages) if src.kind == "pdf" else None,
        },
        "parser": {
            "id": outcome.parser.id,
            "name": outcome.parser.name,
            "version": outcome.parser.version,
            "origin": outcome.parser.origin,
            "confidence": outcome.confidence,
        },
        "documents": [asdict(d) for d in outcome.documents],
        "warnings": outcome.warnings,
    }


def _build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(
        prog="wellstub-extract",
        description="Read oil and gas royalty statements into normalized JSON.",
    )
    ap.add_argument("--version", action="version", version=f"wellstub-extract {__version__}")
    sub = ap.add_subparsers(dest="command", required=True)

    def plugin_opts(p: argparse.ArgumentParser) -> None:
        p.add_argument(
            "--plugin-dir",
            action="append",
            default=[],
            metavar="DIR",
            help="folder of extra parser .py files (repeatable)",
        )
        p.add_argument("--no-entry-points", action="store_true", help=argparse.SUPPRESS)

    p_parse = sub.add_parser("parse", help="parse statement files")
    p_parse.add_argument("files", nargs="+")
    p_parse.add_argument("--parser", dest="parser_id", help="force a parser by id")
    p_parse.add_argument("--pretty", action="store_true", help="indent JSON (single file)")
    plugin_opts(p_parse)

    p_detect = sub.add_parser("detect", help="score every parser against a file")
    p_detect.add_argument("file")
    plugin_opts(p_detect)

    p_list = sub.add_parser("list-parsers", help="list available parsers")
    plugin_opts(p_list)

    sub.add_parser("version", help="print version information")
    return ap


def main(argv: list[str] | None = None) -> int:
    args = _build_parser().parse_args(argv)

    if args.command == "version":
        _emit(
            {
                "extractor_version": __version__,
                "schema_version": SCHEMA_VERSION,
                "python": sys.version.split()[0],
            },
            False,
        )
        return 0

    reg = build_registry(args.plugin_dir, use_entry_points=not args.no_entry_points)

    if args.command == "list-parsers":
        _emit(
            {
                "extractor_version": __version__,
                "schema_version": SCHEMA_VERSION,
                "parsers": [asdict(i) for i in reg.infos()],
                "load_errors": reg.load_errors,
            },
            False,
        )
        return 0

    if args.command == "detect":
        try:
            src = SourceDocument(args.file)
            ranked = reg.rank(src)
        except SourceError as exc:
            _emit(_error(args.file, "unreadable", str(exc)), False)
            return 2
        _emit(
            {
                "ok": True,
                "file_name": Path(args.file).name,
                "scores": [{"id": cls.id, "confidence": round(s, 3)} for s, cls in ranked],
            },
            False,
        )
        return 0

    failures = 0
    for path in args.files:
        result = parse_file(reg, path, args.parser_id)
        if reg.load_errors:
            result.setdefault("plugin_errors", list(reg.load_errors))
        failures += 0 if result["ok"] else 1
        _emit(result, args.pretty and len(args.files) == 1)
    return 0 if failures == 0 else 2


if __name__ == "__main__":  # pragma: no cover
    raise SystemExit(main())
