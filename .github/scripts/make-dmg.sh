#!/usr/bin/env bash
# Builds the macOS release file: a compressed disk image, volume name "RustMusic", holding
# RustMusic.app and a link to /Applications to drag it onto.
#
# Usage: make-dmg.sh <RustMusic.app> <output .dmg>
set -euo pipefail

app=$1
output=$2

content=$(mktemp -d)/RustMusic
mkdir -p "$content"
ditto "$app" "$content/RustMusic.app"
ln -s /Applications "$content/Applications"
rm -f "$output"
hdiutil create -volname RustMusic -srcfolder "$content" -fs HFS+ -format UDZO -ov "$output"
hdiutil imageinfo "$output" | grep -E '^Format:|Compressed' || true
ls -l "$output"
