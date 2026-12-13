# Design decisions

Facet is for the gap between downloading a mesh and deciding what to do with it. Double-click a file, check its proportions and surface, flip it around and close the window. That workflow shaped both the interface and the rendering loop.

## Keep the model in view

The file name shares the title bar with the Windows controls. One Settings gear opens File types and Controls & GPU. Switching tabs preserves pending choices until you save or dismiss the panel. Dimensions and triangle count sit in the upper-left corner. The axis labels double as buttons for standard views. A floating toolbar groups surface modes, scene controls and camera actions. On narrow windows, the name moves below the title bar and the gesture hints disappear first.

A neutral material, a soft rim and a fading floor grid help reveal the silhouette. The cyan accent identifies selected controls. In normals mode, the colors encode the direction of the visible, camera-facing surface. This is useful for spotting shading discontinuities. It cannot certify mesh winding or printability.

![Normals mode on a fluted spiral vase](screenshots/orientation.png)

## Frame the actual geometry

The loader computes the bounds in model coordinates. It centers the camera on that box and measures the largest distance from the center to an actual vertex. This second pass costs a linear scan once per load. It keeps flat and diagonally oriented objects from looking unnecessarily small, and it leaves room to orbit without constantly changing zoom.

STL stores no unit metadata. Facet labels those dimensions as source units. glTF scenes are transformed into a Z-up view with their dimensions reported in meters. Zoom is anchored at the pointer so a detail stays under the cursor while you move closer.

## Keep importing independent of Windows defaults

The picker accepts all supported models, including compressed STL and OBJ. File types in Settings control which extensions Facet offers to Windows. Importing a model never writes a registration. This lets a slicer keep opening 3MF projects on double-click while Facet previews the same files on demand.

The import worker reads 3MF model parts from the ZIP in memory, follows build and component transforms, and converts coordinates to millimeters. PLY, OFF and VTK share an indexed polygon loader. All paths feed the existing triangle renderer. Gzip and ZIP reuse the DEFLATE decoder already used for PNG. STEP remains deferred because the viewer would also need to evaluate and tessellate CAD surfaces.

## Spend work when the image changes

A high-refresh monitor makes a small input mistake expensive. An early build produced 771 frame updates in four seconds when the pointer moved over a stationary mesh. The visible scene never changed.

1. Each layout pass publishes the active control rectangles. The Windows event handler forwards motion when a control boundary changes, a button is down or capture is active. Presses and wheel events synchronize the precise coordinates first.
2. The Windows backend uses ordinary window input. A second raw mouse event stream would bypass those checks.
3. Once the view settles, the renderer copies the viewport into a GPU texture. The camera, render settings and viewport dimensions identify that cached image. Replacing a model explicitly invalidates it.
4. A button hover can now animate over the cached image. Once the transition finishes, the window waits for input or another change. At 1400 × 943, an RGBA8 copy of the viewport costs about 4.5 MiB of GPU memory.

The same rule applies to the start screen. The trefoil is real geometry generated locally, with a short entrance animation. Moving inside the dial tilts the mesh toward the pointer by up to about 12 degrees. Each scheduled frame samples the latest pointer position. The mesh returns to center when the pointer leaves the ring and stops redrawing once settled. The app follows the Windows animation preference at startup.

## Keep the STL path small

The binary reader works in blocks of 4,096 facets. It computes a face normal from the vertices, packs the normal once and writes three 16-byte vertices. A million-triangle STL needs roughly 46 MiB of vertex data. The cost is repeated positions at triangle boundaries. The benefit is straightforward upload with no vertex deduplication table and predictable per-face shading.

A worker parses the new model while the current view stays available. The old mesh is released only after the new upload succeeds. Text input reuses a line buffer. glTF adds a color and UV stream when needed, shares decoded images and combines adjacent primitives with matching texture and alpha cutoff. Shader inputs are resolved once when the programs link.

## Keep Windows integration optional

The single executable embeds the icon, fonts, shaders and notices. Startup creates no file registrations. Choosing **Save and open Settings** advertises just the checked types for the current account. Windows handles the final default selection. The [registration tests](../src/windows.rs) exercise all selection combinations and use an isolated registry subtree for the write test.

The native file picker runs on a dedicated Windows apartment thread. The main window remains able to process messages. Accessibility callbacks read precomputed state, avoiding a recursive lock when UI Automation asks for axis labels. The [picker regression check](../qa/browse.ps1) covers cancellation, reopening a textured GLB and invoking an axis through UI Automation.

See the [performance report](../qa/RESULTS.md), [build guide](BUILD.md) and [dependency patch notes](../vendor/README.md).
