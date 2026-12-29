#!/usr/bin/env bash
set -euo pipefail

root=${1:?Usage: install-linux.sh ROOT LOCALE_DIR}
locales=${2:?Usage: install-linux.sh ROOT LOCALE_DIR}
app_id=io.github.diegopn.Bellbird

install -Dm755 target/release/bellbird "$root/usr/bin/bellbird"
install -Dm644 "data/$app_id.desktop" "$root/usr/share/applications/$app_id.desktop"
install -Dm644 "data/$app_id.metainfo.xml" "$root/usr/share/metainfo/$app_id.metainfo.xml"
install -Dm644 "data/icons/hicolor/scalable/apps/$app_id.svg" \
  "$root/usr/share/icons/hicolor/scalable/apps/$app_id.svg"
for size in 16 24 32 48 64 128 256 512; do
  install -Dm644 "data/icons/hicolor/${size}x${size}/apps/$app_id.png" \
    "$root/usr/share/icons/hicolor/${size}x${size}/apps/$app_id.png"
done
for icon in data/icons/hicolor/scalable/actions/*.svg; do
  install -Dm644 "$icon" "$root/usr/share/icons/hicolor/scalable/actions/${icon##*/}"
done
test -d "$locales"
mkdir -p "$root/usr/share/locale"
cp -a "$locales/." "$root/usr/share/locale/"
install -Dm644 LICENSE "$root/usr/share/licenses/bellbird/LICENSE"
