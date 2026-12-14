# RustSGL

> **Work in progress.** The engine runs, but features are still being added and the interface may change. See the [roadmap](docs/ROADMAP.md) and [known issues](docs/KNOWN_ISSUES.md).

A Rust port of [SGL](https://github.com/mrjacksonsapien/SGL), a software rasterizer: all 3D math and drawing happen on the CPU, written from scratch, with no graphics library.

It keeps SGL's interface and draws the same picture, much faster, using SIMD instructions and several threads. It also adds lighting and textures, which SGL does not have. Color blending is planned.

```powershell
cargo run --release
```

Click to capture the mouse, Escape to release it. WASD to move, Space and Shift to go up and down.

```rust
let camera = Camera::new(0.1, 10.0, 90.0, Vector3::default(), Vector3::default());
let mut scene = Scene::new(camera);

let cube = scene.add(Cube::new(Vector3::new(0.0, 0.0, 3.0)));
scene.mesh_mut(cube).unwrap().rotation.x = 30.0;
```

## Lighting and textures

Both are optional: a scene that uses neither draws as it does in SGL.

```rust
// +Y is down, so light from above has a positive y.
scene.light = Some(DirectionalLight::new(Vector3::new(0.4, 0.7, 0.6)));

let bricks = Arc::new(Texture::load_bmp("bricks.bmp")?);
scene.add(Cube::textured(Vector3::new(0.0, 0.0, 4.0), bricks));
```

- **Lighting** is one directional light with flat shading: each triangle gets one brightness, and nothing casts a shadow.
- **Textures** are perspective-correct and unfiltered (nearest pixel). Load an uncompressed 24 or 32 bit BMP, or make the image in code with `Texture::from_fn`. For your own meshes, set `mesh.texture` and give each triangle its corners with `Triangle::with_uvs`.

## Examples

Lit cubes, one of them textured (add `-- picture.bmp` to use your own image):

```powershell
cargo run --release --example lighting
```

Pebblefield, a small block sandbox. WASD to walk, Shift to run, Space to jump, left click to break, right click to place, 1-7 to choose the block, V for third person, R for a new world:

```powershell
cargo run --release --example pebblefield
```

## Performance

Unlit, solid-color scenes. Textured triangles fill about 4 to 5 times slower than solid ones.

| Milliseconds per frame at 640x480 | SGL | RustSGL |
| --- | --- | --- |
| One cube | 2.5 | 0.13 |
| 500 cubes | 24.6 | 0.70 |
| 20 full-screen layers | 299 | 1.5 |

Measured on an i7-10700K; details in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#performance).
