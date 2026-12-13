# Known issues

Found by reading the code on 2026-12-13, at commit `93db57e`. Nothing was compiled or run. The transpose was also reproduced numerically with the same formulas in Python. Remove entries as they are fixed.

## Wrong results once the math is used

| Where | Problem | Fix |
| --- | --- | --- |
| `math.rs:140-156` | The vertex transform is **transposed** (computes `M * v`; the matrices are built for `v * M`). Translating (1,1,1) by (5,6,7) gives (1,1,1) with `w = 19` instead of (6,7,8) | Load the matrix **rows** `m[0..4]`, `m[4..8]`, … instead of columns |
| `math.rs:5,154` | Vertex chunks are 7 floats but 4 are copied into them: `copy_from_slice` panics on the length mismatch | Copy into `vertex[..4]`, or drop the interleaved layout |
| `math.rs:117-126` | Aspect ratio divides both X and Y. SGL divides only X | Only the first diagonal entry uses it |
| `types.rs:82` | A new mesh has scale (0,0,0), so it collapses to a point | Default (1,1,1) |

## Crashes and window behaviour

| Where | Problem | Fix |
| --- | --- | --- |
| `sgl.rs:170-195` | Width or height 0 (minimizing on Windows) panics on `unwrap` | Skip the frame |
| `sgl.rs:165-184` | The surface is only resized on `Resized`; drawing relies on that event arriving first | Resize before getting the buffer |
| `sgl.rs:139-150` | `MouseMotion` reports the cursor **position** as `dx`/`dy` | Use `DeviceEvent::MouseMotion`, and grab the cursor for a camera |
| `sgl.rs:72-83` | Controller events are declared but never sent (`winit` has no gamepad support) | Later: `gilrs`, or remove |

## Missing to be usable

- `Scene` has no `add`, `remove` or camera access, so `main.rs` cannot build anything.
- `Cube` is private and has no data.
- `update` gets no frame time.
- `Color` cannot be copied straight into the pixel buffer: `softbuffer` expects `0x00RRGGBB`, so pack it explicitly (`r << 16 | g << 8 | b`).
- No tests.
