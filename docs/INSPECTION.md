# Facet selling points, inspection tools, and File Explorer thumbnails

Original v0.3.0 planning notes. See the [v0.4.0 release notes](releases/v0.4.0.md) for the shipped feature set and [Store listing](../store/listing.md) for current copy. The Explorer provider remains experimental.

## Why choose Facet today?

Lead with the moment someone needs Facet. They just exported a part, downloaded a model, or received a design and want to see it *now*. Put speed, size, and offline use in the first two lines. Mention Rust alongside native Windows rendering so readers understand what they get. Use the publisher name **Almantix** in posts to help people find the right Facet.

**Keep the promise unambiguous.** Facet has no account system. Say “No account required” without qualifying it by account type or linking it to offline mode. Someone opening their first file should know they can get straight to the model.

### Suggested Microsoft Store short description

> A lightning-fast 3D viewer for Windows, written in Rust. Under 9 MB on the Microsoft Store. Works offline. No account required.

### Suggested opening for the Store description

> The spiral vase in our screenshots has over a million triangles. The viewer fits in under 9 MB on the Microsoft Store. Written in Rust, Facet runs natively on Windows and uses your GPU for smooth rotation and zoom.
>
> No account required. No sign-in. Works offline. Facet opens your models locally and never uploads them.
>
> Drop in a model and see its dimensions and triangle count right away. Drag to orbit, scroll toward a detail, or click an axis for a straight-on view. Press W to see how the triangles follow a curve or N to inspect surface normals.

When updating [the listing source](../store/listing.md), retain format limitations, hardware requirements, and the free portable edition disclosure. Explain the purchase in plain language. **A one-time $2.99 purchase supports development and includes Microsoft Store installation and automatic updates.** The free GitHub edition has the same viewing features.

### Features to highlight and show

| What matters to the buyer | What to show in the listing or a launch post |
| --- | --- |
| Open large meshes in a small native app | Lead with the existing spiral vase screenshot. Caption it “Inspect 1,048,576 triangles with the model dimensions in view.” Keep the count visible. |
| Work offline with private designs | Say “No account, no model uploads, no ads.” Facet processes files locally and leaves originals unchanged. See the [privacy policy](../store/PRIVACY.md). |
| Check an export before printing | Show the same shape shaded and in normals view, followed by a close-up of triangle edges. Explain what W and N reveal. |
| Check the next revision quickly | Show F5 reloading a revised export and two windows side by side. These make a useful short demo. |
| Open files other viewers may skip | List STL, OBJ, GLB, glTF, PLY, OFF, VTK, and 3MF. Highlight direct opening of STL.GZ and OBJ.GZ and previewing the model parts in Bambu Studio 3MF projects. |
| Leave the viewer open while designing | Explain that Facet reuses the rendered view when the scene is still and pauses automatic rotation when minimized. |

### Short launch post

