#!/usr/bin/env python3
"""Prepare a Windows Store package from the desktop staging directory."""
import argparse
import re
import shutil
import tomllib
from pathlib import Path
from xml.sax.saxutils import escape

ROOT = Path(__file__).resolve().parents[1]


def manifest(identity, publisher, display, version, arch):
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9.-]{1,48}[A-Za-z0-9]", identity):
        raise ValueError("Invalid Store package identity")
    if not publisher.strip() or not display.strip() or arch not in ("x64", "arm64"):
        raise ValueError("Publisher, display name and supported architecture are required")
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("Expected a three-part version")
    major, minor, patch = map(int, version.split("."))
    if major >= 65535 or minor > 65535 or patch > 65535:
        raise ValueError("Version exceeds MSIX limits")
    def attr(value):
        return escape(value, {'"': "&quot;"})
    return f'''<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
 xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
 xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
 IgnorableNamespaces="uap rescap">
  <Identity Name="{attr(identity)}" Publisher="{attr(publisher)}" Version="{major + 1}.{minor}.{patch}.0" ProcessorArchitecture="{arch}" />
  <Properties>
    <DisplayName>Bellbird</DisplayName>
    <PublisherDisplayName>{escape(display)}</PublisherDisplayName>
    <Logo>Assets\\StoreLogo.png</Logo>
  </Properties>
  <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" /></Dependencies>
  <Resources><Resource Language="en-us" /><Resource Language="pt-br" /><Resource Language="es-es" /><Resource Language="fr-fr" /><Resource Language="it-it" /></Resources>
  <Applications>
    <Application Id="Bellbird" Executable="bin\\bellbird.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="Bellbird" Description="Document to LaTeX converter for GNOME" BackgroundColor="#ffffff"
       Square150x150Logo="Assets\\Square150x150Logo.png" Square44x44Logo="Assets\\Square44x44Logo.png" />
    </Application>
  </Applications>
  <Capabilities><rescap:Capability Name="runFullTrust" /></Capabilities>
</Package>
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "stage"):
        parser.add_argument("--" + name, required=True, type=Path)
    for name in ("identity", "publisher", "display", "arch"):
        parser.add_argument("--" + name, required=True)
    args = parser.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    xml = manifest(args.identity, args.publisher, args.display, version, args.arch)
    if not (args.source / "bin/bellbird.exe").is_file():
        raise ValueError("Bellbird executable missing from stage")
    shutil.copytree(args.source, args.stage)
    shutil.copytree(ROOT / "packaging/msix/assets", args.stage / "Assets")
    (args.stage / "AppxManifest.xml").write_text(xml, encoding="utf-8")


if __name__ == "__main__":
    main()
