#!/usr/bin/env python3
"""Build the `wellstub-extract` sidecar binary that ships inside the desktop app.

PyInstaller freezes the parser package (and pdfplumber) into one executable,
named the way Tauri expects for `bundle.externalBin`:

    app/src-tauri/binaries/wellstub-extract-<rust target triple>[.exe]

Usage (from the repository root, with parsers installed: pip install ./parsers[sidecar]):

    python scripts/build_sidecar.py                 # host target
    python scripts/build_sidecar.py --target aarch64-apple-darwin
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "app" / "src-tauri" / "binaries"

ENTRY = """\
from wellstub_parsers.cli import main

if __name__ == "__main__":
    raise SystemExit(main())
"""


def host_triple() -> str:
    out = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
    for line in out.splitlines():
        if line.startswith("host:"):
            return line.split(":", 1)[1].strip()
    raise SystemExit("could not read the host target from `rustc -vV`")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--target", help="Rust target triple (default: the host's)")
    args = ap.parse_args()
    triple = args.target or host_triple()
    exe = ".exe" if "windows" in triple else ""

    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        entry = work / "wellstub_extract.py"
        entry.write_text(ENTRY, encoding="utf-8")
        cmd = [
            sys.executable,
            "-m",
            "PyInstaller",
            "--onefile",
            "--noconfirm",
            "--clean",
            "--log-level=WARN",
            "--name",
            "wellstub-extract",
            "--distpath",
            str(work / "dist"),
            "--workpath",
            str(work / "build"),
            "--specpath",
            str(work),
            # Plugins in the user's parsers folder import these at run time.
            "--collect-submodules",
            "wellstub_parsers",
            "--collect-submodules",
            "pdfplumber",
            "--collect-submodules",
            "pdfminer",
            "--collect-data",
            "pdfminer",
            "--hidden-import",
            "openpyxl",
            str(entry),
        ]
        print("+", " ".join(cmd), flush=True)
        subprocess.run(cmd, check=True)
        built = work / "dist" / f"wellstub-extract{exe}"
        OUT_DIR.mkdir(parents=True, exist_ok=True)
        target = OUT_DIR / f"wellstub-extract-{triple}{exe}"
        shutil.copy2(built, target)

    # Smoke test the frozen binary when it can run here.
    if triple == host_triple():
        out = subprocess.run([str(target), "version"], capture_output=True, text=True, check=True)
        print(out.stdout.strip())
    print(f"Built {target.relative_to(ROOT)} ({target.stat().st_size / 1e6:.1f} MB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
