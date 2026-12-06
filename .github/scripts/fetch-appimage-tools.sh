#!/usr/bin/env bash
# Downloads appimagetool and the type-2 AppImage runtime for this machine's architecture,
# each from a named release, and checks them against the SHA-256 sums written here before
# anything uses them.
#
# Usage: fetch-appimage-tools.sh <tools folder>
set -euo pipefail

tools=$1
appimagetool_release=1.9.1
runtime_release=20251108
case "$(uname -m)" in
  x86_64)
    appimagetool_sum=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    runtime_sum=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
    ;;
  aarch64)
    appimagetool_sum=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
    runtime_sum=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
    ;;
  *)
    echo "::error::no AppImage tools for $(uname -m)"
    exit 1
    ;;
esac
arch=$(uname -m)
mkdir -p "$tools"
curl -fsSL --retry 3 -o "$tools/appimagetool" \
  "https://github.com/AppImage/appimagetool/releases/download/$appimagetool_release/appimagetool-$arch.AppImage"
curl -fsSL --retry 3 -o "$tools/runtime" \
  "https://github.com/AppImage/type2-runtime/releases/download/$runtime_release/runtime-$arch"
echo "$appimagetool_sum  $tools/appimagetool" | sha256sum --check --strict
echo "$runtime_sum  $tools/runtime" | sha256sum --check --strict
chmod 755 "$tools/appimagetool"
echo "appimagetool $appimagetool_release and runtime $runtime_release for $arch, checked"
