# Architecture

## Two layers

```
  your program         Scene ── Mesh ── Vertex / Triangle          objects, easy to read and edit
                                │
                                │  every frame
                                ▼
  Renderer (private)   transformed vertices, screen triangles      flat lists, reused between frames
                                │
                                ▼
                       cull → project → clip → fill → [u32] pixels
```

OOP on the outside, data-oriented on the inside.

Modules depend one way: `math` ← `scene` ← `render` ← `app`. (`math` also reads `Camera` to build its matrices, as SGL does.) The renderer only needs a `&mut [u32]` and a size, so it is tested without a window.

## Ownership: why handles

In SGL your script and the scene hold the same cube. In Rust the scene owns it, and `add` returns a `MeshId`: a slot number plus a generation counter. Removing other meshes does not change your id, and an id whose mesh was removed returns `None` even if the slot is reused.

`Rc<RefCell<Mesh>>` or `Cell<T>` would look more like JavaScript, but neither can be shared between threads, and `RefCell` can panic at run time.

## What makes it faster than SGL

| SGL | RustSGL |
| --- | --- |
| Looks up each triangle's vertices with `indexOf` | Indices |
| Allocates new arrays every frame, several times | Buffers reused |
| Two matrix passes (model, then view) | One combined matrix per mesh |
| Every triangle goes through 6 clipping passes | Fully visible ones skip clipping, fully hidden ones are dropped |
| Recomputes edges and depth from scratch per pixel | Adds a constant step |
| One pixel at a time | 8 at a time (`f32x8`) |
| One thread | Horizontal bands shared between threads |

### Filling

Each triangle edge gives a function `a*x + b*y + c` that is positive on the inner side. A pixel is inside when all three are. Moving right by 8 pixels just adds `8*a`, and `wide::f32x8` tests 8 neighbours in one go. Depth is the same kind of function.

### Threads

The image is cut into horizontal bands. Each band is a separate `&mut` slice, so the compiler knows two threads cannot write the same pixel. Threads take bands from a queue until none are left. Starting a thread costs time, so the number used grows with the square root of the amount of drawing; small scenes use one or two.

## Performance

640x480, milliseconds per frame, Intel i7-10700K (8 cores, 16 threads), measured 2026-12-13. SGL ran in the Claude desktop app's built-in Chromium browser, median frame, including its canvas read and write. RustSGL times exclude showing the frame in a window.

| Scene | SGL | RustSGL, 1 thread | RustSGL, threaded |
| --- | --- | --- | --- |
| One cube | 2.5 | 0.16 | 0.13 |
| 500 cubes | 24.6 | 2.0 | 0.70 |
| 20 full-screen layers | 299 | 8.5 | 1.5 |

Measured and **rejected**:

- `-C target-cpu=native` (AVX2) was slower than the default target: 13.3 against 8.7 ms single-threaded on the layers scene.
- Always using all 16 threads made one cube 4 times slower (0.6 ms).

Ideas not yet tried: a thread pool that stays alive between frames, transforming 8 vertices at once, sorting triangles front to back.

## Preparing for lighting and textures

- **Color blending:** give `Triangle` an optional color per corner. A color per vertex would not work: SGL's cube shares 8 corners between faces of different colors.
- **Lighting** needs normals: per face first, per corner later.
- **Textures** need UVs and **perspective-correct** interpolation: interpolate `u/w`, `v/w` and `1/w`, then divide per pixel.
- **Clipping** will have to interpolate these values along with positions.
- Image loading: a small own loader (BMP or PPM) keeps the from-scratch spirit.
