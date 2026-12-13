# Facet 0.1.0 verification

The packaged x64 Windows executable was 8,274,432 bytes. Its SHA-256 was `89C3A9E56DB47B7E7E6A0A205C4641B8B5D31A931FF64240F79892CD1C33A965`. The test ran with the executable alone in dist and a separate working directory.

## Performance

Windows desktop at 3440 × 1440, 240 Hz, 125% scaling. Facet window 1400 × 943 physical pixels. The application reported an NVIDIA GeForce RTX 5090 using hardware OpenGL 3.3.0, driver 621.47. The local binary STL fixture contained 1,048,576 triangles, 52,428,884 bytes. Use the [build guide](../README.md) for commands.

| Test | Observations |
| --- | --- |
| Open from file argument | 204.54 ms from import job start near process entry through return from the GPU upload calls. The OS file cache was warm. This excludes display presentation. |
| Idle, loaded model | Zero frame updates during the counter sample, 0% CPU and 0% per-process 3D engine time, 164.3 MiB working set. |
| Auto-rotation | 239.4 application updates/s over 870 intervals. Median 4.165 ms, p95 4.495 ms. About 18% of one CPU core, 8.2–8.3% GPU 3D, 161.4 MiB working set. |
| Passive mouse motion before the fix | 771 application frames in four seconds over the test model. The three process 3D engine readings were 5.62%, 5.73% and 5.70%. |
| Passive mouse motion after the fix | 333 client mouse moves over 5.1 seconds in each view. Zero application frames during the middle four seconds on both welcome and loaded views. All six 3D engine samples were 0%. Movement used 0.31% of one core in each run. |

Frame times come from the app's optional profile mode. GPU utilization comes from Windows per-process 3D engine counters. These measurements cover one PC, one fixture and one window size. They do not measure physical sound, power draw, panel presentation or other viewers.

## Interaction checks

Actual pointer sweeps over the viewport and within a settled control stayed idle. Hovering and leaving Grid and Open model produced finite transitions with cached frames. The loaded model paused auto-rotation while minimized and resumed on restore. Two concurrent windows loaded different files.

The native picker opened a textured GLB. Argument-based tests opened binary and ASCII STL, OBJ, GLB and glTF with an external buffer. Checks covered errors, orbit, pan, zoom, axis views, surface modes, projection, the file selection panel and Windows UI Automation. Registration tests used all 16 selection masks and a disposable HKCU subtree. Windows defaults were left unchanged.

At 125% scaling, all four composited window corners passed light and dark background checks on startup, after resize and after restore. All eight edge and corner hit tests, caption maximize, minimize, restore and close passed. Live drags were interrupted before testing all directions. Other DPI settings, Windows Snap, taskbar-click restore and screen reader output remain unverified.

The drag-and-drop check stopped when the pointer was in use. The OLE drop path still needs a live check.
