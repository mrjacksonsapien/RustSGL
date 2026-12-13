# Roadmap

Each step ends with something you can see or test.

| # | Step | Done when |
| --- | --- | --- |
| 0 | Install the Rust toolchain, build the current code | The noise window opens |
| 1 | Settle the open decisions below | Answers recorded here |
| 2 | Restructure into a library with `examples/` | Same noise window, new layout |
| 3 | Math: vectors and matrices, with tests | Translate, rotate and project tests pass |
| 4 | Scene API: handles, `Mesh::cube`, camera, `update(dt)` | The demo can build the SGL scene |
| 5 | Scalar pipeline: transform, cull, clip, rasterize with depth | A spinning cube, like SGL |
| 6 | Controls: mouse look, movement, window edge cases | Fly around like the SGL demo |
| 7 | Performance (see [ARCHITECTURE.md](ARCHITECTURE.md)) with a benchmark scene | Frame times recorded before and after |
| 8 | Color blending | Gradient triangle |
| 9 | Lighting | Shaded cube with one directional light |
| 10 | Textures | Textured cube without perspective distortion |

## Open decisions

1. **Coordinate system.** *Recommended:* clean it up: +X right, +Y up, camera looks toward +Z, `camera.position` is the real position, near and far clip exactly. Object names stay as in SGL; some signs differ when porting a scene. *Alternative:* copy SGL exactly, including [its quirks](SGL_REFERENCE.md#quirks-of-the-original), which makes lighting harder to reason about.
2. **Triangle colors.** *Recommended:* three corner colors on the triangle. *Alternatives:* one color per triangle only (no blending), or color on the vertex as now (cube needs 24 vertices).
3. **Object access.** *Recommended:* handles (`MeshId`). *Alternative:* `Rc<RefCell<Mesh>>`, closer to JavaScript but single-threaded.
4. **Threads.** `rayon` (small, well known) or `std::thread::scope` with no dependency. Can wait until step 7.
