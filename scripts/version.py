#!/usr/bin/env python3
"""Keep Wellstub's version in step across every manifest.

The version in ``VERSION`` is the source of truth. It must match:

* app/package.json and app/package-lock.json
* app/src-tauri/Cargo.toml and app/src-tauri/Cargo.lock
* app/src-tauri/tauri.conf.json
* parsers/pyproject.toml and parsers/src/wellstub_parsers/__init__.py

Usage:

    python scripts/version.py show
    python scripts/version.py check [--tag v1.2.3]   # CI: all files agree (and match the tag)
    python scripts/version.py bump 1.2.3             # rewrite every file
    python scripts/version.py notes 1.2.3            # print that version's CHANGELOG section
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SEMVER = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?$")


def _read(rel: str) -> str:
    return (ROOT / rel).read_text(encoding="utf-8")


def _write(rel: str, text: str) -> None:
    (ROOT / rel).write_text(text, encoding="utf-8")


def _toml_version(rel: str) -> str | None:
    """The `version = "..."` in a TOML file's [package] or [project] table."""
    text = _read(rel)
    m = re.search(r'^\[(?:package|project)\][^\[]*?^version\s*=\s*"([^"]+)"', text, re.M | re.S)
    return m.group(1) if m else None


def _cargo_lock_version() -> str | None:
    m = re.search(
        r'\[\[package\]\]\nname = "wellstub"\nversion = "([^"]+)"',
        _read("app/src-tauri/Cargo.lock"),
    )
    return m.group(1) if m else None


def current() -> dict[str, str | None]:
    pkg = json.loads(_read("app/package.json"))
    lock = json.loads(_read("app/package-lock.json"))
    conf = json.loads(_read("app/src-tauri/tauri.conf.json"))
    init = re.search(r'__version__ = "([^"]+)"', _read("parsers/src/wellstub_parsers/__init__.py"))
    return {
        "VERSION": _read("VERSION").strip(),
        "app/package.json": pkg.get("version"),
        "app/package-lock.json": lock.get("version"),
        'app/package-lock.json packages[""]': lock.get("packages", {}).get("", {}).get("version"),
        "app/src-tauri/Cargo.toml": _toml_version("app/src-tauri/Cargo.toml"),
        "app/src-tauri/Cargo.lock": _cargo_lock_version(),
        "app/src-tauri/tauri.conf.json": conf.get("version"),
        "parsers/pyproject.toml": _toml_version("parsers/pyproject.toml"),
        "parsers/src/wellstub_parsers/__init__.py": init.group(1) if init else None,
    }


def check(tag: str | None) -> int:
    versions = current()
    expected = versions["VERSION"]
    bad = {k: v for k, v in versions.items() if v != expected}
    if tag is not None:
        want = tag[1:] if tag.startswith("v") else tag
        if want != expected:
            print(f"Tag {tag} does not match VERSION {expected}.", file=sys.stderr)
            return 1
    if not SEMVER.match(expected or ""):
        print(
            f"VERSION {expected!r} is not semantic versioning (MAJOR.MINOR.PATCH).", file=sys.stderr
        )
        return 1
    if bad:
        print(f"These files disagree with VERSION {expected}:", file=sys.stderr)
        for k, v in bad.items():
            print(f"  {k}: {v}", file=sys.stderr)
        print("Run: python scripts/version.py bump <version>", file=sys.stderr)
        return 1
    if f"## [{expected}]" not in _read("CHANGELOG.md"):
        print(f"CHANGELOG.md has no section for [{expected}].", file=sys.stderr)
        return 1
    print(f"All versions are {expected}.")
    return 0


def bump(new: str) -> int:
    if not SEMVER.match(new):
        print(f"{new!r} is not MAJOR.MINOR.PATCH", file=sys.stderr)
        return 1
    _write("VERSION", new + "\n")

    for rel in ("app/package.json",):
        data = json.loads(_read(rel))
        data["version"] = new
        _write(rel, json.dumps(data, indent=2) + "\n")
    lock = json.loads(_read("app/package-lock.json"))
    lock["version"] = new
    lock.setdefault("packages", {}).setdefault("", {})["version"] = new
    _write("app/package-lock.json", json.dumps(lock, indent=2) + "\n")

    conf = _read("app/src-tauri/tauri.conf.json")
    conf = re.sub(r'("version":\s*")[^"]+(")', rf"\g<1>{new}\g<2>", conf, count=1)
    _write("app/src-tauri/tauri.conf.json", conf)

    for rel, table in (
        ("app/src-tauri/Cargo.toml", "package"),
        ("parsers/pyproject.toml", "project"),
    ):
        text = _read(rel)
        text = re.sub(
            rf'(^\[{table}\][^\[]*?^version\s*=\s*")[^"]+(")',
            rf"\g<1>{new}\g<2>",
            text,
            count=1,
            flags=re.M | re.S,
        )
        _write(rel, text)

    lockfile = _read("app/src-tauri/Cargo.lock")
    lockfile = re.sub(
        r'(\[\[package\]\]\nname = "wellstub"\nversion = ")[^"]+(")', rf"\g<1>{new}\g<2>", lockfile
    )
    _write("app/src-tauri/Cargo.lock", lockfile)

    init = _read("parsers/src/wellstub_parsers/__init__.py")
    init = re.sub(r'__version__ = "[^"]+"', f'__version__ = "{new}"', init)
    _write("parsers/src/wellstub_parsers/__init__.py", init)

    print(f"Bumped to {new}. Add a [{new}] section to CHANGELOG.md, commit, then tag v{new}.")
    return 0


def notes(version: str) -> int:
    text = _read("CHANGELOG.md")
    m = re.search(rf"^## \[{re.escape(version)}\][^\n]*\n(.*?)(?=^## \[|\Z)", text, re.M | re.S)
    if not m:
        print(f"No CHANGELOG section for {version}", file=sys.stderr)
        return 1
    body = re.sub(r"^\[[^\]]+\]: .*$", "", m.group(1), flags=re.M).strip()
    print(body)
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="Wellstub version tool")
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("show")
    c = sub.add_parser("check")
    c.add_argument("--tag")
    b = sub.add_parser("bump")
    b.add_argument("version")
    n = sub.add_parser("notes")
    n.add_argument("version")
    args = ap.parse_args()
    if args.cmd == "show":
        print(current()["VERSION"])
        return 0
    if args.cmd == "check":
        return check(args.tag)
    if args.cmd == "bump":
        return bump(args.version)
    return notes(args.version)


if __name__ == "__main__":
    raise SystemExit(main())
