# Store packaging

Bellbird's AppStream file in `data/` is the source for the English description,
translations, screenshot URLs and captions. The desktop entries, Snap metadata,
RPM spec and Debian package use the same summary and description. The icon
comes from `data/icons/hicolor/scalable/apps/`. Run
`python3 scripts/check-store-metadata.py` after editing these files.

The `develop` builds prepare packages and a FlatPark candidate as workflow
artifacts. No store upload or public release runs on an ordinary push.

## Linux updates

Release DEB and RPM packages install the Bellbird repository configuration and
its public signing key. APT and DNF can then discover new versions through the
system update tools. Automatic installation follows the system's update
settings. Older packages need to be replaced once with a release that includes
the repository configuration.

The APT repository targets compatible Debian and Ubuntu systems. The RPM
repository currently targets Fedora 44 on x86_64 and aarch64. Other Fedora
releases need matching builds and repository indexes.

### Initial setup

In the repository settings, set **Pages > Build and deployment > Source** to
**GitHub Actions**. Add an Actions secret named
`LINUX_REPOSITORY_SIGNING_KEY` containing an ASCII-armored OpenPGP private
signing key without a passphrase. Use a dedicated key and keep a secure backup.
Export it directly into the secret without printing it to the terminal.

The release workflow signs the APT indexes, RPM packages and RPM metadata with
that key. It publishes the repositories to
https://diegopn.github.io/bellbird/ after the release is published. Keep the
same key for future releases. Changing it requires a migration for existing
installations. Repository settings and GitHub Pages deployment permissions
must allow the workflow to publish.

A normal development build does not require the secret. A release build
requires it and stops if signing fails. Test the first published release by
installing its DEB or RPM, refreshing the package metadata, and checking that
the Bellbird repository appears in the system package manager.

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
after the checks pass and deploys the signed Linux repositories. A push to `main`
with `[publish-packages]` in the commit message also publishes the matching draft.
Generate the final FlatPark entry from the published
Debian assets. Store submissions and channel releases remain manual.
