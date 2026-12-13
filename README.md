# Facet

A portable 64-bit Windows model viewer. Run [dist/Facet.exe](dist/Facet.exe) on a machine with a hardware OpenGL 3.3 driver. Drop one file onto the window, use **Open model** or pass its path on the command line. Each launch can open a separate window. No installer, network connection or adjacent data files are required.

## File types

Use **File types** or **Ctrl+,**. Select the extensions you want, then choose **Save and open Settings**. In [Windows Default apps](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-default-apps-settings), pick Facet for each desired extension. If Windows opens the general page, search by extension. Return to Facet's file types panel to see which defaults are active.

Registration is per user. Keep the executable in place or save your selections again from its new location. Unchecking a type removes the offer from Facet's registration. Choose a different default in Windows before removing Facet. Existing class handlers remain usable if Windows still points to them. Facet leaves other applications and 3MF alone.

| Input | Scope |
| --- | --- |
| STL | Binary and ASCII. Dimensions use the source coordinates because STL omits units. |
| OBJ | Mesh positions, normals, signed indices and simple polygon fans. No MTL or texture import. |
| GLB and glTF 2.0 | Static triangles, strips and fans, node transforms, vertex colors and base color textures in PNG or JPEG. Local buffers and images must stay within the model folder. No animation, skinning, full PBR, compressed geometry or remote downloads. |

The viewer accepts up to 20 million triangles and a main file up to 1.2 billion bytes. Available RAM, VRAM and texture limits can impose lower ceilings. Loading runs on a worker and keeps the previous model visible if the new file fails. A successful upload releases the CPU mesh. Very large uploads may briefly pause interaction.

## Controls

| Action | Input |
| --- | --- |
| Open, reload, close model | Ctrl+O, F5, Ctrl+W |
| Orbit | Left drag or arrow keys |
| Pan | Right drag, middle drag or Shift and left drag |
| Zoom | Scroll near the point of interest, or press + or − |
| Fit, reset | Double-click or F, Home |
| Front, right, top | 1, 2, 3 or click the axis labels |
| Mesh edges, normals | W, N |
| Grid, perspective, auto-rotation | G, P, R |
| Controls and active GPU | F1 |

## Build and test

See [local performance and Windows checks](qa/RESULTS.md) for release measurements and outstanding checks.

Use PowerShell 7, current stable Rust for x86_64-pc-windows-msvc (tested with Rust 1.100), rustfmt, Clippy, Visual Studio C++ build tools and the Windows SDK. Install cargo-audit with `cargo install cargo-audit --locked`. In the checkout run `./package.ps1`. It fetches the locked dependencies, checks advisories, refreshes embedded notices, runs formatting, lint and tests, builds the release and copies the standalone binary to dist. Close running copies before rebuilding. Use `./package.ps1 -Offline` only after the locked graph is cached and audited. See the [local patch notes](vendor/README.md) and [third-party notices](assets/notices.txt).

Run `cargo test --workspace --locked -- --include-ignored` to include the registry round trip. It uses a temporary, isolated HKCU subtree. The following optional checks open visible windows. Run them one at a time on an idle desktop.

| PowerShell command | Check |
| --- | --- |
| `./qa/fixtures.ps1` | Generate local files in qa/results, including a 1,048,576-triangle spiral vase. Run this first. |
| `./qa/viewer.ps1` and `./qa/browse.ps1` | File arguments, native picker, dialogs, gestures, compact layout, errors and all supported formats. Review the PNG captures. |
| `pwsh -STA -File ./qa/drop.ps1` and `./qa/windows.ps1` | Native copy-only OLE drop, simultaneous launches, and auto-rotation pause when minimized. |
| `./qa/frame.ps1 -Executable dist/Facet.exe` | Window corners, caption and minimize/restore. Add `-Drag` only when the mouse is free. |
| `./qa/pointer.ps1` and `./qa/pointer.ps1 -HomeView` | Send passive client mouse movement for five seconds. Check the four-second sample for zero new frames and idle per-process 3D counters. |
| `./qa/motion.ps1` and `./qa/motion.ps1 -HomeView` | Move the real pointer, hover a control, move within it and leave. Expect a short animation at each boundary and no sustained redraws between them. The test stops if the pointer is in use. |
| `./qa/measure.ps1` | Compare idle and rotation on the local GPU. The optional `--profile` flag logs timestamps and draw counts to redirected stderr on exit. Update intervals measure application frames. Monitor presentation timing can differ. |

Normal cursor movement is filtered before the GUI event loop. Active drags, exact press and wheel coordinates and hover changes are forwarded. At rest the viewport is cached in GPU memory. Control transitions can reuse the cached image. A model swap, camera move, display mode or viewport size change invalidates the view.
