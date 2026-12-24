#!/bin/sh
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
HTML="$ROOT/docs/dashboard/index.html"
JS="$ROOT/docs/dashboard/dashboard.js"

node --check "$JS"

grep -Fq "connect-src 'none'" "$HTML"
grep -Fq "script-src 'self'" "$HTML"
grep -Fq 'textContent' "$JS"

if grep -En 'fetch[[:space:]]*\(|XMLHttpRequest|WebSocket|serviceWorker|localStorage|sessionStorage|indexedDB|document\.cookie|innerHTML|outerHTML|document\.write|eval[[:space:]]*\(' "$JS"; then
  echo "dashboard static check: forbidden network, storage, or HTML execution API found" >&2
  exit 1
fi

if grep -En '<(script|link)[^>]+(src|href)="https?://' "$HTML"; then
  echo "dashboard static check: remote script or stylesheet found" >&2
  exit 1
fi

echo "dashboard static check: passed"
