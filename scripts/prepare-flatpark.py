#!/usr/bin/env python3
"""Prepare a FlatPark registry entry from the two official Debian packages."""

import argparse
import hashlib
import io
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tomllib
from urllib.parse import urlencode
from xml.sax.saxutils import escape

root = Path(__file__).resolve().parent.parent
app_id = "io.github.diegopn.Bellbird"


def flatpark_metainfo():
    source = (root / f"data/{app_id}.metainfo.xml").read_text()
    query = urlencode({"template": "1-bug.yml", "title": f"[Bug] {app_id}: ", "app": app_id})
    url = escape(f"https://github.com/flatpark/flatpark/issues/new?{query}")
    result, count = re.subn(
        r'(<url type="bugtracker">)[^<]+(</url>)',
        lambda match: f"{match[1]}{url}{match[2]}",
        source,
    )
    if count != 1:
        raise ValueError("expected one AppStream bugtracker URL")
    return result


def package_archive(path, members, prefix):
    matches = [member for member in members if member.startswith(prefix)]
    if len(matches) != 1:
        raise ValueError(f"{path}: expected one {prefix} archive")
    data = subprocess.check_output(["ar", "p", str(path), matches[0]])
    if matches[0].endswith(".zst"):
        data = subprocess.check_output(["zstd", "-dc"], input=data)
    return tarfile.open(fileobj=io.BytesIO(data))


def check_package(path, arch, version):
    members = subprocess.check_output(["ar", "t", str(path)], text=True).splitlines()
    with package_archive(path, members, "control.tar") as archive:
        control = next(member for member in archive if member.name.removeprefix("./") == "control")
        fields = archive.extractfile(control).read().decode().splitlines()
    for field, expected in [("Package", "bellbird"), ("Architecture", arch), ("Version", version)]:
        if f"{field}: {expected}" not in fields:
            raise ValueError(f"{path}: expected {field}: {expected}")
    with package_archive(path, members, "data.tar") as archive:
        files = {member.name.removeprefix("./"): member for member in archive}
        for installed, source in (
            (f"usr/share/metainfo/{app_id}.metainfo.xml", root / f"data/{app_id}.metainfo.xml"),
            (f"usr/share/applications/{app_id}.desktop", root / f"data/{app_id}.desktop"),
            (f"usr/share/icons/hicolor/scalable/apps/{app_id}.svg",
             root / f"data/icons/hicolor/scalable/apps/{app_id}.svg"),
        ):
            if installed not in files or archive.extractfile(files[installed]).read() != source.read_bytes():
                raise ValueError(f"{path}: {installed} differs from the project")
        binary = files.get("usr/bin/bellbird")
        if not binary or not binary.mode & 0o111:
            raise ValueError(f"{path}: executable not found")
    data = path.read_bytes()
    return hashlib.sha256(data).hexdigest(), len(data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--amd64", required=True, type=Path)
    parser.add_argument("--arm64", required=True, type=Path)
    parser.add_argument("--output", type=Path, default=root / "target/flatpark/registry" / app_id)
    args = parser.parse_args()
    version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
    pins = {}
    for arch in ("amd64", "arm64"):
        path = getattr(args, arch)
        if path.name != f"Bellbird-{version}-{arch}.deb":
            parser.error(f"expected Bellbird-{version}-{arch}.deb, got {path.name}")
        try:
            digest, size = check_package(path, arch, version)
        except (ValueError, OSError, subprocess.CalledProcessError) as error:
            parser.error(str(error))
        pins[f"{arch.upper()}_SHA256"] = digest
        pins[f"{arch.upper()}_SIZE"] = str(size)
    pins["VERSION"] = version

    source = root / "packaging/flatpark"
    manifest = (source / "manifest.yml.in").read_text()
    for key, value in pins.items():
        manifest = manifest.replace(f"@{key}@", value)
    args.output.mkdir(parents=True, exist_ok=True)
    for name in ("flatpark.yml", "apply_extra.sh", "bellbird-wrapper", "resolve-update.sh"):
        shutil.copy2(source / name, args.output / name)
    for path in (root / f"data/{app_id}.desktop",
                 root / f"data/icons/hicolor/scalable/apps/{app_id}.svg"):
        shutil.copy2(path, args.output / path.name)
    (args.output / f"{app_id}.metainfo.xml").write_text(flatpark_metainfo())
    (args.output / f"{app_id}.yml").write_text(manifest)
    print(f"Prepared {args.output}. Publish only with packages from the matching public release.")


if __name__ == "__main__":
    main()
