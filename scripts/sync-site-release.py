#!/usr/bin/env python3
"""Update the Bellbird site after a published release."""

import argparse
import base64
import json
import re
import subprocess

SITE_CONFIG = "repos/diegopn/bellbird-site/contents/_config.yml"
RELEASE_URL = "https://github.com/diegopn/bellbird/releases/tag/v"
VERSION = r"[0-9]+\.[0-9]+\.[0-9]+"


def update_config(config, tag, product_id):
    if not re.fullmatch("v" + VERSION, tag):
        raise ValueError("Expected a version tag such as v0.6.1")
    if not re.fullmatch(r"[A-Z0-9]{12}", product_id):
        raise ValueError("Expected a 12-character Microsoft Store ID")
    section = re.search(r"(?ms)^application:[ \t]*\n(.*?)(?=^\S|\Z)", config)
    if not section:
        raise ValueError("Missing application section")
    body = section.group(1)
    version = re.search(rf'(?m)^  version: "({VERSION})"[ \t]*$', body)
    url = re.search(r'(?m)^  download_url: "([^"]+)"[ \t]*$', body)
    store = re.search(r'(?m)^  microsoft: "(https://apps\.microsoft\.com/[^"]+)"[ \t]*$', body)
    if not version or not url or not store:
        raise ValueError("Missing application version or download links")
    current = version.group(1)
    if url.group(1) != RELEASE_URL + current:
        raise ValueError("Site version and download URL disagree")
    target = tag[1:]
    if tuple(map(int, target.split("."))) < tuple(map(int, current.split("."))):
        raise ValueError("Refusing to downgrade the site")
    body = body[:version.start(1)] + target + body[version.end(1):]
    body = body.replace(RELEASE_URL + current, RELEASE_URL + target, 1)
    body = body.replace(store.group(1), "https://apps.microsoft.com/store/detail/" + product_id, 1)
    return config[:section.start(1)] + body + config[section.end(1):]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("product_id")
    parser.add_argument("--check", action="store_true", help="Validate without updating the site")
    args = parser.parse_args()
    response = subprocess.check_output(
        ["gh", "api", SITE_CONFIG + "?ref=main"], text=True
    )
    file = json.loads(response)
    config = base64.b64decode(file["content"]).decode("utf-8")
    updated = update_config(config, args.tag, args.product_id)
    if args.check:
        print("Site configuration is ready.")
        return
    if updated == config:
        print("Site already uses this release.")
        return
    payload = {
        "message": f"Update Bellbird downloads to {args.tag[1:]}",
        "branch": "main",
        "sha": file["sha"],
        "content": base64.b64encode(updated.encode("utf-8")).decode("ascii"),
    }
    subprocess.run(
        ["gh", "api", "--method", "PUT", SITE_CONFIG, "--input", "-"],
        input=json.dumps(payload),
        text=True,
        stdout=subprocess.DEVNULL,
        check=True,
    )
    print("Site download version updated.")


if __name__ == "__main__":
    main()
