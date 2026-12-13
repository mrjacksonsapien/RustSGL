# RustSGL

A Rust port of [SGL](https://github.com/mrjacksonsapien/SGL), a software rasterizer: all 3D math and drawing happen on the CPU, written from scratch, with no graphics library.

It keeps SGL's interface and draws the same picture, much faster, using SIMD instructions and several threads. Color blending, lighting and textures are planned.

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

| Milliseconds per frame at 640x480 | SGL | RustSGL |
| --- | --- | --- |
| One cube | 2.5 | 0.13 |
| 500 cubes | 24.6 | 0.70 |
| 20 full-screen layers | 299 | 1.5 |

Measured on an i7-10700K; details in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#performance).
