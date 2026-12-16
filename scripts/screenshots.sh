#!/usr/bin/env bash
# Capture the README screenshots from the real app, running under a virtual display.
#
#   scripts/screenshots.sh [path/to/wellstub]
#
# Needs Xvfb and ImageMagick (`import`), a Wellstub binary built with its frontend
# embedded (`npm run tauri build`, or `cargo build --features tauri/custom-protocol`)
# and `wellstub-extract` next to it or on PATH. Images go to docs/images/.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="${1:-$ROOT/app/src-tauri/target/debug/wellstub}"
OUT="$ROOT/docs/images"
DATA="$(mktemp -d)"
DISPLAY_NUM="${SCREENSHOT_DISPLAY:-:97}"
WAIT="${SCREENSHOT_WAIT:-9}"

# 2x scale: the 1320x860 window renders at 2640x1720 for sharp images.
Xvfb "$DISPLAY_NUM" -screen 0 2640x1720x24 -nolisten tcp >/dev/null 2>&1 &
XVFB=$!
trap 'kill $XVFB 2>/dev/null || true; rm -rf "$DATA"' EXIT
sleep 2

export DISPLAY="$DISPLAY_NUM" GDK_SCALE=2 WELLSTUB_DATA_DIR="$DATA"
export WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1

shot() { # view name [extra args...]
  local view="$1" name="$2"
  shift 2
  WELLSTUB_START_VIEW="$view" "$BIN" "$@" >/dev/null 2>&1 &
  local pid=$!
  sleep "$WAIT"
  import -window root "$OUT/$name.png"
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  echo "captured $name ($view)"
}

well_id() { # well name
  python3 - "$DATA/wellstub.sqlite3" "$1" <<'PY'
import sqlite3, sys
con = sqlite3.connect(sys.argv[1])
print(con.execute("SELECT id FROM wells WHERE name = ?", (sys.argv[2],)).fetchone()[0])
PY
}

statement_id() { # check number
  python3 - "$DATA/wellstub.sqlite3" "$1" <<'PY'
import sqlite3, sys
con = sqlite3.connect(sys.argv[1])
print(con.execute("SELECT id FROM statements WHERE check_no = ?", (sys.argv[2],)).fetchone()[0])
PY
}

set_theme() {
  python3 - "$DATA/wellstub.sqlite3" "$1" <<'PY'
import json, sqlite3, sys
con = sqlite3.connect(sys.argv[1])
row = con.execute("SELECT value FROM settings WHERE key = 'settings'").fetchone()
s = json.loads(row[0]) if row else {}
s["theme"] = sys.argv[2]
s.setdefault("owner_name", "Nordby Family Minerals")
con.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('settings', ?)", (json.dumps(s),))
con.commit()
PY
}

mkdir -p "$OUT"
WAIT=$((WAIT + 12)) shot overview overview --import "$ROOT/samples"
set_theme light
shot flags flags
shot "wells/$(well_id 'COULEE FEDERAL 7-9H')" well
shot "statements/$(statement_id 88114)" statement
shot taxes taxes
shot import import
set_theme dark
shot overview overview-dark
echo "Screenshots written to $OUT"
