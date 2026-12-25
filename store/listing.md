# Facet – 3D Model Viewer

English (United States) · Almantix · Windows desktop · x64 · [Support](https://github.com/oshoubber/Facet/issues) · [Privacy](PRIVACY.md)

## Short description

Inspect 3D models on your PC. Check dimensions, examine triangle edges and view surface normals in eight common formats.

## Description

Drop a model into Facet to see it from every angle. Orbit with a drag, zoom toward a detail or click an axis to line up a front, side or top view. Dimensions and triangle count stay in the corner while you work.

Checking a part before printing? Open an STL or 3MF, turn on the grid and inspect the triangles along a curve. Press F5 to reload the file after your next export. Open another window to compare designs side by side.

Facet opens STL, OBJ, GLB, glTF, PLY, OFF, VTK and 3MF models. It can also read compressed STL.GZ and OBJ.GZ files. For models with separate materials and textures, keep the companion files in the model folder.

Models stay on your PC. You can work offline without a Facet account.

Facet is a viewer. It previews static geometry and basic materials. Editing, slicing, STEP files, point clouds and animation playback are outside its scope. STL measurements use the model's original units.

The same viewing features are available in a free portable edition on GitHub. Purchasing this edition supports development and gives you Microsoft Store installation and updates.

## Features

- Inspect shaded surfaces, triangle edges and surface normals.
- Switch between perspective and orthographic views.
- Check dimensions and triangle count as you navigate.
- Reload a revised file with F5 or compare models in separate windows.
- Open models directly from File Explorer.

## Requirements

64-bit Intel or AMD PC running Windows 10 version 2004 or later, including Windows 11. Requires a hardware graphics driver with OpenGL 3.3 or newer. Large scenes require additional memory.

## Search terms

3D viewer, STL viewer, 3MF viewer, OBJ viewer, glTF viewer, mesh inspection, surface normals

## Screenshot captions

1. Check the size and triangle count of a spiral vase with over a million triangles.
2. Use surface normals to inspect the curves of the same model.
3. View the triangles of a colored PLY mesh from above.
4. Orbit the ring to see its vertex colors and changing profile.
5. Drop a model into Facet or open it with Ctrl+O.

## Certification notes

Facet is a native Win32 desktop application written in Rust. It uses runFullTrust to run its existing desktop executable, create a hardware OpenGL context and open user-selected models and their companion files through standard Windows file APIs. It does not require administrator rights, a sign-in, a background service or a separate installer. The Microsoft Store manages updates.

Use an x64 PC with hardware OpenGL 3.3. Start Facet and press Ctrl+O to open a local STL or OBJ. Drag to orbit, scroll to zoom, press W for edges, N for normals and Home to reset the view. Press F1 for keyboard controls and graphics details. To test Explorer registration, right-click a supported model and choose Open with. Selecting a new default is optional.
