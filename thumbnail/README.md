# Facet STL thumbnail prototype

This separate Windows x64 experiment keeps the viewer and the normal Store package unchanged. It uses the existing locked versions of glam and Microsoft windows-rs, covered by the viewer's third-party notices. The shared STL primitives live in [src/stl.rs](../src/stl.rs).

Build from the Facet repository root with the Windows MSVC toolchain.

```powershell
cargo test --manifest-path thumbnail/Cargo.toml --release --locked
cargo build --manifest-path thumbnail/Cargo.toml --release --locked
./qa/fixtures.ps1
./thumbnail/target/release/Preview.exe ./qa/results/ASCII.stl
```

Preview.exe loads the adjacent DLL by absolute path. It creates the provider through its exported class factory, supplies a memory stream and displays a 384 px thumbnail. Drop a single STL onto Preview.exe or pass its path. With no arguments it looks for `Samples/Flanged sleeve.stl` beside the executable. Use `--check` followed by one or more sample paths for 100 requests per file at three sizes, a malformed stream check and a DLL unload eligibility check.

The provider implements [Microsoft's stream-based thumbnail pattern](https://learn.microsoft.com/en-us/windows/win32/shell/building-thumbnail-providers). Its CPU renderer returns a transparent, premultiplied 32-bit DIB. It accepts one ASCII solid or a binary STL with an exact byte count. Limits include 16 MiB, 300,000 input faces, 512 px, 1,024 stream reads and 24 million raster candidates. Complex overlaps can reach the work budget below the size limits. Unsupported content returns an error so the caller can fall back to its icon.

## Packaging experiment

After building the DLL and a local Store viewer package, use `./thumbnail/test-package.ps1 -ViewerPackage <local-msix>`. The script stages a separate test identity under target, splits out STL from the other seven extensions, adds an STA COM surrogate and a single [desktop2 thumbnail handler](https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-desktop2-thumbnailhandler), signs with a disposable untrusted certificate, then verifies package readback. It never registers the DLL or installs the package.

Keep delivery experimental until an isolated Windows VM confirms activation, coexistence with other providers, cache refresh after replacement, cold and warm folder performance, resource usage, upgrade and clean removal. Record existing defaults and handlers first. Never clear the machine-wide cache or register this DLL from a movable folder. See [inspection acceptance criteria](../docs/INSPECTION.md).
