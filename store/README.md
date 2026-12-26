# Microsoft Store build

The Facet Microsoft Store package targets Windows desktop x64. [AppxManifest.xml](AppxManifest.xml) contains the Almantix package identity for Store product `9P7CVNHPFHWZ`.

## Build from the repository root

Use PowerShell 7, Rust MSVC x64, cargo-audit and a Windows SDK containing MakePri and MakeAppx. Run:

```powershell
./package.ps1 -Store
```

With the dependencies cached, `-Offline` skips the fetch and the online audit. Run `cargo audit --deny unmaintained` separately in that case.

The Store build disables the default `portable` feature and uses an isolated Cargo target directory. It omits the GitHub updater and registry writer. Windows registers all eight supported file extensions as Open with choices. It leaves default app selection to the user.

Store package versions map `major.minor.patch` to `(major + 1).minor.patch.0`. This keeps the first component positive and the fourth reserved for Microsoft. Increment the Cargo version for each subsequent Store release. The app itself reports the Cargo version.

The packager builds the icon resource index, packs and extracts the MSIX, checks the unpacked files against staging and scans the executable for portable-only code. Outputs go to `dist/store`. The MSIX is unsigned for Store ingestion. Keep the public GitHub release portable. The existing `./package.ps1` workflow continues to build it.

## Check the viewer

Run on a Windows desktop with hardware OpenGL 3.3, substituting the current package name:

```powershell
./store/test.ps1 -Package ./dist/store/Facet-1.3.0.0-x64.msix
```

This opens test windows using the extracted executable and generated models. It saves the five listing images under `dist/store/screenshots` and inspection images under `qa/results/store-*`. Inspect them for clipping, lighting and readable text. This test does not install an MSIX or verify Explorer activation.

## Installation testing

Use a development-signed copy in an isolated Windows environment with hardware OpenGL. Check Start menu launch, Explorer activation with spaces in paths, companion textures, default app selection, keyboard access, screen reader behavior and clean removal. Run the Windows App Certification Kit from an elevated test session. Keep certificates and private keys out of the repository.

[Privacy policy](PRIVACY.md) · [Store listing](listing.md) · [Microsoft’s MSIX readiness checklist](https://learn.microsoft.com/en-us/windows/apps/publish/store-readiness-checklist) · [Package version rules](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements)

## Store updates from GitHub Actions

The [Microsoft Store workflow](../.github/workflows/store.yml) runs after the portable
workflow succeeds on main. It only builds a release when that commit matches the
latest stable GitHub tag. A separate Windows job builds the MSIX without Store
credentials. The package and checksum are Actions artifacts for seven days.
The portable release stays independent.

### One-time configuration

1. Wait for product `9P7CVNHPFHWZ` to be published. Link an Entra tenant to
   Partner Center and register a dedicated publishing application with the
   [Store submission API permissions](https://learn.microsoft.com/windows/uwp/monetize/create-and-manage-submissions-using-windows-store-services).
   Limit who can edit workflows on main. The publishing role can have account-wide access.
2. Configure a GitHub Actions federated credential in that application. Use issuer
   `https://token.actions.githubusercontent.com`, audience `api://AzureADTokenExchange`,
   and the exact subject for `oshoubber/Facet` on `refs/heads/main`. Check the
   [subject format](https://docs.github.com/actions/reference/security/oidc)
   for immutable repository IDs. Never use a pull request or wildcard subject.
3. Set repository Actions variables `STORE_TENANT_ID` and `STORE_CLIENT_ID`.
   Set `STORE_MODE=check` and run **Microsoft Store → Run workflow → sync** on main.
   This reads the published base price tier. Compare the same submission in Partner
   Center with the expected US price of $2.99. Only then set `STORE_PRICE_ID`
   to that exact tier. Never guess it. If Microsoft returns Base, Free, no usable
   tier, or custom market prices, use Partner Center for updates.
4. Set `STORE_MODE=draft` for the first new version. Review the uploaded draft and
   pricing without editing the draft in Partner Center. The repository owner can
   run **approve** with the exact submission ID while the same release is current.
   This requests certification and immediate release on approval. After confirming
   publication, set `STORE_MODE=auto` for future releases.

With `auto`, a daily check also picks up the latest stable version after a busy
certification queue clears. Review any failed or interrupted draft in Partner
Center. The workflow never deletes or adopts an existing submission automatically.
Use **sync** to retry the current release. To pause future uploads, set
`STORE_MODE=build` (the default). Manual **build** checks out main and only
produces an artifact. No mode change cancels a submission already sent.

Run `node --test store/submit.test.mjs` to exercise the submission rules offline.
