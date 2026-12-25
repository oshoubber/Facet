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
