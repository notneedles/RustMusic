#!/usr/bin/env bash
# The update from start to end with the real release file of this run: a copy of a package
# built with the test hooks, told that it is 0.0.1, updates itself through a fake GitHub
# (fake-github.py) to this run's release file. Afterwards the copy must be byte for byte the
# release file (on macOS: the installed bundle must equal the one in the disk image) and
# answer the new version.
#
# Usage: update-to-package.sh <package with the test hooks> <release file> <version>
#   Windows: the program; Linux: an AppImage; macOS: RustMusic.app.
# On Linux, APPIMAGE_EXTRACT_AND_RUN=1 in the environment runs the AppImages without FUSE.
set -euo pipefail

hooks=$1
release=$2
version=$3
work=$(mktemp -d)
python=python3
if [ "${RUNNER_OS:-}" = "Windows" ]; then python=python; fi

case "${RUNNER_OS:-}" in
  Windows)
    installed="$work/RustMusic.exe"
    cp "$hooks" "$installed"
    program="$installed"
    ;;
  macOS)
    installed="$work/RustMusic.app"
    ditto "$hooks" "$installed"
    program="$installed/Contents/MacOS/rustmusic"
    ;;
  *)
    installed="$work/RustMusic.AppImage"
    cp "$hooks" "$installed"
    chmod 755 "$installed"
    program="$installed"
    ;;
esac
echo "before: $("$program" --version | tr -d '\r') (built with the test hooks)"

"$python" .github/scripts/fake-github.py "$work/port" "$version" "$release" 2> "$work/github.log" &
github=$!
trap 'kill "$github" 2>/dev/null || true; echo "--- fake GitHub"; cat "$work/github.log"' EXIT
# Python can take a while to start on a slow runner: wait up to 90 seconds for the port.
for _ in $(seq 1 450); do
  [ -s "$work/port" ] && break
  if ! kill -0 "$github" 2>/dev/null; then
    echo "::error::the fake GitHub stopped before it was ready (its log follows)"
    exit 1
  fi
  sleep 0.2
done
if [ ! -s "$work/port" ]; then
  echo "::error::the fake GitHub did not say its port within 90 seconds (its log follows)"
  exit 1
fi
port=$(cat "$work/port")

set +e
RUSTMUSIC_UPDATE_API="http://127.0.0.1:$port" RUSTMUSIC_UPDATE_PRETEND_VERSION=0.0.1 \
  RUST_LOG=info "$program" --update > "$work/update.log" 2>&1
status=$?
set -e
cat "$work/update.log"
echo "exit status: $status"
if [ "$status" -ne 0 ] || ! grep -q "$version is installed" "$work/update.log"; then
  echo "::error::the copy did not install $version"
  exit 1
fi

case "${RUNNER_OS:-}" in
  macOS)
    mount=$(mktemp -d)/mount
    mkdir "$mount"
    hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$mount" "$release" > /dev/null
    set +e
    diff -r "$mount/RustMusic.app" "$installed"
    same=$?
    set -e
    hdiutil detach "$mount" > /dev/null || hdiutil detach -force "$mount" > /dev/null
    if [ "$same" -ne 0 ]; then
      echo "::error::the installed bundle differs from the one in the disk image"
      exit 1
    fi
    codesign --verify --deep --strict --verbose=2 "$installed"
    echo "the installed bundle equals RustMusic.app in $(basename "$release")"
    ;;
  *)
    if ! cmp "$installed" "$release"; then
      echo "::error::the installed file differs from $(basename "$release")"
      exit 1
    fi
    echo "the installed file is byte for byte $(basename "$release")"
    ;;
esac
answer=$("$program" --version | tr -d '\r')
echo "after: $answer"
if [ "$answer" != "rustmusic $version" ]; then
  echo "::error::the updated copy answers \"$answer\" instead of \"rustmusic $version\""
  exit 1
fi
ls -la "$work"
