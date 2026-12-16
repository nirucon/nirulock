#!/bin/sh
# src/runes.rs and src/afkclock.rs are shared verbatim between NIRULOCK and
# NIRUSCREENSAVER. Compares this repository's copies with the twin's:
# TWIN=/path/to/twin, or the twin checked out next to this repository.
# Skips (exit 77) without a twin.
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
status=0
for file in src/runes.rs src/afkclock.rs; do
  if [ ! -f "$TWIN/$file" ]; then
    echo "FAIL: $TWIN/$file is missing"
    status=1
  elif cmp -s "$here/$file" "$TWIN/$file"; then
    echo "PASS: $file matches $TWIN"
  else
    diff -u "$TWIN/$file" "$here/$file" || :
    echo "FAIL: $file differs from $TWIN/$file"
    status=1
  fi
done
exit $status
