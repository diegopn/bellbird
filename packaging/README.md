# Store packaging

Bellbird's AppStream file in `data/` is the source for the English description,
translations, screenshot URLs and captions. The desktop entries, Snap metadata,
RPM spec and Debian package use the same summary and description. The icon
comes from `data/icons/hicolor/scalable/apps/`. Run
`python3 scripts/check-store-metadata.py` after editing these files.

The `develop` builds prepare packages and a FlatPark candidate as workflow
artifacts. No store upload or public release runs on an ordinary push.

## FlatPark

The files in `packaging/flatpark/` describe a package that downloads the official
Debian release for each architecture. The generated entry copies the project's
desktop file, AppStream metadata and icon. Screenshots remain linked to the
same upstream images. FlatPark requires its own prefilled issue form in the
AppStream bugtracker field. The package uses the GNOME runtime and opens files
through the desktop portal.

After publishing the matching GitHub release, download its two Debian assets
and prepare the entry from those exact files.

```sh
gh release download v0.6.0 -R diegopn/bellbird --pattern 'Bellbird-0.6.0-*.deb' --dir /tmp/bellbird-debs
python3 scripts/prepare-flatpark.py \
  --amd64 /tmp/bellbird-debs/Bellbird-0.6.0-amd64.deb \
  --arm64 /tmp/bellbird-debs/Bellbird-0.6.0-arm64.deb
```

The script requires Python 3.11 or newer, `ar` and, for zstd-compressed packages,
`zstd`. It checks the package name, version, architecture and embedded desktop
metadata, then records each package's size and SHA-256. The default output is
`target/flatpark/registry/io.github.diegopn.Bellbird/`. CI candidates use build
artifacts for testing. Regenerate from the final release assets before submitting
because their hashes can differ.

Before opening a FlatPark pull request, build and install the candidate using
[the FlatPark testing instructions](https://flatpark.org/docs/packagers/submitting/).
Check the file chooser, conversion, template selection and export in the
sandbox. Follow FlatPark's current requirements for developer approval and
review. Submission and approval are separate from preparing the files.

## Snap Store

The Snap build uses `snap/snapcraft.yaml` and the same project icon. Build with
`snapcraft` on each target architecture or use the matching CI artifacts.
Store publication requires an authorized Snap Store account and an available
snap name.

When ready, register the name if needed, upload the matching builds and release
them to the intended channel. For example, after authenticating:

```sh
snapcraft register bellbird
snapcraft upload Bellbird-0.6.0-amd64.snap --release=stable
snapcraft upload Bellbird-0.6.0-arm64.snap --release=stable
```

Review the Store listing in the publisher dashboard. Use `snapcraft
upload-metadata` with the matching snap if the summary, description or icon
needs updating. Upload the five files from `data/screenshots/` in filename order
in the dashboard and select the Productivity category. The Snap Store manages
screenshots separately from the project manifest. The featured banner is
`data/store/bellbird-featured-banner.png` and is uploaded in the same dashboard.

## Release checklist

Create a draft release with the matching Cargo version and run Desktop packages
with the release tag and publishing enabled. The workflow attaches RPM, DEB,
Snap and Windows installers for both architectures, then publishes the draft
after the checks pass. Generate the final FlatPark entry from the published
Debian assets. Store submissions and channel releases remain manual.
