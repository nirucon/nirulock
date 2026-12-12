#!/bin/sh
# src/runes.rs is shared verbatim between NIRULOCK and NIRUSCREENSAVER.
# Compares this repository's copy with the twin's: TWIN=/path/to/twin, or the
# twin checked out next to this repository. Skips (exit 77) without a twin.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
for name in nirulock niruscreensaver; do
  [ "$(basename "$here")" = "$name" ] && continue
  guess="$(dirname "$here")/$name"
  [ -n "${TWIN:-}" ] || { [ -f "$guess/src/runes.rs" ] && TWIN=$guess; } || :
done
if [ -z "${TWIN:-}" ] || [ ! -f "$TWIN/src/runes.rs" ]; then
  echo "SKIP: no twin checkout (set TWIN)"
  exit 77
fi
if cmp -s "$here/src/runes.rs" "$TWIN/src/runes.rs"; then
  echo "PASS: src/runes.rs matches $TWIN"
else
  diff -u "$TWIN/src/runes.rs" "$here/src/runes.rs" || :
  echo "FAIL: src/runes.rs differs from $TWIN/src/runes.rs"
  exit 1
fi
