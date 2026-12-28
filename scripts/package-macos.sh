#!/usr/bin/env bash
set -euo pipefail

app=${1:?Usage: package-macos.sh APP_PATH}
prefix="$(brew --prefix)"
resources="$app/Contents/Resources"
macos="$app/Contents/MacOS"
frameworks="$app/Contents/Frameworks"
mkdir -p "$resources/share" "$macos" "$frameworks"
cp target/release/bellbird "$macos/bellbird-bin"
cp "$prefix/bin/gdk-pixbuf-query-loaders" "$macos/"
cp -a target/package-locale "$resources/share/locale"
mkdir -p "$resources/share/icons"
cp -a "$(brew --prefix adwaita-icon-theme)/share/icons/Adwaita" "$resources/share/icons/"
mkdir -p "$resources/share/icons/hicolor/256x256/apps"
cp data/icons/hicolor/256x256/apps/io.github.diegopn.Bellbird.png "$resources/share/icons/hicolor/256x256/apps/"
if test -d "$prefix/share/glib-2.0/schemas"; then
  cp -a "$prefix/share/glib-2.0" "$resources/share/"
fi
mkdir -p "$resources/lib/gdk-pixbuf-2.0/2.10.0"
cp -RL "$prefix/lib/gdk-pixbuf-2.0/2.10.0/loaders" "$resources/lib/gdk-pixbuf-2.0/2.10.0/"
loaders=()
for loader in "$resources"/lib/gdk-pixbuf-2.0/2.10.0/loaders/*.so; do
  loaders+=(-x "$loader")
done
dylibbundler -of -b -od -d "$frameworks" -p @executable_path/../Frameworks/ \
  -x "$macos/bellbird-bin" -x "$macos/gdk-pixbuf-query-loaders" "${loaders[@]}"
cat > "$macos/Bellbird" <<'LAUNCH'
#!/bin/bash
set -euo pipefail
contents="$(cd "$(dirname "$0")/.." && pwd)"
export XDG_DATA_DIRS="$contents/Resources/share"
export GSETTINGS_SCHEMA_DIR="$contents/Resources/share/glib-2.0/schemas"
export GDK_PIXBUF_MODULEDIR="$contents/Resources/lib/gdk-pixbuf-2.0/2.10.0/loaders"
cache="$(mktemp)"
trap 'rm -f "$cache"' EXIT
"$contents/MacOS/gdk-pixbuf-query-loaders" > "$cache"
export GDK_PIXBUF_MODULE_FILE="$cache"
"$contents/MacOS/bellbird-bin" "$@"
LAUNCH
chmod +x "$macos/Bellbird"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Bellbird</string>
<key>CFBundleIdentifier</key><string>io.github.diegopn.Bellbird</string>
<key>CFBundleExecutable</key><string>Bellbird</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${BELLBIRD_VERSION:?}</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
cp LICENSE "$resources/LICENSE"
codesign --force --deep --sign - "$app"
