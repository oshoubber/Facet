# Facet 0.1.0 release audit

The first public release was reviewed on Windows x64. This review covered the application code, importer limits, rendering and idle behavior, Windows integration, dependency graph, distribution files and public documentation. It was a local engineering review on one machine.

## Findings and changes

| Area | Finding | Change and evidence |
| --- | --- | --- |
| Windows accessibility | Loading a model while UI Automation was active could freeze the window. The axis label callback attempted to read the UI context while its write lock was held. | Captured the blocked thread stack, moved the state read outside the callback and moved the native picker to a dedicated apartment thread. The packaged test cancelled, reopened, loaded a GLB and invoked the Top axis. |
| glTF materials | A fixed transparency threshold could punch holes in opaque surfaces and ignored the cutoff on masked materials. | Applied the [glTF alpha modes](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#alpha-coverage) for opaque and masked materials. Verified actual pixels using a reference surface, an opaque surface with low alpha and the same surface with a mask. Blended materials retain an approximate cutoff. |
| Input validation | Incorrect ranges and incomplete faces could reach the decoder. Repeated instances of degenerate geometry could evade a limit based solely on the final vertex count. | Added checked offsets and strides, sparse range validation, attribute count checks and limits on expanded triangle work and primitive visits. Added malformed-input tests. |
| Text imports | Long lines could grow without a per-line limit. A leading UTF-8 byte order mark could hide the first OBJ vertex. | Reused the line buffer, capped lines at 8 MiB and handled the byte order mark. Both cases have regression tests. |
| Render and import overhead | Program uniforms were looked up each frame and neighboring glTF primitives issued separate draws. The welcome mesh recomputed rings for each edge. | Cached shader locations, grouped compatible draws, reused computed rings, packed flat normals once per face and avoided a redundant RGBA image copy. |
| Input and motion | A camera transition could override keyboard zoom. Earlier versions redrew an unchanged view during passive pointer motion. | Keyboard zoom interrupts the transition. Passive movement filters run ahead of GUI dispatch. The release had zero new frames during both pointer tests. |
| Packaging | Compiler source locations in the original executable included local checkout and home directories. | Release builds [remap paths](https://doc.rust-lang.org/rustc/remap-source-paths.html) and check the resulting binary before copying it. Only the portable EXE and its checksum are release assets. |

## Checks completed

- Formatting, Clippy with warnings denied and 20 tests, including all file-type selection masks and a disposable registry round trip.
- Current RustSec advisory check with unmaintained packages denied across all 173 locked dependencies. The notice generator found 134 Windows normal/build packages, 95 distinct notices and zero missing texts. The [patch inventory](../vendor/README.md) describes local replacements.
- Packaged launch from a separate working directory, binary and ASCII STL, OBJ, embedded GLB, external-buffer glTF, malformed input, file picker, native OLE file drop, separate windows, camera controls, surface modes and minimize/restore.
- Source and release-file review for local paths, credentials and accidentally included build or test output. Screenshot files show the viewer and generated examples.

The [measurement report](../qa/RESULTS.md) records the exact binary and environment. The [build guide](BUILD.md) lists commands for reproducing the checks.

## Limits of this review

The tests exercise selected inputs. They cannot establish that every malformed file is safe to open. Very large scenes and image decoding can still use substantial RAM, and the GPU upload runs on the graphics thread. Driver coverage is limited to the adapter in the report. The release is unsigned. Windows may show a reputation prompt. The review did not change the machine's default apps or test a screen reader end to end.
