#!/bin/bash

set -euo pipefail

TODO_BIN="${TDO_BIN:-tdo}"

raw="$("$TODO_BIN" --today 2>/dev/null || echo '[]')"

if [[ -z "$raw" || "$raw" == "null" ]]; then
  printf '[]\n'
  exit 0
fi

printf '%s\n' "$raw"
