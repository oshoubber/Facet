# Local inspection preview

This is a test build of the current branch. The public version, Store listing, regular installation, shortcuts and default applications were left alone.

## Try it

Run the portable Facet.exe from dist/Inspection. The sample flanged sleeve has a through bore. Press S and choose X to open it. Press M to restore the full model and measure. Switching back to Section clears the pair and restores the previous plane. Test a Z section on the 20 × 30 × 40 mm box, which should read 20.00 mm. Drag the thumb or edit the offset directly. Escape cancels a pending pick, then exits the tool. A hollow marker indicates an obscured point or a pending visibility check while moving. The reported length is the straight-line distance between the two picks. With Snap enabled, approach a rim or corner to see the feature and proposed point. Drag a solid marker or its letter to adjust the endpoint. Drag elsewhere to orbit. Disable Snap to pick freely.

### Viewer layout and unit preference

- Checked the measurement prompts, a completed diameter and the perspective cube at 125% scaling. Snap and Clear occupy a separate row. The panel width adjusts between 144 and 184 logical pixels.
- Changed an open STL to inches and confirmed the unit on its dimensions, diameter and section offset after reopening. Selected Model units and confirmed that the 3MF sample retained millimeters. Used isolated local data for the settings test.
- 50 portable tests and 43 Store configuration tests passed. Two integration tests were skipped. Strict Clippy and formatting passed. This portable build is 9,989,120 bytes.

### Earlier diameter and unit checks

- Open Settings → Units. The default for STL and other unitless formats is millimeters. This preference persists across launches and labels the coordinates without scaling them. The model dimensions, current measurement and section offset use the same label. 3MF and glTF retain their existing import units.
- With Snap on, pick a circular edge and click the green target opposite A. Tested the sample sleeve set to mm with a 14.00 mm bore and a 20.00 mm upper rim. The same upper rim read 20.00 mm in the angled view. Tested switching both ways and dismissing the units panel during a measurement. Checked both tools at minimum window size.
- Only closed smooth planar rims with consistent radii qualify. Both points need to be visible and separated on screen. Diameter is a through-center measurement on the triangle mesh, so coarse faceting can affect the reading.
- 49 portable and 42 Store configuration tests passed, two portable integration tests skipped. Strict Clippy and formatting passed. The portable viewer grew by 23 KiB to 9,978,880 bytes. No dependency changes.

### Earlier checks on the portable preview

- Near-corner picks on the front of the sample box measured 20.00 mm with Snap enabled and 19.17 mm with Snap disabled. Tested dragging both a point and a letter, moving off the part, orbiting and highlighting the sleeve's inner and outer rims. The separate thumbnail host closed with X, Escape and Alt+F4. No changes to the earlier Store package.
- The feature worker runs on first use of Measure with Snap enabled. It matches shared edges, skips coplanar seams, and groups connected segments turning under 25 degrees. The guides use the actual triangles, so a faceted circle remains faceted. Visible runs are rebuilt from depth once per settled view. Above 300,000 triangles, 50,000 feature edges or the view's depth and processing limits, the preview falls back to surface picks.
- 46 portable tests passed with two integration tests skipped. 39 Store configuration tests and three thumbnail tests passed. Strict Clippy and formatting passed. Isolated input tests sent 1,000 moves each across a face, within a fixed corner and inside a painted endpoint with no extra wakeups. Live mouse movement interfered with the desktop hover profile, so those tests only establish input filtering for the new controls.
- Portable executable grew from 9,867,264 to 9,955,328 bytes including draggable markers and snapping. The lockfile and dependencies are unchanged.

### Verification

- Portable and Store feature sets passed formatting and strict Clippy. 42 portable tests including live feed and isolated HKCU checks, 33 Store tests and three separate thumbnail tests passed. No new crate versions were introduced. Checked locked package versions directly against RustSec advisory-db at bc59f0e1a3b483937cc168f612e1fee83e0216ec because cargo-audit was unavailable.
- Ran the viewer, pointer and performance harnesses on Windows at 125% scale with hardware OpenGL 3.3 on an RTX 5090 and 3440 × 1440, 240 Hz display. The 1,048,576-triangle binary STL loaded once per run. The existing viewer averaged 239.9 rotation updates/s versus 240.0 for the preview. Median intervals were 4.168 and 4.165 ms, p95 4.448 and 4.391 ms. Both runs recorded zero idle frames and idle GPU samples of zero. The preview also submitted zero frames during four seconds of passive cursor movement. Idle working sets were 173.3 and 213 MiB, and rotation CPU samples were 2.17% and 5.5% of a core respectively. These are individual runs. Repeat before making performance or memory claims.
- Checked compact and regular layouts, a hollow STL, a flat sheet, a disconnected 3MF, the box midpoint, flip and measurement clearing, camera changes, opaque versus masked glTF, GLB meters, STL units, 3MF millimeters, successful reload and failed reload using an isolated copy. Reopened the extracted Store executable and inspected the sleeve with both tools. A physical slider drag on a diagnostic build changed the vase cut from 66.50 to 22.93 units with one upload. A deterministic UI test covers offset preservation, camera isolation, endpoints, reset and invalidation. Synthetic Windows drags were unreliable when the cursor was outside the window. The final real-pointer retry stopped at the cursor guard. Pixel mapping at 100%, 125% and 150% was checked in math tests. Only 125% was tested on the live desktop.
- Preview.exe exercised the separate thumbnail DLL with 200 successful requests across binary and ASCII STL and checked unload eligibility and malformed input. The renderer also handled 100 varied triangles on four concurrent workers. This does not measure an Explorer folder or prove absence of resource leaks.
- The normal Store package passed SDK pack/unpack and hash checks. A [separate package experiment](../thumbnail/README.md) with a disposable identity, STL-only handler and COM surrogate passed SDK packaging, test signing and readback. No shell registration or install was performed. Test in a disposable VM before considering distribution. Remaining checks include cache refresh, coexistence, installation, upgrade, removal, resource soak testing and real browsing at multiple icon sizes. The preview host is only for testing.
