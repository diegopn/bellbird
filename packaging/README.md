# Store packaging

Bellbird's AppStream file in `data/` is the source for the English description,
translations, screenshot URLs and captions. The desktop entries, Snap metadata,
RPM spec and Debian package use the same summary and description. The icon
comes from `data/icons/hicolor/scalable/apps/`. Run
`python3 scripts/check-store-metadata.py` after editing these files.

Pushes to `develop` and `main` build packages and a FlatPark candidate as
workflow artifacts. Publication requires a manual Desktop packages run from
`main` with the matching release tag and `publish_release` enabled.

## Linux updates

Release DEB and RPM packages install the Bellbird repository configuration and
its public signing key. APT and DNF can then discover new versions through the
system update tools. Automatic installation follows the system's update
settings. Older packages need to be replaced once with a release that includes
the repository configuration.

DEB packages are built on Ubuntu 24.04 and require compatible Debian or Ubuntu
libraries. The RPM
repository currently targets Fedora 44 and 45 on x86_64 and aarch64. Other Fedora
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

## Store and site credentials

Set the GitHub Actions secrets for the destinations being published. The release
stops before publication if required configuration is missing. Linux repository
publication also requires the signing key.

- `SNAPCRAFT_STORE_CREDENTIALS` with permission to upload Bellbird snaps.
- `AZURE_AD_TENANT_ID`, `AZURE_AD_APPLICATION_CLIENT_ID`,
  `AZURE_AD_APPLICATION_SECRET` and `SELLER_ID` when submitting to Microsoft Store.
- `BELLBIRD_SITE_TOKEN` with Contents and Pull requests read and write access
  to `diegopn/bellbird-site` only. The account must be allowed to merge pull
  requests into `main` under the site's branch rules.

Set repository variables `MSSTORE_PRODUCT_ID`, `MSSTORE_PACKAGE_IDENTITY`,
`MSSTORE_PUBLISHER` and `MSSTORE_PUBLISHER_DISPLAY` from the reserved
Bellbird listing. The Microsoft account must authorize the application to
submit updates. The Snap name must be registered to the publishing account.
FlatPark notifications require an existing listing linked to the upstream repository.

Microsoft submissions are disabled by default. Once the initial Store
certification finishes and the credentials are ready, run **Desktop packages**
from the published version tag with `release_tag` set to that tag and
`microsoft_only` enabled. This submits only to Microsoft Store. Set the
repository variable `MSSTORE_PUBLISH_ENABLED` to `true` to include Microsoft
submissions automatically in future releases.
Release runs also retain the combined `Bellbird.msixupload` as the
`bellbird-microsoft-store-<version>` artifact for manual submission in Partner Center.

After the GitHub release, the workflow deploys signed Linux repositories,
updates the site's version and download links through a pull request, notifies
FlatPark, and submits packages to each configured store. Merging the site pull
request triggers its GitHub Pages build. Snap uploads
both architectures to stable. Microsoft Store receives a combined MSIX bundle.
Store review and automatic updates follow each store's policies.

## FlatPark

Bellbird does not maintain or publish a separate Flatpak bundle. FlatPark
packages the official release DEBs as Flatpak extra-data.

FlatPark records Bellbird as developer-approved in its
[upstream approvals](https://flatpark.org/docs/reference/upstream-approvals/).

The files in `packaging/flatpark/` describe a package that downloads the official
Debian release for each architecture. The generated entry copies the project's
desktop file, AppStream metadata and icon. Screenshots remain linked to the
same upstream images. FlatPark requires its own prefilled issue form in the
AppStream bugtracker field. The package uses the GNOME runtime and opens files
through the desktop portal.

The release workflow notifies FlatPark after publishing the matching Debian
assets. To prepare the entry locally for inspection, download those exact files.

```sh
gh release download v0.6.2 -R diegopn/bellbird --pattern 'Bellbird-0.6.2-*.deb' --dir /tmp/bellbird-debs
python3 scripts/prepare-flatpark.py \
  --amd64 /tmp/bellbird-debs/Bellbird-0.6.2-amd64.deb \
  --arm64 /tmp/bellbird-debs/Bellbird-0.6.2-arm64.deb
```

The script requires Python 3.11 or newer, `ar` and, for zstd-compressed packages,
`zstd`. It checks the package name, version, architecture and embedded desktop
metadata, then records each package's size and SHA-256. The default output is
`target/flatpark/registry/io.github.diegopn.Bellbird/`. CI candidates use the
same DEBs uploaded to the release and check the manifest and extraction for
both architectures. Regenerate from the public release assets before submitting
a registry change, so the checksums match the files users download.

The publish action notifies FlatPark of new releases. FlatPark also checks for
releases on a schedule if the notification fails. Changes to the wrapper,
manifest permissions or listing metadata need a separate change in the
[FlatPark registry](https://github.com/flatpark/flatpark/tree/main/registry/io.github.diegopn.Bellbird).
The generated candidate contains the files for that change.

Before opening a FlatPark pull request, build and install the candidate using
[the FlatPark submission instructions](https://flatpark.org/docs/packagers/submitting/).
Check the file chooser, conversion, template selection and export in the
sandbox. Follow FlatPark's current requirements for developer approval and
review. Submission and approval are separate from preparing the files.

## Snap Store

The Snap build uses `snap/snapcraft.yaml` and the same project icon. Build with
`snapcraft` on each target architecture or use the matching CI artifacts.
Store publication requires an authorized Snap Store account and an available
snap name.

The release workflow uploads both architectures to stable after publication.
Register the name and configure the secret first. To retry an upload manually
after authenticating:

```sh
snapcraft register bellbird
snapcraft upload Bellbird-0.6.2-amd64.snap --release=stable
snapcraft upload Bellbird-0.6.2-arm64.snap --release=stable
```

Review the Store listing in the publisher dashboard. Use `snapcraft
upload-metadata` with the matching snap if the summary, description or icon
needs updating. Upload the five files from `data/screenshots/` in filename order
in the dashboard and select the Productivity category. The Snap Store manages
screenshots separately from the project manifest. The featured banner is
`data/store/bellbird-featured-banner.png` and is uploaded in the same dashboard.

## Release checklist

Update the Cargo version and matching AppStream and citation versions, then
merge into `main`. Run Desktop packages from `main` with `release_tag` set to
the version tag and `publish_release` enabled. The workflow checks both
architectures before creating the GitHub release and publishing to the configured
destinations. Snap packages are tested before direct publication to stable and
checked again after installation from the store.
An ordinary `develop` push only creates test artifacts. When the Microsoft
Store identity variables are present, the test MSIX packages use that identity.

If a store submission fails, rerun the failed jobs in the original workflow.
Check the store dashboards for certification status. Existing Linux users need
to install a release containing the repository configuration once.