> Just exported a part? Open it in **Facet by Almantix**, a lightning-fast Windows 3D viewer written in Rust. Under 9 MB on the Microsoft Store. Check dimensions, inspect the mesh, and press F5 to see your next revision. Works offline. No account required. No model uploads.
>
> [Get Facet on the Microsoft Store](https://apps.microsoft.com/detail/9P7CVNHPFHWZ) · [Try the free portable edition](https://github.com/oshoubber/Facet/releases/latest)

### Evidence to recheck before publishing

- **Size** — The Windows Microsoft Store app showed **8.7 MB** under “Approximate size” for [Facet](https://apps.microsoft.com/detail/9P7CVNHPFHWZ?hl=en-US&gl=US) at the v0.3.0 check. Use “under 9 MB on the Microsoft Store” for that edition. Avoid promising a particular download size. The [portable v0.3.0 executable](https://github.com/oshoubber/Facet/releases/tag/v0.3.0) is 9,356,800 bytes (9.36 MB or 8.92 MiB). Use “under 10 MB” for the portable file. Recheck the visible Store size after packaging changes, particularly the thumbnail component.
- **Speed** — In [two v0.1.0 tests](../qa/RESULTS.md) on an RTX 5090 PC, Facet took 167–170 ms from near process entry through the return of GPU upload calls for a cached 1,048,576-triangle binary STL. This excludes display time. Repeat on the current Store build and a typical PC before quoting timings in sales copy. Record cold and warm runs separately. Avoid “fastest,” universal frame rates, or a guaranteed launch time.
- **Feature boundaries** — The current dimensions describe the full model. Opening a file from Explorer is already supported. Only advertise section cuts, point-to-point distances, or Explorer thumbnails once each ships and passes its acceptance tests in the relevant edition. Keep comparisons focused on demonstrable capabilities.

## Implementation order

Implement one feature at a time, starting with **cross-section inspection**, then **point-to-point measurements**. Prototype **Windows File Explorer thumbnails** separately. The first two tools need to agree on which surfaces are visible. The third runs outside the viewer and needs its own installation and cleanup tests.

Keep Facet a lightweight, offline Windows viewer. Preserve the floating toolbar, keyboard access, reduced motion, and quiet idle behavior described in [Design decisions](DESIGN.md). Keep the model in view. Show tool controls only while needed. Prefer existing Rust, egui, and OpenGL code. Review license, size, and notice implications before adding dependencies.

The scope excludes slicing for printers, modifying or converting models, volume estimates, and exporting PNG screenshots. Explorer thumbnails mean seeing the shape of each model while browsing a folder, before opening Facet.

## 1. Cross-section inspection

**User story** — I have a hollow part and want to see a channel inside it without editing the file.

- [ ] Add **Section** to the model toolbar with an accessible label and a compact panel. Hide it on the welcome screen. Start at the middle of the Z axis. Offer X, Y, Z, a position slider, **Flip side**, and **Reset**. Keep ordinary orbit, pan, zoom, and view presets available.
- [ ] Anchor the plane to the model. Map the slider from the model minimum to maximum along the selected axis. Display the offset from the minimum in the same units as the dimensions. Disable a zero-length axis and choose a usable axis for flat models. Flip which half is visible without moving the plane.
- [ ] Leave the original mesh, dimensions, and triangle count unchanged. Turning Section off restores the whole model at the current camera position. Start with an open cut. Do not fill cavities or suggest that a mesh is solid. Consider cut outlines or caps only after testing open and non-manifold meshes.

### Implementation notes

- [`App::finish`](../src/main.rs) has access to `Model.min`, `max`, and `radius` before [GPU upload](../src/gpu.rs) consumes the model. Retain the bounds and unit metadata only after a successful swap. Preserve the old model and inspection state on a failed import. Reset the tools on a successful replacement, reload, or close.
- [`model.vert`](../src/model.vert) already passes `local = (pos - center) / radius` to [`model.frag`](../src/model.frag). Convert the cut coordinate to that same space. For example, hide fragments where `side * (local[axis] - cut) > 0`, with side equal to +1 or −1. Apply this to the model only, including textured, shaded, wireframe, and normals views. Leave the grid and welcome object alone.
- Include section state in `gpu::View`. The settled snapshot is keyed by view and size. Changing the axis, side, or offset must invalidate it. Reuse uploaded buffers during slider drags. Avoid rebuilding triangles on the CPU.
- Keep panel input separate from camera gestures in [`ui.rs`](../src/ui.rs) and [`pointer.rs`](../src/pointer.rs). Check current shortcuts before adding new ones. Update the F1 help.

**Acceptance tests**

1. Cut a 20 × 30 × 40 mm 3MF box at the Z midpoint. The readout is 20 mm. Flip swaps the two halves. Orbiting keeps the same geometry hidden.
2. Inspect a hollow tube, an open sheet, and a disconnected assembly. The bore stays open, flat axes behave predictably, and the slider endpoints and reset work in both projection modes.
3. Drag the slider on the existing million-triangle vase. Verify the mesh uploads once, the view updates while dragging, and drawing settles again afterward.

## 2. Point-to-point measurements

**User story** — I want the straight-line distance between two visible points, including points exposed by a section cut.

- [ ] Enter **Measure** and pause automatic rotation. Click a surface to place A, then another to place B. Show two distinct markers, a connecting line, and a readable distance. A third click starts a new pair. **Clear** removes both points. Escape cancels a pending point or exits the tool. Keep Section active independently.
- [ ] Preserve orbit on drag and zoom on scroll. A drag, toolbar click, background click, or grid click must never create an endpoint. Keep endpoints attached to their model positions while the camera moves. Hide or distinguish occluded markers. Clear the pair when the section plane changes so hidden points cannot silently contribute.
- [ ] Report Euclidean distance in model coordinates. Reuse Facet's dimension conventions. 3MF uses millimeters, glTF and GLB use meters, and STL and other unitless inputs use **units**. Never infer millimeters from an STL. Label results as surface picks. Vertex snapping, hole centers, and tolerance claims can wait.

### Implementation notes

- Prefer a click-only depth pick using the existing mesh on the GPU. A cached color snapshot in [`gpu.rs`](../src/gpu.rs) does not guarantee valid scene depth. On a click, request a fresh model draw and sample its depth before UI overlays, or render an equivalent depth pass into a dedicated framebuffer. Respect clipping and material alpha cutoffs. Ignore the cleared depth value. Avoid reading pixels on every mouse move.
- Use the actual viewport returned by the paint callback. Convert egui points to physical pixels, account for the viewport origin and inverted Y axis, and use pixel centers. Capture the exact pose and projection used for that draw. Discard stale results after a model or view change.
- Match Facet's custom projection in [`model.vert`](../src/model.vert) and `Render::scene`. Invert the same transform used for drawing, including pan, zoom, perspective, rotation, radius, and center. Do not use a generic perspective matrix. Store A and B in model space, then project them for the overlay on each view change. Share unit formatting with the dimensions readout.

**Acceptance tests**

1. Unit-test known points (0, 0, 0) and (3, 4, 0) for a distance of 5. Test projection and inverse projection together at several rotations, zoom levels, and nonzero pan in perspective and orthographic views.
2. Pick a box face at 100%, 125%, and 150% display scaling, including after resize and a long idle. Reproject each pick to within one physical pixel of the sampled position. Test a masked texture, an empty background, and a hollow model after clipping. Only visible geometry should register.
3. Verify the same pair keeps its distance through camera changes. Check units on 3MF, GLB, and STL. Test click versus drag, Escape, clear, reload, and failed import.

## 3. Windows File Explorer thumbnail previews

**User story** — I can tell similar STL files apart in a folder set to Large icons without opening each model or changing my default slicer.

### Prototype and packaging decision

- [ ] Start with an isolated **STL-only** proof of concept, covering ASCII and binary files. Render a centered, shaded three-quarter view on a transparent background at the requested size. Use deterministic lighting, generous margins, and a camera that handles long or flat parts. A preview must work with Facet closed.
- [ ] Factor the minimum stream-based geometry reading out of [`model.rs`](../src/model.rs). Prefer a small CPU renderer with a depth buffer for the prototype. Keep window creation, the viewer event loop, updater, and interactive GPU initialization out of the thumbnail provider.
- [ ] Implement a Windows COM thumbnail provider with [IInitializeWithStream and IThumbnailProvider](https://learn.microsoft.com/en-us/windows/win32/shell/building-thumbnail-providers). Keep process isolation enabled. Return the [32-bit DIB and correct alpha type](https://learn.microsoft.com/en-us/windows/win32/api/thumbcache/nf-thumbcache-ithumbnailprovider-getthumbnail) that Windows expects. Let Explorer manage its thumbnail cache.
- [ ] Treat files as untrusted even when the user only browses a directory. Bound input bytes, triangle count, allocations, render dimensions, and work per request. Fail promptly to the ordinary icon on unsupported, corrupt, or oversized files. Never launch the main app, prompt, access the network, or chase external paths. Test repeated requests for leaked handles and memory.
- [ ] **Store edition** — Review [`store/AppxManifest.xml`](../store/AppxManifest.xml) and [`store/pack.ps1`](../store/pack.ps1). Validate a packaged COM registration plus [desktop2:ThumbnailHandler](https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-desktop2-thumbnailhandler) in a signed test MSIX. The current association groups eight formats. Isolate STL so the prototype cannot claim the other seven. Check applicable Windows versions, install, update, and uninstall before shipping.
- [ ] **Portable edition** — Preserve the single executable and existing opt-in [file association behavior](../src/windows.rs). A DLL beside a movable EXE can leave broken registrations. Evaluate a separately installed optional component with a stable location and clean removal. Leave portable installs unchanged until that lifecycle is proven.
- [ ] Test on an isolated Windows profile or VM before any real machine registration. Record existing thumbnail handlers and defaults. Do not silently replace a competing provider, change the default opener, or clear the user's entire thumbnail cache. If coexistence is unreliable, report the limitation before enabling distribution.

**Acceptance tests**

1. Browse a folder of 100 varied STL files in medium, large, and extra-large icons. Check cold and warm loads, responsiveness, distinct silhouettes, and fallback icons. Replace one file with visibly different geometry and verify refresh.
2. Test a malformed count, truncated file, zero-area triangles, very large input, Unicode paths, and simultaneous requests. Explorer must remain responsive. No Facet windows or persistent background processes should appear.
3. Confirm the existing double-click app remains selected and other extensions are unaffected. Upgrade and uninstall the test component, then verify no stale registration remains. Only after this works, consider self-contained 3MF and GLB files.

## Verification and handoff

From the Facet root, run the checks below for viewer changes. See [build instructions](BUILD.md) and [Store packaging](../store/README.md) for prerequisites and interactive QA.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --locked --no-default-features
```

Build the affected editions before interactive testing. Use [fixtures](../qa/fixtures.ps1), [viewer checks](../qa/viewer.ps1), [idle redraw checks](../qa/pointer.ps1), and the [performance harness](../qa/measure.ps1). The last script measures rendering performance, not model distances. Compare before and after on the same hardware. Record which checks actually ran, any unverified Windows integration, and the next decision. Keep release, Store submission, and live shell registration separate from this implementation handoff.
