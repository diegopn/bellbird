#!/usr/bin/env bash
set -euo pipefail

directory=${1:?Package directory required}
version=${2:?Version required}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]

metadata=$(mktemp)
trap 'rm -f "$metadata"' EXIT
shopt -s nullglob
files=("$directory"/*)
test "${#files[@]}" -eq 10

for arch in amd64 arm64; do
  deb="$directory/Bellbird-$version-$arch.deb"
  snap="$directory/Bellbird-$version-$arch.snap"
  test -s "$deb" && test -s "$snap"
  test "$(dpkg-deb -f "$deb" Package)" = bellbird
  test "$(dpkg-deb -f "$deb" Version)" = "$version"
  test "$(dpkg-deb -f "$deb" Architecture)" = "$arch"
  unsquashfs -cat "$snap" meta/snap.yaml > "$metadata"
  grep -Fx 'name: bellbird' "$metadata" > /dev/null
  grep -Fx "version: $version" "$metadata" > /dev/null
  grep -Eq "^[[:space:]]*-[[:space:]]+$arch$" "$metadata"
done

for fedora in 44 45; do
  for arch in x86_64 aarch64; do
    rpm="$directory/bellbird-$version-1.fc$fedora.$arch.rpm"
    test -s "$rpm"
    test "$(rpm -qp --queryformat '%{NAME} %{VERSION} %{RELEASE} %{ARCH}' "$rpm")" = \
      "bellbird $version 1.fc$fedora $arch"
  done
done

for arch in x64 arm64; do
  installer="$directory/Bellbird-$version-windows-$arch-setup.exe"
  test -s "$installer"
  test "$(od -An -tx1 -N2 "$installer" | tr -d ' \n')" = 4d5a
done
