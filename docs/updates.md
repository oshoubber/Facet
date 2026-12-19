# Updating Facet

For v0.2.0 and earlier, download Facet.exe from the [latest stable release](https://github.com/oshoubber/Facet/releases/latest), close all viewers and replace the existing file. Keep the same path for shortcuts and file associations.

Starting in v0.3.0, **Settings → About** offers a manual check and a daily check switch. Facet stores the preference and most recent successful result in `%LOCALAPPDATA%\Facet\updates.json`. Checks contact GitHub over HTTPS. Model paths stay local. Automatic offline checks fail quietly.

Click the download arrow beside Settings to install a new stable version. Close other windows using the same installation and keep Facet in a writable folder. Installation waits for pending loads, verifies the download, then restarts at the original path with the current model. If the new app exits before signaling readiness, a temporary helper restores the previous version. For an interrupted install, close all copies and recover previous.exe from the adjacent .facet-update folder if necessary.

## Publishing

Run `./package.ps1` to audit, lint, test and package. To keep a running copy untouched, use `./package.ps1 -OutputDirectory target/verified`. Commit the Cargo version bump and updated lockfile together. Optionally add release notes under `docs/releases/vX.Y.Z.md`.

The [release workflow](../.github/workflows/release.yml) runs on main pushes and manual dispatch on main. It skips unchanged or older versions. A Windows runner builds the locked package. A separate job checks the Ed25519 pin, signs the exact manifest bytes, checks for existing tags and publishes the executable, checksum, update.json and update.json.sig at the triggering commit. The signature authenticates in-app updates. Windows Authenticode signing is separate.

The repository secret FACET_UPDATE_KEY holds the private PKCS#8 key. Only the signing step receives it. Facet embeds the public key in assets/update.pub. Never replace an existing key with the bootstrap script. For a planned rotation, first deliver a transition build signed by the old key that trusts the replacement. If the old key is lost, distribute a new trusted build manually.

## Windows integration tests

Run `./qa/build-updater-fixture.ps1`, then run `pwsh -File qa/test-updates.ps1 -Fixture <printed-path>` and repeat with `-Rollback`. The disposable copy uses local files, a throwaway signing key and two versions. The tests reopen a Unicode model filename and compare the installed bytes with the expected version.