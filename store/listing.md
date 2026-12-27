# Facet – 3D Model Viewer

English (United States) · Almantix · Windows desktop · x64 · [Support](https://github.com/oshoubber/Facet/issues) · [Privacy](PRIVACY.md)

## Short description

A lightning-fast 3D viewer for Windows, written in Rust. Works offline. No account required.

## Description

The spiral vase in our screenshots has over a million triangles. Written in Rust, Facet runs natively on Windows and uses your GPU for smooth rotation and zoom.

No account required. No sign-in. Works offline. Facet opens your models locally and never uploads them.

Drop in a model and see its dimensions and triangle count right away. Drag to orbit, scroll toward a detail, or click an axis for a straight-on view. Press W to see how the triangles follow a curve or N to inspect surface normals.

Checking a part before printing? Open an STL or 3MF straight from File Explorer. After your next export, press F5 to reload the file. Open a second window to compare revisions side by side.

Facet opens STL, OBJ, GLB, glTF, PLY, OFF, VTK and 3MF models. Open compressed STL.GZ and OBJ.GZ files directly, or preview the model parts in a Bambu Studio 3MF project. For models with separate materials and textures, keep the companion files in the model folder.

Facet is a viewer. It previews static geometry and basic materials. Editing, slicing, STEP files, point clouds and animation playback are outside its scope. STL files omit units. Facet defaults to millimeters. Choose a different label in Settings without rescaling the coordinates.

The same viewing features are available in a free portable edition on GitHub. A one-time purchase supports development and includes Microsoft Store installation and automatic updates.

## Features

- Open models offline with native, GPU-accelerated rendering. No account required.
- Check dimensions and triangle count while you orbit, pan and zoom.
- Measure distances and circular diameters with edge and corner snapping.
- Explore cross-sections along three axes with an adjustable cutting plane.
- Inspect triangle edges and surface normals in perspective or orthographic views.
- Reload your latest export with F5 or compare revisions in separate windows.
- Preview 3MF assemblies and open compressed STL.GZ and OBJ.GZ files directly.

## Requirements

64-bit Intel or AMD PC running Windows 10 version 2004 or later, including Windows 11. Requires a hardware graphics driver with OpenGL 3.3 or newer. Large scenes require additional memory.

## Search terms

3D viewer, STL viewer, 3MF viewer, OBJ viewer, glTF viewer, mesh inspection, surface normals

## Screenshot captions

1. Inspect 1,048,576 triangles with the model dimensions in view.
2. Use surface normals to inspect the curves of the same model.
3. View the triangles of a colored PLY mesh from above.
4. Orbit the ring to see its vertex colors and changing profile.
5. Drop a model into Facet or open it with Ctrl+O.

## Certification notes

Facet is a native Win32 desktop application written in Rust. It uses runFullTrust to run its existing desktop executable, create a hardware OpenGL context and open user-selected models and their companion files through standard Windows file APIs. It does not require administrator rights, a sign-in, a background service or a separate installer. The Microsoft Store manages updates.

Use an x64 PC with hardware OpenGL 3.3. Start Facet and press Ctrl+O to open a local STL or OBJ. Drag to orbit, scroll to zoom, press W for edges, N for normals and Home to reset the view. Press F1 for keyboard controls and graphics details. To test Explorer registration, right-click a supported model and choose Open with. Selecting a new default is optional.
