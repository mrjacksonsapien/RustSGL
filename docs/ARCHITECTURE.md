# Architecture

Status: **proposal**. Nothing here is implemented yet.

## Verdict on the current direction

The base idea is right: `Vertex`, `Triangle`, `Mesh` objects for the user, triangles holding indices, a hand-written pipeline. Two planned steps (the TODOs in `types.rs`) would take it the wrong way:

| TODO | Problem | Instead |
| --- | --- | --- |
| Use `Cell<T>` to imitate JavaScript's shared objects | `Cell` spreads through every field and is not `Sync`, which blocks multithreaded rendering. `Rc<RefCell<_>>` has the same threading problem and can panic at run time | The scene owns the meshes; the user keeps a small **handle** |
| Turn `Scene`'s meshes into flat buffers | The user's objects would disappear, and editing one cube would mean editing ranges in big arrays | Keep objects in `Scene`; let the **renderer** flatten them every frame |

SGL already does the second one: it keeps objects in the scene and flattens them at the start of `render()`.

## Two layers

```
  your program            Scene ── Mesh ── Vertex / Triangle / Transform      objects, easy to read and edit
                                   │
                                   │  once per frame: copy and transform
                                   ▼
  renderer (private)      xs[] ys[] zs[] ws[]   +   triangle list             flat arrays, made for speed
                                   │
                                   ▼
                          cull → project → clip → rasterize → [u32] pixels
```

OOP on the outside, data-oriented on the inside. Neither has to compromise for the other.

## Objects and handles

In SGL, `const cube = new Cube(...)` and `scene.add(cube)` leave two references to one object. Rust wants one owner. So `add` moves the mesh into the scene and returns a `MeshId`, a small copyable ticket:

```rust
let cube = scene.add(Mesh::cube(Vector3::new(0.0, 0.0, 3.0)));

// later, every frame
scene.mesh_mut(cube).transform.rotation.x += 100.0 * dt;
```

The ids must stay valid when other meshes are removed, so a plain `Vec` index is not enough. Use slots with a generation counter: a removed slot can be reused, and an old id for it is detected as stale.

### Behaviour and inheritance

- `class Cube extends Mesh` becomes a constructor: `Mesh::cube(position)`. Rust has no inheritance, and a cube is just a mesh with particular data.
- `mesh.act` becomes code in your app's `update`, using handles. Per-mesh callbacks can be added later if this gets tedious.
- `SGLApp::update` should receive the frame time: `update(&mut self, scene, dt)`.

## Color, and later textures

Store per-corner data on the **triangle**:

```rust
pub struct Vertex   { pub position: Vector3 }
pub struct Triangle { pub indices: [usize; 3], pub colors: [Color; 3] /* later: uvs */ }

Triangle::new(0, 1, 2, BLUE);                      // flat color, like SGL
Triangle::gradient([0, 1, 2], [RED, GREEN, BLUE]); // color blending
```

This keeps SGL's one-color-per-face style with 8 shared cube vertices, and allows blending and texture coordinates, which differ per face at a shared corner.

## Proposed layout

```
src/
  lib.rs              public exports (the engine becomes a library)
  math/               vector.rs, matrix.rs
  scene/              color.rs, mesh.rs, camera.rs, scene.rs, primitives.rs
  render/             pipeline.rs, clip.rs, raster.rs, framebuffer.rs
  app/                window.rs, input.rs
examples/
  spinning_cube.rs    port of script.js
```

Dependencies point one way: `math` ← `scene` ← `render` ← `app`. The renderer takes a `&mut [u32]` and a size, so it can be tested without opening a window. `framebuffer.rs` holds the pixel, depth and vertex arrays, reused between frames to avoid allocating.

This also removes the `sgl::sgl` double name.

## Performance plan

Do these in order, and measure before and after each one.

1. **Correct scalar pipeline.** It is the reference for checking faster versions.
2. **Build settings.** Release with `lto` and `codegen-units = 1`. Consider `-C target-cpu=native` for your own machine: `wide` picks instructions at compile time, and the default x86-64 target stops at SSE2, so AVX2 is unused. Such a binary may not run on older CPUs.
3. **Rasterizer.** Step the edge functions incrementally, then test 8 pixels at once (`f32x8`). In fill-heavy scenes most time is spent here.
4. **Vertex transform on flat arrays.** Today `f32x4` holds the x, y, z, w of *one* vertex. Holding the x of *eight* vertices scales with the register width.
5. **Threads.** Split the screen into tiles and rasterize them in parallel. This is likely a larger gain than SIMD, roughly following the core count.

## Room for lighting and textures

- **Lighting** needs normals: per face first (computed from the positions), per corner later for smooth shading.
- **Textures** need UVs and **perspective-correct** interpolation: interpolate `u/w`, `v/w` and `1/w`, then divide per pixel. Design the rasterizer to carry attributes from the start.
- **Clipping** must interpolate every attribute, not only the position, and should keep the winding order.
- Image loading: a small own loader (BMP or PPM) keeps the from-scratch spirit.
