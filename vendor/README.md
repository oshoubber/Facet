# Windows dependency notes

The application targets x86_64-pc-windows-msvc. All overrides are local, pinned by Cargo.toml and Cargo.lock. These packages are private to this build.

## Windowing and accessibility

* [winit 0.30.13](https://github.com/rust-windowing/winit/tree/v0.30.13), crates.io archive SHA-256 `a6755fa58a9f8350bd1e472d4c3fcc25f824ec358933bba33306d0b63df5978d`, Apache 2.0. The manifest selects Windows and raw-window-handle 0.6. Unused platforms would still resolve discontinued dependencies through android-activity and calloop. The Windows event loop skips startup registration for raw keyboard and mouse events. Facet uses normal window events, and duplicate raw input can wake eframe for every passive mouse movement. The window also clears the last cursor position on WM_MOUSELEAVE so re-entry at the same pixel is delivered.
* [AccessKit winit adapter 0.34.3](accesskit_winit/README.md) keeps Windows UI Automation and excludes the unused Unix D-Bus dependency graph.

On an upgrade, compare the Windows sources against the pinned archive, review dependency features, and check if the platform patches can be dropped. Reapply the input changes only if the framework still registers raw input for this app and fails the passive motion tests. Test new and existing windows, re-entry, wheel and drag, keyboard and UI Automation, window resizing and drag and drop. Run the release checks in the [build guide](../README.md).

## Standard library replacements

The following small local implementations cover the APIs reached by this locked dependency graph. Their Cargo names and versions match the corresponding dependency requirements. They contain original compatibility code using Rust's standard library. They are intentionally limited to this project.

| Directory | Dependency requirement | Local implementation |
| --- | --- | --- |
| std-maps | nohash-hasher 0.2.0 in egui and epaint 0.38.0 | Standard HashMap and HashSet, marker trait for existing ID implementations |
| std-lazy | lazy_static 1.5.1 in gltf 1.4.1 | Private static LazyLock values |
| std-cfg | cfg-if 1.0.5 in the Windows graph | Delegate conditional branches to core::cfg_select! |

These replacements avoid depending on archived implementations. At every update run `cargo tree --locked --target all -i NAME` for each patched crate, check newly reached macro forms and type requirements, and remove patches whose consumers have migrated. Check release rendering, GLB material defaults, hover/tool transitions and startup time. Run the complete lockfile audit, refresh notices and inspect changes to licenses and provenance before distribution.
