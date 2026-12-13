# Facet 0.1.0 performance report

**1,048,576 triangles · 240 updates/s during rotation · 0 new frames during passive pointer movement**

The [portable Windows executable](https://github.com/oshoubber/Facet/releases/download/v0.1.0/Facet.exe) was 8,298,496 bytes (7.91 MiB). Its SHA-256 was `a6e3a0bd6fea9f2bd2ff54907a3d64bf8c4d32eb515ee560dfeecb88e20d4590`. The executable was the only file in its test folder and launched from a separate working directory.

## Test conditions

- Windows x64 desktop at 3440 × 1440, 240 Hz and 125% scaling. The application window was 1400 × 943 physical pixels.
- NVIDIA GeForce RTX 5090. Facet reported hardware OpenGL 3.3.0 and driver 621.47.
- Generated binary STL spiral vase with 1,048,576 triangles, 52,428,884 bytes. The file was already in the OS cache.
- Two runs of [measure.ps1](measure.ps1) on the identical release executable. The [build guide](../docs/BUILD.md) lists the commands.

## Two release runs

| Measurement | Run 1 | Run 2 |
| --- | ---: | ---: |
| Import start to GPU upload calls returning | 169.67 ms | 167.09 ms |
| Application updates per second during rotation | 240.0 | 240.0 |
| Median interval | 4.167 ms | 4.164 ms |
| 95th percentile interval | 4.342 ms | 4.339 ms |
| Measured intervals | 838 | 838 |
| Rotation GPU 3D engine | 8.46–8.53% | 8.56–8.64% |
| Rotation working set | 163.2 MiB | 161.6 MiB |
| Idle working set | 162.2 MiB | 162.3 MiB |
| Idle application frames during sampling | 0 | 0 |
| Idle process CPU / 3D engine | 0% / 0% | 0% / 0% |

Timings come from the optional application profile mode. The import timer begins near process entry and stops when the upload calls return. Display presentation and completion of asynchronous GPU work are outside that interval. Update intervals exclude the first and last few rotation frames. Windows per-process counters supplied three 3D engine samples for each phase. The CPU timer reported 0% and 6.68% of one core during the two short rotation samples, so the active CPU estimate is inconclusive.

## Mouse movement regression

The initial viewer could keep drawing the entire scene when only the pointer changed. [pointer.ps1](pointer.ps1) posts client mouse movements across an unchanging area for 5.1 seconds and counts application frames in the middle four seconds.

| View | New frames in four seconds | Process GPU 3D samples |
| --- | ---: | --- |
| Original model view | 771 | 5.62%, 5.73%, 5.70% |
| Release model view, 327 movements | 0 | 0%, 0%, 0% |
| Release welcome view, 328 movements | 0 | 0%, 0%, 0% |

An additional real-pointer check during development covered movement within a control and crossing its boundaries. Hover transitions reused the cached viewport and stopped after settling. The performance tests measure one system and one fixture. They do not measure physical sound, power consumption or other viewers.

## Windows checks

The final build opened a textured GLB through the native picker after cancellation and reopening. A Windows UI Automation client activated the Top axis. Two copy-only OLE drops loaded the sample vase. Separate windows loaded different models. A minimized rotating view registered 0 ms of process CPU time during a 1.5-second sample, with a 3.07-second gap between rotation updates across minimize and restore.

All four composited corners passed against light and dark backgrounds on startup, after resizing and on restore at 125% scaling. All eight resize hit targets, caption maximize, minimize, restore and close passed. Other display scales, live dragging in every direction, Snap layouts, taskbar-click restore and end-to-end screen reader use remain unverified. File associations were tested in an isolated registry subtree.

[Release audit](../docs/AUDIT.md) · [Design decisions](../docs/DESIGN.md) · [Back to Facet](../README.md)
