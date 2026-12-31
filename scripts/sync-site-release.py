#!/usr/bin/env python3
"""Update the Bellbird site after a published release."""

import argparse
import base64
import json
import re
import subprocess

SITE_REPO = "repos/diegopn/bellbird-site"
SITE_CONFIG = SITE_REPO + "/contents/_config.yml"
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


def api(path, method="GET", payload=None):
    command = ["gh", "api", "--method", method, path]
    if payload is not None:
        command.extend(["--input", "-"])
    response = subprocess.run(
        command,
        input=json.dumps(payload) if payload is not None else None,
        text=True,
        stdout=subprocess.PIPE,
        check=True,
    )
    return json.loads(response.stdout)


def config_at(ref):
    file = api(SITE_CONFIG + "?ref=" + ref)
    config = base64.b64decode(file["content"]).decode("utf-8")
    return file, config


def publish_config(tag, config, updated, file):
    if updated == config:
        print("Site already uses this release.")
        return
    branch = "bellbird-release-" + tag
    pulls = api(SITE_REPO + "/pulls?state=open&base=main&head=diegopn:" + branch)
    if pulls:
        pull = api(SITE_REPO + "/pulls/" + str(pulls[0]["number"]))
    else:
        main = api(SITE_REPO + "/git/ref/heads/main")["object"]["sha"]
        api(SITE_REPO + "/git/refs", "POST", {"ref": "refs/heads/" + branch, "sha": main})
        api(
            SITE_CONFIG,
            "PUT",
            {
                "message": f"Update Bellbird downloads to {tag[1:]}",
                "branch": branch,
                "sha": file["sha"],
                "content": base64.b64encode(updated.encode("utf-8")).decode("ascii"),
            },
        )
        pull = api(
            SITE_REPO + "/pulls",
            "POST",
            {
                "title": f"Update Bellbird downloads to {tag[1:]}",
                "head": branch,
                "base": "main",
                "body": f"Update the site links for Bellbird {tag}.",
            },
        )
    if pull["head"]["repo"]["full_name"] != "diegopn/bellbird-site":
        raise ValueError("Unexpected site pull request source")
    number = str(pull["number"])
    files = api(SITE_REPO + "/pulls/" + number + "/files")
    _, proposed = config_at(pull["head"]["sha"])
    if [item["filename"] for item in files] != ["_config.yml"] or proposed != updated:
        raise ValueError("Site pull request contains unexpected changes")
    result = api(
        SITE_REPO + "/pulls/" + number + "/merge",
        "PUT",
        {"merge_method": "merge", "sha": pull["head"]["sha"]},
    )
    if not result.get("merged"):
        raise RuntimeError("Site pull request was not merged")
    print("Site download version updated through a pull request.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("product_id")
    parser.add_argument("--check", action="store_true", help="Validate without updating the site")
    args = parser.parse_args()
    file, config = config_at("main")
    updated = update_config(config, args.tag, args.product_id)
    if args.check:
        print("Site configuration is ready.")
        return
    publish_config(args.tag, config, updated, file)


if __name__ == "__main__":
    main()
