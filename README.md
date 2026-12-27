<div align="center">

# Facet

**A lightweight, GPU-accelerated 3D viewer for Windows**

STL · OBJ · GLB · glTF · PLY · OFF · VTK · 3MF

[**Download Facet.exe**](https://github.com/oshoubber/Facet/releases/latest/download/Facet.exe) &nbsp; · &nbsp; [Release notes](https://github.com/oshoubber/Facet/releases/latest) &nbsp; · &nbsp; [Performance](qa/RESULTS.md) &nbsp; · &nbsp; [Design](docs/DESIGN.md)

</div>

![Facet displaying a spiral vase with 1,048,576 triangles](docs/screenshots/shaded.png)

Facet opens a model straight into a framed 3D view. Drag to orbit, scroll over a detail to zoom, or click either end of an axis to line up a view. Dimensions and triangle count stay in the corner while you inspect the surface.

## Get started

1. Download [Facet.exe](https://github.com/oshoubber/Facet/releases/latest/download/Facet.exe) and put it somewhere permanent. The portable executable is about 9.5 MiB.
2. Launch it and drop a model onto the window, press **Ctrl+O**, or pass a file path on the command line.
3. Press **F1** for the controls and the active graphics adapter.

Requires 64-bit Windows on x86-64 and a hardware OpenGL 3.3 driver. Fonts, icons and shaders are embedded. The viewer works offline and needs no installer.

| Open a file | Inspect surface normals |
| :---: | :---: |
| [![Welcome screen with a metallic trefoil and an Open model button](docs/screenshots/welcome.png)](docs/screenshots/welcome.png) | [![Spiral vase with normals shown as colors](docs/screenshots/orientation.png)](docs/screenshots/orientation.png) |

## Updates

**Upgrading from v0.2.0 or earlier?** Download Facet.exe once and replace the old file after closing Facet. Keep it at the same path.

From v0.3.0, use **Settings → About** to check manually or disable daily checks. When a newer version is available, click the download arrow to install and reopen your model. [How signed updates work](docs/updates.md)

## Features

- **Measure a part.** Press **M** to pick two points. Snap to edges and corners, click the opposite marker on a circular rim for its diameter, or drag a marker to adjust it. Settings → Units labels unitless files in millimeters by default. Changing the label preserves the original coordinates.
- **Look inside.** Press **S** to section the model along X, Y or Z. Drag the plane or enter an offset. Switching to Measure restores the full model.

- **Inspect the mesh.** Switch between shaded surfaces, triangle edges and normals. Toggle the floor grid, perspective and automatic rotation independently.
- **Keep your place.** Zoom toward the pointer, pan with the middle or right button, or double-click to fit the current angle. Reload a changed file with F5.
- **Compare models.** Each launch opens a separate window. A failed import leaves the previous model in view.
- **Stay idle.** After motion settles, hovering a button reuses the cached viewport. Moving across a stationary model outside interactive targets requires no new frames. Minimizing the window pauses automatic rotation.

## File support

| Format | What opens |
| --- | --- |
| STL | Binary and ASCII triangle meshes. Dimensions use the original coordinates because STL omits units. |
| OBJ | Positions, normals, UVs, signed indices and simple polygon fans. Referenced MTL files provide diffuse colors (`Kd`) and PNG/JPEG textures (plain `map_Kd` paths). Keep sidecars under the model folder. |
| GLB / glTF 2.0 | Static scenes with transforms, triangles, strips, fans, vertex colors and PNG/JPEG base color textures. Keep external files under the model folder. |
| PLY | ASCII and binary meshes in either byte order, with optional vertex normals and RGB colors. Requires faces. |
| OFF | ASCII OFF geometry with indexed polygon faces. |
| VTK | Legacy ASCII PolyData with points and polygons, including classic cells and 5.1 offsets. |
| 3MF | Meshes, build transforms and component assemblies, including separate model parts in Bambu Studio projects. Dimensions are in millimeters. Slicer settings, toolpaths, colors and print modifiers are outside the preview. |
| STL.GZ / OBJ.GZ | Open compressed models directly from the picker, drag and drop or command line. |

The new formats are available from v0.2.0. For polygon meshes, triangles and convex faces work best. Triangulate concave faces before export. Point clouds and STEP files are unsupported.

Facet previews geometry. It does not play animations or reproduce full PBR materials, skinning or compressed meshes. Opaque and masked materials respect their alpha modes. Translucency uses a simplified cutoff. The importer limits the main file to 1.2 billion bytes and the expanded scene to 20 million triangles. Available memory can lower those limits.

### Open models from Explorer

Open the **Settings** gear and choose **File types**, or press **Ctrl+,**. In v0.1.0, **File types** is directly on the title bar. Check only the extensions you want. Click **Save and open Settings**, then confirm Facet for each extension in [Windows Default apps](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-default-apps-settings). If the general page opens, search by extension. Facet shows a **Default** badge when you return.

<details>
<summary>File types panel and removal instructions</summary>

![Windows file association selection in Facet](docs/screenshots/associations.png)

Registration is per user and opt-in. Keep the executable at the same path when updating it. To move it, run the new copy and save your selections again. To remove it, choose another default in Windows, clear the file type selections in Facet and save before deleting the executable. Unchecking a type removes the offer from Facet’s registration. Existing handlers stay available to Windows until you change the default.

</details>

**Using Bambu Studio?** Leave 3MF unchecked to keep your existing double-click workflow. You can still drop a 3MF onto Facet or open it with Ctrl+O. Facet never registers generic `.gz` archives or `.mtl` sidecars.

## Performance

The spiral vase above contains **1,048,576 triangles**. On an RTX 5090 and a 240 Hz display, the Windows release completed the upload calls in **170 ms** in a warm-cache run and averaged **240 application updates per second** during rotation. Moving the pointer over the stationary model produced **zero frame updates** in a four-second sample.

See the [full measurements and test conditions](qa/RESULTS.md), including memory, GPU utilization, frame pacing and the mouse movement regression. The [design notes](docs/DESIGN.md) explain the tradeoffs behind the renderer and interface.

## Controls

| Action | Mouse or keyboard |
| --- | --- |
| Orbit | Left drag or arrow keys |
| Pan | Right drag, middle drag or Shift + left drag |
| Zoom | Scroll, **+** or **−** |
| Fit current angle / reset camera | Double-click or **F** / **Home** |
| Front / right / top | **1** / **2** / **3** or click −Y / X / Z |
| Back / left / bottom | **4** / **5** / **6** or click Y / −X / −Z |
| Mesh edges / normals | **W** / **N** |
| Grid / perspective / auto-rotate | **G** / **P** / **R** |
| Open / reload / close model | **Ctrl+O** / **F5** / **Ctrl+W** |
| Cancel an import or dismiss a panel | **Esc** |
| Settings / Controls & GPU | **Ctrl+,** / **F1** |

## Build from source

Facet uses Rust, egui and OpenGL. With the Windows MSVC toolchain, Windows SDK, PowerShell 7, rustfmt, Clippy and cargo-audit installed, run `./package.ps1` from the repository root. It checks the locked dependencies, runs tests and produces `dist/Facet.exe`.

[Build and verification guide](docs/BUILD.md) · [Release audit](docs/AUDIT.md) · [Dependency patches](vendor/README.md) · [Third-party notices](assets/notices.txt) · [Privacy](store/PRIVACY.md) · [Store build](store/README.md)
