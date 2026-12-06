#!/usr/bin/env bash
# Builds the Linux release file, an AppImage, around a built `rustmusic`.
#
# The AppDir is assembled by hand: the program, AppRun (a link to it), a .desktop file, the
# icon in the usual sizes and the two licences. No library is bundled: the AppImage needs what
# the program needs (glibc 2.35, ALSA, a Vulkan or OpenGL driver, X11 or Wayland). It is
# built by appimagetool with the type-2 runtime given as a file, both downloaded beforehand by
# fetch-appimage-tools.sh (pinned and checked), so nothing is fetched here. No update
# information is embedded (RustMusic updates itself).
#
# Usage: make-appimage.sh <program> <tools folder> <output .AppImage>
# Run from the repository's top folder.
set -euo pipefail

program=$1
tools=$2
output=$3

work=$(mktemp -d)
appdir="$work/RustMusic.AppDir"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" "$appdir/usr/share/licenses/rustmusic"
install -m 755 "$program" "$appdir/usr/bin/rustmusic"
ln -s usr/bin/rustmusic "$appdir/AppRun"
install -m 644 LICENSE "$appdir/usr/share/licenses/rustmusic/LICENSE"
install -m 644 assets/fonts/Inter-LICENSE.txt "$appdir/usr/share/licenses/rustmusic/Inter-LICENSE.txt"

cat > "$appdir/rustmusic.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=RustMusic
GenericName=Music Player
Comment=Play the music files on this computer
Exec=rustmusic
Icon=rustmusic
Terminal=false
Categories=AudioVideo;Audio;Player;
Keywords=music;player;audio;album;
StartupWMClass=rustmusic
DESKTOP
cp "$appdir/rustmusic.desktop" "$appdir/usr/share/applications/rustmusic.desktop"
if command -v desktop-file-validate > /dev/null; then
  desktop-file-validate "$appdir/rustmusic.desktop"
fi

for size in 16 32 48 64 128 256 512; do
  folder="$appdir/usr/share/icons/hicolor/${size}x${size}/apps"
  mkdir -p "$folder"
  convert assets/icon-1024.png -resize "${size}x${size}" "$folder/rustmusic.png"
done
cp "$appdir/usr/share/icons/hicolor/256x256/apps/rustmusic.png" "$appdir/rustmusic.png"
ln -s rustmusic.png "$appdir/.DirIcon"

echo "--- the AppDir"
(cd "$appdir" && find . | sort)

# appimagetool is itself an AppImage: it is unpacked and run, so it needs no FUSE. It runs
# with a clean environment, so nothing of the CI's (such as the repository's name) can lead
# it to embed update information.
rm -f "$output"
env -i PATH="$PATH" HOME="$HOME" ARCH="$(uname -m)" APPIMAGE_EXTRACT_AND_RUN=1 \
  "$tools/appimagetool" --no-appstream --runtime-file "$tools/runtime" "$appdir" "$output"
chmod 755 "$output"
ls -l "$output"
rm -rf "$work"
