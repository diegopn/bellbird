#!/usr/bin/env bash
set -euo pipefail

arch=${1:?Usage: package-appimage.sh ARCH VERSION}
version=${2:?Usage: package-appimage.sh ARCH VERSION}
case "$arch" in x86_64|aarch64) ;; *) echo "Unsupported architecture" >&2; exit 1;; esac
test "$(uname -m)" = "$arch"
appdir="$PWD/AppDir"
tools_dir="$RUNNER_TEMP/appimage-tools"
mkdir -p "$tools_dir" "$appdir"
bash scripts/install-linux.sh "$appdir" "$PWD/target/package-locale"

# GTK loads image modules at runtime, so include them in dependency collection.
triplet="$(gcc -print-multiarch)"
module_dir="/usr/lib/$triplet/gdk-pixbuf-2.0/2.10.0/loaders"
mkdir -p "$appdir/usr/lib/gdk-pixbuf-2.0/2.10.0"
cp -a "$module_dir" "$appdir/usr/lib/gdk-pixbuf-2.0/2.10.0/"
cp -a /usr/share/icons/Adwaita "$appdir/usr/share/icons/"
if test -d /usr/share/glib-2.0/schemas; then
  mkdir -p "$appdir/usr/share/glib-2.0"
  cp -a /usr/share/glib-2.0/schemas "$appdir/usr/share/glib-2.0/"
fi
"$(find "/usr/lib/$triplet/gdk-pixbuf-2.0" -name gdk-pixbuf-query-loaders -type f -print -quit)" "$appdir"/usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/*.so |
  sed "s|$appdir|@APPDIR@|g" > "$appdir/usr/lib/gdk-pixbuf-2.0/loaders.cache.in"

curl -fL --retry 3 -o "$tools_dir/linuxdeploy" \
  "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-$arch.AppImage"
curl -fL --retry 3 -o "$tools_dir/appimagetool" \
  "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$arch.AppImage"
chmod +x "$tools_dir/linuxdeploy" "$tools_dir/appimagetool"
export APPIMAGE_EXTRACT_AND_RUN=1
libraries=()
for module in "$appdir"/usr/lib/gdk-pixbuf-2.0/2.10.0/loaders/*.so; do
  libraries+=(--library "$module")
done
"$tools_dir/linuxdeploy" --appdir "$appdir" --executable "$appdir/usr/bin/bellbird" \
  --desktop-file "$appdir/usr/share/applications/io.github.diegopn.Bellbird.desktop" \
  --icon-file "$appdir/usr/share/icons/hicolor/256x256/apps/io.github.diegopn.Bellbird.png" "${libraries[@]}"

rm -f "$appdir/AppRun"
cat > "$appdir/AppRun" <<'RUN'
#!/usr/bin/env bash
set -euo pipefail
export APPDIR="$(dirname "$(readlink -f "$0")")"
export LD_LIBRARY_PATH="$APPDIR/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export XDG_DATA_DIRS="$APPDIR/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
export GSETTINGS_SCHEMA_DIR="$APPDIR/usr/share/glib-2.0/schemas"
cache="$(mktemp)"
trap 'rm -f "$cache"' EXIT
sed "s|@APPDIR@|$APPDIR|g" "$APPDIR/usr/lib/gdk-pixbuf-2.0/loaders.cache.in" > "$cache"
export GDK_PIXBUF_MODULE_FILE="$cache"
"$APPDIR/usr/bin/bellbird" "$@"
RUN
chmod +x "$appdir/AppRun"
export ARCH="$arch"
"$tools_dir/appimagetool" "$appdir" "Bellbird-$version-$arch.AppImage"
