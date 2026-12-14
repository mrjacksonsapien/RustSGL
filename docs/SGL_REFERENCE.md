# SGL reference and port mapping

Source: [mrjacksonsapien/SGL](https://github.com/mrjacksonsapien/SGL), commit `7b0786b`.

## Interface

| SGL (JavaScript) | RustSGL |
| --- | --- |
| `new Vector3(x, y, z)`, `Vector2` | `Vector3::new(x, y, z)`, `Vector2` |
| `new Color(r, g, b)`, `Color.RED` | `Color::new(r, g, b)`, `Color::RED` |
| `new Vertex(position)` | `Vertex::new(position)` |
| `new Triangle(v1, v2, v3, color)` | `Triangle::new(i1, i2, i3, color)` (indices into the mesh's vertices) |
| `new Mesh(vertices, triangles, position)` | `Mesh::new(vertices, triangles, position)` |
| `mesh.position`, `.rotation`, `.scale` | same |
| `mesh.act = () => {...}` | `mesh.set_act(\|mesh, delta_time\| ...)` |
| `new Cube(position)` | `Cube::new(position)` |
| `new Camera(canvas, near, far, fov, position, orientation)` | `Camera::new(near, far, fov, position, orientation)` |
| `new Scene(camera)`, `scene.currentCamera` | `Scene::new(camera)`, `scene.current_camera` |
| `scene.add(mesh)` | `scene.add(mesh)`, which returns a `MeshId` |
| `scene.remove(mesh)` | `scene.remove(id)` |
| `mesh` (your own reference) | `scene.mesh_mut(id)` |
| `scene.act()` | `scene.act(delta_time)`, called for you by `SGLContext` |
| `new Renderer(canvas, scene).render()` | `renderer.render(&scene, buffer, width, height)` |
| `Matrix.*`, `SGLMath.*` | `Matrix::*`, `SGLMath::*` |
| Loop and input written by hand in `script.js` | `SGLContext` and the `SGLApp` trait |

The differences come from Rust having one owner per object: the scene owns its meshes, so you hold a `MeshId`, and triangles name vertices by index. The canvas is gone because the window gives the size.

The same script in both:

```js
const cube = new sgl.Cube(new sgl.Vector3(0, 0, 3));
scene.add(cube);
cube.rotation.x += 1;
```

```rust
let cube = scene.add(Cube::new(Vector3::new(0.0, 0.0, 3.0)));
scene.mesh_mut(cube).unwrap().rotation.x += 1.0;
```

## Added beyond SGL

All optional: a scene that uses none of them draws as before.

| RustSGL | What it does |
| --- | --- |
| `scene.light = Some(DirectionalLight::new(direction))` | One brightness per triangle, from the angle to the light. No shadows. |
| `Texture::from_fn`, `Texture::new`, `Texture::load_bmp` | An image, made in code or read from a 24/32 bit BMP |
| `mesh.texture = Some(Arc::new(texture))` | The mesh's image |
| `Triangle::new(..).with_uvs([a, b, c])` | Where the triangle's corners sit on it; replaces the color |
| `Cube::textured(position, texture)` | A cube with the image on every face |
| `scene.background` | Color of the pixels no triangle covers |
| `SGLApp::overlay` | Paint over the finished frame |

With pointer lock on, the click that captures the mouse is not passed to the program.

`cargo run --release --example lighting` shows them.

## Pipeline

| # | Step | SGL function | RustSGL |
| --- | --- | --- | --- |
| 1 | Model matrix | `convertSceneToFlatArrays` | `Renderer::process_mesh` (model and view combined) |
| 2 | View matrix | `applyMatrixToVertices` | same |
| 3 | Back-face culling | `cull` | `faces_camera` |
| | Lighting (optional) | none | `brightness` |
| 4 | Projection | `applyMatrixToVertices` | `process_mesh` |
| 5 | Clipping | `clip` | `clip::clip`, only for triangles that cross a plane |
| 6 | Divide by w | `applyPerspectiveDivisionToClipVertices` | `to_screen` |
| 7 | To pixels | `mapNdcVerticesToScreenCoordinates` | `to_screen` |
| 8 | Fill with depth test | `renderTriangles` | `ScreenTriangle::draw` |

## Conventions kept from SGL

- Row vectors: `v' = v * M`, translation in the last row, order `scale * rotation * translation`.
- Angles in degrees; rotation is `yaw * pitch * roll`.
- The camera looks toward **+Z**. **+X** shows on the **left** and **+Y** points **down**.
- `camera.position` is **added** to the world, so it is the negated location of the eye. `position.y += 1` moves the view "up" on screen.
- Pixels are sampled at their top-left corner, and both windings are filled.

## Deliberately different

- **Near plane.** SGL clips at about half of `near`, because its projection uses depth 0 to 1 and its clipper -1 to 1. RustSGL clips exactly at `near`.
- **Clipping** keeps the winding order.
- `Mesh::new` rejects out-of-range indices.

## Checked against the original

Both engines rendered the same scenes at 640x480 and the pixels were compared (2026-12-13):

| Scene | Pixels that differ |
| --- | --- |
| Demo cube | 0 |
| 60 rotated and scaled cubes | 0.06% |
| Same, with a moved and rotated camera | 0.03% |

The remaining differences are single pixels on edges.
