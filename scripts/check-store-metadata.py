#!/usr/bin/env python3
"""Check the package descriptions and screenshot references against AppStream."""

from pathlib import Path
import re
import struct
import sys
import textwrap
import tomllib
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parent.parent
app_id = "io.github.diegopn.Bellbird"
component = ET.parse(root / f"data/{app_id}.metainfo.xml").getroot()
description = component.find("description")
paragraphs = []
for element in description:
    if "{http://www.w3.org/XML/1998/namespace}lang" in element.attrib:
        continue
    if element.tag == "p":
        paragraphs.append(element.text)
    elif element.tag == "ul":
        paragraphs.append("\n".join(
            f"- {item.text}" for item in element
            if "{http://www.w3.org/XML/1998/namespace}lang" not in item.attrib
        ))
expected = "\n\n".join(paragraphs)

if sys.argv[1:] == ["--debian"]:
    print(f"Description: {component.findtext('summary')}")
    for line in expected.splitlines():
        print(f" {line}" if line else " .")
    sys.exit(0)

snap = (root / "snap/snapcraft.yaml").read_text()
snap_summary = re.search(r"^summary: (.+)$", snap, re.M).group(1)
snap_description = re.search(r"^description: \|\n((?:[ \t].*\n|\n)+)", snap, re.M).group(1)
spec = (root / "packaging/rpm/bellbird.spec").read_text()
spec_description = spec.split("%description\n", 1)[1].split("\n%prep", 1)[0].strip()
cargo = tomllib.loads((root / "Cargo.toml").read_text())["package"]
flatpark = (root / "packaging/flatpark/flatpark.yml").read_text()
citation = (root / "CITATION.cff").read_text()
summary = component.findtext("summary")
checks = {
    "Snap summary": snap_summary == summary,
    "Cargo description": cargo["description"] == summary,
    "RPM summary": re.search(r"^Summary:\s*(.+)$", spec, re.M).group(1) == summary,
    "Snap description": textwrap.dedent(snap_description).strip() == expected,
    "RPM description": spec_description == expected,
    "FlatPark summary": re.search(r"^summary: (.+)$", flatpark, re.M).group(1) == summary,
    "AppStream version": component.find("./releases/release").get("version") == cargo["version"],
    "Citation version": f'\nversion: "{cargo["version"]}"\n' in citation,
    "Snap icon": f"icon: data/icons/hicolor/scalable/apps/{app_id}.svg\n" in snap,
}
for path in [root / f"data/{app_id}.desktop", root / "snap/gui/bellbird.desktop"]:
    desktop = path.read_text()
    checks[f"{path.name} comment"] = f"\nComment={summary}\n" in desktop
for image in component.findall("./screenshots/screenshot/image"):
    name = image.text.rsplit("/", 1)[-1]
    data = (root / "data/screenshots" / name).read_bytes()
    width, height = struct.unpack(">II", data[16:24])
    checks[f"{name} dimensions"] = (width, height) == (int(image.get("width")), int(image.get("height")))
banner = (root / "data/store/bellbird-featured-banner.png").read_bytes()
banner_width, banner_height = struct.unpack(">II", banner[16:24])
checks["Snap banner dimensions"] = (
    banner.startswith(b"\x89PNG\r\n\x1a\n")
    and 720 <= banner_width <= 4320
    and 240 <= banner_height <= 1440
    and banner_width == 3 * banner_height
    and len(banner) <= 2 * 1024 * 1024
)
failed = [name for name, valid in checks.items() if not valid]
if failed:
    sys.exit("Metadata mismatch: " + ", ".join(failed))
print("Store metadata and screenshot dimensions match.")
