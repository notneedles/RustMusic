#!/usr/bin/env bash
# Usage: check-shipped-update.sh PLAYER [LINE]
#
# With LINE, the output must also hold that line (for example the AppImage's own line).
#
# Runs a copy of a shipped player with `--update` and RUSTMUSIC_UPDATE_API pointing at a closed
# port on this machine. Published programs never read that variable (only builds with the
# `update-test-hooks` feature do), so the player must ask the real api.github.com over HTTPS:
# it then says that it is up to date or that it installed a new version (status 0), or that
# it could not check (status 2) when the runner's shared address is rate-limited. Status 1,
# or any sign that it tried 127.0.0.1, fails the check. The copy keeps the built program safe
# whatever happens.
set -euo pipefail

player=$1
expected=${2:-}
work=$(mktemp -d)
copy="$work/$(basename "$player")"
cp "$player" "$copy"

set +e
RUSTMUSIC_UPDATE_API=http://127.0.0.1:9 RUST_LOG=info "$copy" --update > "$work/update.log" 2>&1
status=$?
set -e
cat "$work/update.log"
echo "exit status: $status"

if grep -q '127\.0\.0\.1' "$work/update.log"; then
  echo "::error::the shipped player used RUSTMUSIC_UPDATE_API: the test hooks are compiled in"
  exit 1
fi
if [ -n "$expected" ] && ! grep -q -F -- "$expected" "$work/update.log"; then
  echo "::error::the shipped player did not say \"$expected\""
  exit 1
fi
case "$status" in
  0)
    # Up to date, or installed (a dry run of older code really updates its copy).
    if ! grep -q -E 'is up to date|is installed' "$work/update.log"; then
      echo "::error::the shipped player said neither that it is up to date nor that it installed a new version"
      exit 1
    fi
    ;;
  2)
    if ! grep -q 'api\.github\.com' "$work/update.log"; then
      echo "::error::the shipped player could not check, without naming api.github.com"
      exit 1
    fi
    echo "::warning::GitHub could not be asked from this runner (rate limit or network); the shipped player reported it as it should"
    ;;
  *)
    echo "::error::the shipped player's --update ended with status $status"
    exit 1
    ;;
esac
rm -rf "$work"
