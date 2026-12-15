#!/usr/bin/env bash
# Captura la ventana, los ajustes y el widget con datos ficticios (mock.ts).
# Requiere `npm run dev` en marcha y Chrome instalado.
set -euo pipefail
CHROME="${CHROME:-/c/Program Files/Google/Chrome/Application/chrome.exe}"
BASE="http://localhost:1420/scripts/capturas"
OUT="$(cd "$(dirname "$0")/../.." && pwd)/docs/capturas"
mkdir -p "$OUT"
shot() { # nombre url ancho alto
  "$CHROME" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=2 \
    --virtual-time-budget=3000 --window-size="$3,$4" --screenshot="$OUT/$1.png" "$2" >/dev/null 2>&1
  echo "$OUT/$1.png"
}
shot ventana "$BASE/index.html" 320 620
shot ajustes "$BASE/index.html?vista=ajustes" 320 1000
shot widget "$BASE/widget.html?vista=widget" 64 64
