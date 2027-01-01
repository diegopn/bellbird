#!/usr/bin/env bash
set -euo pipefail

tag=${1:?Release tag required}
arch=${2:?Architecture required}
[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ && "$arch" =~ ^(amd64|arm64)$ ]]
test "$(gh api "repos/$GITHUB_REPOSITORY/releases/latest" --jq .tag_name)" = "$tag"
file="Bellbird-${tag#v}-$arch.snap"
mkdir dist
gh release download "$tag" --repo "$GITHUB_REPOSITORY" --pattern "$file" --pattern SHA256SUMS.txt --dir dist
(
  cd dist
  awk -v file="$file" '$2 == file {print; count++} END {if (count != 1) exit 1}' SHA256SUMS.txt | sha256sum --check --strict -
)

sudo apt-get update
sudo apt-get install -y xvfb xauth xdotool dbus-user-session
for dependency in core24 gnome-46-2404 gtk-common-themes mesa-2404; do
  snap list "$dependency" > /dev/null 2>&1 || sudo snap install "$dependency"
done
sudo snap install --dangerous "dist/$file"
bash scripts/check-snap-startup.sh
sudo snap remove bellbird

mkdir "$RUNNER_TEMP/stable-snap"
if snap download bellbird --channel=stable --target-directory="$RUNNER_TEMP/stable-snap" && \
   cmp -s "dist/$file" "$RUNNER_TEMP"/stable-snap/*.snap; then
  echo "The reviewed Snap is already in stable."
else
  sudo snap install snapcraft --classic
  snapcraft upload "dist/$file" --release=stable 2>&1 | tee "$RUNNER_TEMP/upload.log"
  revision=$(sed -nE "s/.*Revision '?([0-9]+)'? created for 'bellbird'.*/\1/p" "$RUNNER_TEMP/upload.log" | sort -u)
  [[ "$revision" =~ ^[0-9]+$ ]] || { echo "::error::Cannot identify uploaded revision"; exit 1; }
  rm -f "$RUNNER_TEMP"/stable-snap/*.snap "$RUNNER_TEMP"/stable-snap/*.assert
  snap download bellbird --revision="$revision" --target-directory="$RUNNER_TEMP/stable-snap"
  cmp "dist/$file" "$RUNNER_TEMP/stable-snap/bellbird_$revision.snap"
fi
sudo snap install bellbird --channel=stable
revision=$(snap list bellbird | awk 'NR == 2 {print $3}')
[[ "$revision" =~ ^[0-9]+$ ]]
sudo cmp "dist/$file" "/var/lib/snapd/snaps/bellbird_$revision.snap"
bash scripts/check-snap-startup.sh
