# SGL reference and port mapping

Source: [mrjacksonsapien/SGL](https://github.com/mrjacksonsapien/SGL), commit `7b0786b`. Engine in `sgl.js`, demo in `script.js`.

## Public objects

| SGL (JavaScript) | RustSGL today | Gap |
| --- | --- | --- |
| `Vector3(x, y, z)` | `Vector3` | Carries a hidden `_w`; no operators yet |
| `Vector2(x, y)` | none | Needed for texture coordinates |
| `Color(r, g, b)`, `Color.RED` | `Color`, `RED`, `GREEN`, `BLUE` | None |
| `Vertex(position)` | `Vertex { position, color }` | Color moved from triangle to vertex (see below) |
| `Triangle(v1, v2, v3, color)` | `Triangle { indices }` | No color; refers to vertices by index |
| `Mesh(vertices, triangles, position)` | `Mesh::new(vertices, triangles)` | No position argument; default scale is wrong |
| `mesh.rotation`, `.scale`, `.position` | `mesh.transform.*` | Nested in `Transform` |
| `mesh.act` | none | Per-object behaviour |
| `Cube(position)` | private, empty `Cube` | Not done |
| `Camera(canvas, near, far, fov, position, orientation)` | `Camera { near, far, fov, transform }` | No constructor |
| `Scene(camera)`, `add`, `remove`, `act` | `Scene::new()` | No camera argument, no methods |
| `Renderer(canvas, scene).render()` | `Renderer::render` | Draws noise |
| `SGLMath.cot`, `Matrix.*` | `math.rs` | Ported, with bugs |

Window creation, the main loop and input are done by hand in `script.js`. In RustSGL the library does it (`SGLContext`, `SGLApp`). That is an addition, not a port.

### Why color matters

SGL's cube has 8 vertices shared by 6 faces, and each face has its own color. That works because the color sits on the **triangle**. With one color per **vertex**, a shared corner can only have one color, so the cube would need 24 vertices. See [ARCHITECTURE.md](ARCHITECTURE.md) for the proposal.

## Render pipeline (`Renderer.render`)

| # | Step | SGL function | Space after the step |
| --- | --- | --- | --- |
| 1 | Flatten meshes into two arrays, apply each mesh's model matrix | `convertSceneToFlatArrays` | world |
| 2 | Apply view matrix | `applyMatrixToVertices` | view |
| 3 | Drop triangles facing away | `cull` | view |
| 4 | Apply projection matrix | `applyMatrixToVertices` | clip |
| 5 | Cut triangles against 6 planes | `clip` | clip |
| 6 | Divide x, y, z by w | `applyPerspectiveDivisionToClipVertices` | NDC (-1 to 1 cube) |
| 7 | Convert to pixels | `mapNdcVerticesToScreenCoordinates` | screen |
| 8 | Fill triangles with a depth test | `renderTriangles` | pixels |

Keep this order in the port. It is the textbook pipeline and it is correct in structure.

Data layout in SGL: a triangle is 6 floats (3 vertex offsets, then r, g, b) and a vertex is 4 floats (x, y, z, w). The Rust constants say 3 and 7.

## Math conventions

- Matrices are 16 numbers, row by row.
- Vectors are **row vectors**, on the left: `v' = v * M`. Translation sits in the last row. Order of application reads left to right: `scale * rotation * translation`.
- Angles are in degrees.
- Rotation: `yaw * pitch * roll`.

## Quirks of the original

These are behaviours to decide about, not to copy blindly.

1. **Screen axes are turned around.** The camera looks toward +Z, but +X appears on the **left** and +Y points **down**. A point at (+1, +1, 3) lands in the bottom-left of the screen.
2. **`camera.position` is the negated position.** The view matrix adds it to every vertex instead of subtracting it. Together with quirk 1 the controls *feel* right, but `position.y += 1` moves the camera toward negative world Y.
3. **The near plane is at about half of `near`.** The projection maps `near..far` to depth `0..1`, while the clipper assumes `-1..1`. With `near = 0.1`, geometry is kept down to about 0.05.
4. **Winding is not preserved by the clipper**, so the rasterizer accepts both windings.
5. **Rasterizer:** samples at pixel corners, has no shared-edge (top-left) rule, and does not clamp its loops to the screen (it relies on clipping).
6. **Cost:** `vertices.indexOf` while flattening grows with vertices × triangles. The port already avoids this by using indices.
