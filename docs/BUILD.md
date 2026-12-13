# Building and testing Facet

See [local performance and Windows checks](../qa/RESULTS.md) for release measurements and outstanding checks.

Run all commands from the repository root. Use PowerShell 7, current stable Rust for x86_64-pc-windows-msvc (tested with Rust 1.100), rustfmt, Clippy, Visual Studio C++ build tools and the Windows SDK. Install cargo-audit with `cargo install cargo-audit --locked`. In the checkout run `./package.ps1`. It fetches the locked dependencies, checks advisories, refreshes embedded notices, runs formatting, lint and tests, builds the release and copies the standalone binary to dist. Close running copies before rebuilding. Use `./package.ps1 -Offline` only after the locked graph is cached and audited. See the [local patch notes](../vendor/README.md) and [third-party notices](../assets/notices.txt).

Run `cargo test --workspace --locked -- --include-ignored` to include the registry round trip. It uses a temporary, isolated HKCU subtree. The following optional checks open visible windows. They use procedurally generated test models and write local screenshots and logs to the ignored qa/results directory. Run them one at a time on an idle desktop.

| PowerShell command | Check |
| --- | --- |
| `./qa/fixtures.ps1` | Generate local files in qa/results, including a 1,048,576-triangle spiral vase. Run this first. |
| `./qa/gallery.ps1` | Reproduce the screenshots and compare opaque, masked and reference pixels on the GPU. |
| `./qa/viewer.ps1` and `./qa/browse.ps1` | File arguments, native picker cancel/reopen, UI Automation on an axis button, dialogs, gestures, compact layout, errors and all supported formats. Review the PNG captures. |
| `pwsh -STA -File ./qa/drop.ps1` and `./qa/windows.ps1` | Native copy-only OLE drop, simultaneous launches, and auto-rotation pause when minimized. |
| `./qa/frame.ps1 -Executable dist/Facet.exe` | Window corners, caption and minimize/restore. Add `-Drag` only when the mouse is free. |
| `./qa/pointer.ps1` and `./qa/pointer.ps1 -HomeView` | Send passive client mouse movement for five seconds across the viewport or beside the interactive dial. Check the four-second sample for zero new frames and idle per-process 3D counters. |
| `./qa/dial.ps1` | With animations enabled, verify two distinct tilt poses, zero new frames when held steady and a pixel-identical return to center. |
| `./qa/motion.ps1` and `./qa/motion.ps1 -HomeView` | Move the real pointer, hover a control, move within it and leave. Expect a short animation at each boundary and no sustained redraws between them. The test stops if the pointer is in use. |
| `./qa/measure.ps1` | Compare idle and rotation on the local GPU. The optional `--profile` flag logs timestamps and draw counts to redirected stderr on exit. Update intervals measure application frames. Monitor presentation timing can differ. |

Normal cursor movement is filtered before the GUI event loop. Active drags, exact press and wheel coordinates and hover changes are forwarded. Motion inside the welcome dial is sampled during an active tilt. At rest the viewport is cached in GPU memory. Control transitions can reuse the cached image. A model swap, camera move, display mode or viewport size change invalidates the view.
