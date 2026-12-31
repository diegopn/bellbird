#!/usr/bin/env bash
set -euo pipefail

assets=$(realpath "${1:?Package directory required}")
site=$(realpath "${2:?Site directory required}")
key=$(gpg --batch --with-colons --list-secret-keys | awk -F: '$1 == "fpr" {print $10; exit}')
test -n "$key"
mkdir -p "$site/apt/pool/main/b/bellbird"
gpg --batch --armor --export "$key" > "$site/bellbird-signing-key.asc"

shopt -s nullglob
rpms=("$assets"/*.rpm)
debs=("$assets"/*.deb)
test "${#rpms[@]}" -eq 4
test "${#debs[@]}" -eq 2
rpmdb=$(mktemp -d)
trap 'rm -rf "$rpmdb"' EXIT
rpm --dbpath "$rpmdb" --initdb
rpm --dbpath "$rpmdb" --import "$site/bellbird-signing-key.asc"
for package in "${rpms[@]}"; do
  rpmsign --define "_gpg_name $key" --define "__gpg /usr/bin/gpg" --addsign "$package"
  rpm --dbpath "$rpmdb" --checksig "$package" | grep -E 'signatures OK'
done
for package in "${debs[@]}"; do
  name=$(dpkg-deb -f "$package" Package)
  version=$(dpkg-deb -f "$package" Version)
  arch=$(dpkg-deb -f "$package" Architecture)
  test "$name" = bellbird
  [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
  [[ "$arch" = amd64 || "$arch" = arm64 ]]
  destination="$site/apt/pool/main/b/bellbird/${name}_${version}_${arch}.deb"
  test ! -e "$destination"
  cp "$package" "$destination"
done
cd "$site/apt"
for arch in amd64 arm64; do
  directory="dists/stable/main/binary-$arch"
  mkdir -p "$directory"
  dpkg-scanpackages --arch "$arch" pool /dev/null > "$directory/Packages"
  test -s "$directory/Packages"
  gzip -n -c "$directory/Packages" > "$directory/Packages.gz"
done
cd dists/stable
apt-ftparchive -o APT::FTPArchive::Release::Origin=Bellbird \
  -o APT::FTPArchive::Release::Label=Bellbird \
  -o APT::FTPArchive::Release::Suite=stable \
  -o APT::FTPArchive::Release::Codename=stable \
  -o APT::FTPArchive::Release::Architectures="amd64 arm64" \
  -o APT::FTPArchive::Release::Components=main release . > Release
gpg --batch --yes --local-user "$key" --clearsign --output InRelease Release
gpg --batch --yes --local-user "$key" --armor --detach-sign --output Release.gpg Release
gpg --batch --verify InRelease
gpg --batch --verify Release.gpg Release

for fedora in 44 45; do
  for arch in x86_64 aarch64; do
    directory="$site/rpm/fedora/$fedora/$arch"
    mkdir -p "$directory"
    packages=("$assets"/bellbird-*".fc$fedora.$arch.rpm")
    test "${#packages[@]}" -eq 1
    test "$(rpm -qp --queryformat '%{NAME} %{RELEASE} %{ARCH}' "${packages[0]}")" = "bellbird 1.fc$fedora $arch"
    cp "${packages[0]}" "$directory/"
    createrepo_c "$directory"
    gpg --batch --yes --local-user "$key" --armor --detach-sign \
      --output "$directory/repodata/repomd.xml.asc" "$directory/repodata/repomd.xml"
    gpg --batch --verify "$directory/repodata/repomd.xml.asc" "$directory/repodata/repomd.xml"
  done
done
printf 'Bellbird package repositories\n' > "$site/index.html"
