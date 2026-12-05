#!/usr/bin/env bash
# Lists the contents of a release archive in the log and fails when an expected file is
# missing. Each expected path is relative to the archive's top folder; a path written as
# `x:<path>` must also be executable (only checked in .tar.gz archives).
#
# Usage: check-archive.sh <archive> <top folder> <expected path>...
set -euo pipefail

archive=$1
top=$2
shift 2

case "$archive" in
  *.zip)
    # 7-Zip prints one "Path = ..." line per entry; Windows separators become slashes.
    listing=$(7z l -ba -slt "$archive" | sed -n 's/^Path = //p' | tr '\\' '/')
    long=$(7z l "$archive")
    ;;
  *.tar.gz)
    listing=$(tar -tzf "$archive" | sed 's:/$::')
    long=$(tar -tvzf "$archive")
    ;;
  *)
    echo "::error::unknown archive type: $archive"
    exit 1
    ;;
esac

echo "--- contents of $(basename "$archive")"
printf '%s\n' "$long"

missing=0
for expected in "$@"; do
  executable=false
  case "$expected" in
    x:*) executable=true; expected=${expected#x:} ;;
  esac
  path="$top/$expected"
  if ! printf '%s\n' "$listing" | grep -qxF -- "$path"; then
    echo "::error::$(basename "$archive") does not contain $path"
    missing=1
    continue
  fi
  if $executable && [[ "$archive" == *.tar.gz ]]; then
    mode=$(tar -tvzf "$archive" "$path" | awk '{print $1}')
    if [[ "$mode" != -rwx* ]]; then
      echo "::error::$path is not executable in $(basename "$archive") ($mode)"
      missing=1
    fi
  fi
done
if [ "$missing" -ne 0 ]; then
  exit 1
fi
echo "all $# expected files are in $(basename "$archive")"
