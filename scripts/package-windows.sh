#!/usr/bin/env bash
set -euo pipefail

root=${1:?Usage: package-windows.sh OUTPUT_DIR}
mkdir -p "$root/bin" "$root/share" "$root/lib"
cp target/release/bellbird.exe "$root/bin/"
cp "$MINGW_PREFIX"/bin/*.dll "$root/bin/"
cp "$MINGW_PREFIX/bin/gdk-pixbuf-query-loaders.exe" "$root/bin/"
cp -a "$MINGW_PREFIX/lib/gdk-pixbuf-2.0" "$root/lib/"
for directory in icons glib-2.0; do
  if test -d "$MINGW_PREFIX/share/$directory"; then
    cp -a "$MINGW_PREFIX/share/$directory" "$root/share/"
  fi
done
cp -a target/package-locale "$root/share/locale"
cp -a "$MINGW_PREFIX/share/licenses" "$root/share/licenses"
cp LICENSE "$root/share/licenses/Bellbird"
