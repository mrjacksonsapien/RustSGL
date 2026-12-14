//! The pipeline, in the same order as SGL: model and view transform, back-face
//! culling, projection, clipping, pixel coordinates, then filling.
//! Lighting is worked out per triangle, right after culling.

mod clip;
mod raster;

use std::sync::{Arc, Mutex};
use std::thread;

use crate::math::{Matrix, Vector3, transform};
use crate::scene::{DirectionalLight, Mesh, Scene};
use crate::texture::{FULL_LIGHT, Texture, shade};
use raster::{Paint, ScreenTriangle, Textured};

/// Work, in pixels, used to decide how many threads to start.
const WORK_PER_THREAD_SQUARED: usize = 20_000;
/// The fixed cost of one triangle, counted as pixels.
const TRIANGLE_COST: usize = 256;
/// Several bands per thread, so a thread with an easy band picks up another.
const BANDS_PER_THREAD: usize = 4;

/// Turns a [`Scene`] into pixels. Keep one and reuse it: it holds its working
/// memory between frames.
pub struct Renderer {
    threads: usize,
    depth: Vec<f32>,
    view: Vec<[f32; 4]>,
    projected: Vec<[f32; 4]>,
    triangles: Vec<ScreenTriangle>,
    textured: Vec<Textured>,
    textures: Vec<Arc<Texture>>,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    pub fn new() -> Self {
        let threads = thread::available_parallelism().map_or(1, |n| n.get());
        Self::with_threads(threads)
    }

    pub fn with_threads(threads: usize) -> Self {
        Self {
            threads: threads.max(1),
            depth: Vec::new(),
            view: Vec::new(),
            projected: Vec::new(),
            triangles: Vec::new(),
            textured: Vec::new(),
            textures: Vec::new(),
        }
    }

    /// Draws the scene into `buffer`, one `0x00RRGGBB` value per pixel, row by row.
    ///
    /// # Panics
    /// If `buffer` does not hold exactly `width * height` pixels.
    pub fn render(&mut self, scene: &Scene, buffer: &mut [u32], width: usize, height: usize) {
        assert_eq!(buffer.len(), width * height, "buffer size");
        if width == 0 || height == 0 {
            return;
        }

        let camera = &scene.current_camera;
        let view = Matrix::create_view_matrix(camera);
        let projection = Matrix::create_projection_matrix(camera, width as f32 / height as f32);

        // The light is turned like the world is, so that it can be compared
        // with triangles in view space. A `w` of 0 ignores the camera position.
        let light = scene.light.map(|mut light| {
            let d = light.direction;
            let [x, y, z, _] = view.multiply_matrix_with_vertex([d.x, d.y, d.z, 0.0]);
            light.direction = Vector3::new(x, y, z);
            light
        });

        self.triangles.clear();
        self.textured.clear();
        self.textures.clear();
        for mesh in scene.meshes() {
            self.process_mesh(mesh, view, &projection, light, width, height);
        }

        self.depth.resize(width * height, f32::INFINITY);
        self.fill(buffer, width, height, scene.background.to_u32());
    }

    /// Everything up to pixel coordinates, for one mesh.
    fn process_mesh(
        &mut self,
        mesh: &Mesh,
        view: Matrix,
        projection: &Matrix,
        light: Option<DirectionalLight>,
        width: usize,
        height: usize,
    ) {
        // One combined matrix takes a vertex from local to view space.
        let model_view =
            Matrix::create_transformation_matrix(mesh.position, mesh.rotation, mesh.scale) * view;
        let model_view = model_view.rows();
        let projection = projection.rows();

        // Each shared vertex is transformed once.
        self.view.clear();
        self.view.extend(mesh.vertices.iter().map(|v| {
            let p = v.position;
            transform(&model_view, [p.x, p.y, p.z, 1.0])
        }));
        self.projected.clear();
        self.projected
            .extend(self.view.iter().map(|&v| transform(&projection, v)));

        let texture = mesh.texture.as_ref().map(|texture| {
            self.textures.push(texture.clone()); // Copies the handle, not the image.
            self.textures.len() as u32 - 1
        });

        for triangle in &mesh.triangles {
            let [i, j, k] = triangle.indices;
            // `Mesh`'s fields are public, so an index can have been made invalid.
            if i.max(j).max(k) >= self.view.len() {
                continue;
            }
            let normal = face_normal(self.view[i], self.view[j], self.view[k]);
            if !faces_camera(normal, self.view[i]) {
                continue;
            }

            let corners = [self.projected[i], self.projected[j], self.projected[k]];
            let codes = corners.map(|c| clip::outcode(&c));
            if codes[0] & codes[1] & codes[2] != 0 {
                continue; // All three are beyond the same plane.
            }
            let crossed = codes[0] | codes[1] | codes[2];
            let level = light.map_or(FULL_LIGHT, |light| brightness(&light, normal));

            match (texture, triangle.uvs) {
                (Some(texture), Some(uvs)) => {
                    let corners: [[f32; 6]; 3] = std::array::from_fn(|n| {
                        let [x, y, z, w] = corners[n];
                        [x, y, z, w, uvs[n].x, uvs[n].y]
                    });
                    let [a, b, c] = uvs;
                    let uv_min = [a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y)];
                    let uv_max = [a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y)];
                    let uv_max = uv_max.map(f32::next_down);
                    for_each_visible(corners, crossed, |corners| {
                        let screen = corners.map(|c| to_screen(&c, width, height));
                        let paint = Paint::Textured(self.textured.len() as u32);
                        let Some(t) = ScreenTriangle::new(screen, paint, width, height) else {
                            return;
                        };
                        let inverse_w = corners.map(|c| 1.0 / c[3]);
                        let over_w = |n: usize| {
                            t.plane(std::array::from_fn(|k| corners[k][n] * inverse_w[k]))
                        };
                        self.textured.push(Textured {
                            planes: [t.plane(inverse_w), over_w(4), over_w(5)],
                            uv_min,
                            uv_max,
                            texture,
                            light: level,
                        });
                        self.triangles.push(t);
                    });
                }
                _ => {
                    let paint = Paint::Solid(shade(triangle.color.to_u32(), level));
                    for_each_visible(corners, crossed, |corners| {
                        let screen = corners.map(|c| to_screen(&c, width, height));
                        self.triangles
                            .extend(ScreenTriangle::new(screen, paint, width, height));
                    });
                }
            }
        }
    }

    /// Clears the image and fills the triangles, in horizontal bands shared
    /// between threads. Bands never overlap, so threads need no locking per pixel.
    fn fill(&mut self, buffer: &mut [u32], width: usize, height: usize, background: u32) {
        let triangles = &self.triangles;
        let (textured, textures) = (&self.textured, &self.textures);
        // Each extra thread costs about as much to start as drawing thousands of
        // pixels, so the best count grows with the square root of the work.
        // The constants were tuned with `examples/benchmark.rs`.
        let work: usize = triangles
            .iter()
            .map(|t| t.bounds_area() + TRIANGLE_COST)
            .sum();
        let threads = (work / WORK_PER_THREAD_SQUARED)
            .isqrt()
            .clamp(1, self.threads);
        let band_rows = height.div_ceil(threads * BANDS_PER_THREAD).max(1);

        let draw_band = |index: usize, color: &mut [u32], depth: &mut [f32]| {
            color.fill(background);
            depth.fill(f32::INFINITY);
            let first_row = index * band_rows;
            let end_row = first_row + depth.len() / width;
            for t in triangles {
                if t.min_y < end_row && t.max_y > first_row {
                    t.draw(color, depth, width, first_row, textured, textures);
                }
            }
        };

        let bands = buffer
            .chunks_mut(band_rows * width)
            .zip(self.depth.chunks_mut(band_rows * width))
            .enumerate();

        if threads == 1 {
            for (index, (color, depth)) in bands {
                draw_band(index, color, depth);
            }
            return;
        }

        let queue = Mutex::new(bands);
        let worker = || loop {
            // The lock is released at the end of this statement, before drawing.
            let next = queue.lock().unwrap().next();
            let Some((index, (color, depth))) = next else {
                break;
            };
            draw_band(index, color, depth);
        };
        thread::scope(|scope| {
            for _ in 1..threads {
                scope.spawn(worker);
            }
            worker();
        });
    }
}

/// Splits a triangle into the triangles that are inside the view. `crossed`
/// names the planes it sticks out of.
fn for_each_visible<const N: usize>(
    corners: [[f32; N]; 3],
    crossed: u8,
    mut emit: impl FnMut([[f32; N]; 3]),
) {
    if crossed == 0 {
        emit(corners); // Fully visible, the common case.
    } else {
        let polygon = clip::clip(corners, crossed);
        for n in 2..polygon.len {
            emit([
                polygon.corners[0],
                polygon.corners[n - 1],
                polygon.corners[n],
            ]);
        }
    }
}

/// The direction the triangle faces, given by its corner order (view space).
fn face_normal(a: [f32; 4], b: [f32; 4], c: [f32; 4]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

/// SGL's back-face test: the normal must point toward the camera (which sits at
/// the origin). `corner` is any corner of the triangle.
fn faces_camera(normal: [f32; 3], corner: [f32; 4]) -> bool {
    normal[0] * corner[0] + normal[1] * corner[1] + normal[2] * corner[2] < 0.0
}

/// How bright a triangle is, 0 to [`FULL_LIGHT`]. `light.direction` must be in
/// view space, like `normal`.
fn brightness(light: &DirectionalLight, normal: [f32; 3]) -> u32 {
    let d = light.direction;
    let dot = normal[0] * d.x + normal[1] * d.y + normal[2] * d.z;
    let lengths = ((normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2])
        * (d.x * d.x + d.y * d.y + d.z * d.z))
        .sqrt();
    // The cosine of the angle between the face and the direction *to* the light.
    let facing = if lengths > 0.0 {
        (-dot / lengths).max(0.0)
    } else {
        0.0
    };
    let level = (light.ambient + light.diffuse * facing).clamp(0.0, 1.0);
    (level * FULL_LIGHT as f32 + 0.5) as u32
}

/// Perspective division, then the same pixel mapping as SGL.
fn to_screen<const N: usize>(c: &[f32; N], width: usize, height: usize) -> [f32; 3] {
    let inverse_w = 1.0 / c[3];
    // Rounded to 1/256 of a pixel. A triangle cut at the screen's edge lands a
    // hair inside it otherwise, leaving the first column or row uncovered.
    let snap = |v: f32| (v * 256.0).round() / 256.0;
    [
        snap((c[0] * inverse_w + 1.0) * 0.5 * width as f32),
        snap((1.0 - c[1] * inverse_w) * 0.5 * height as f32),
        c[2] * inverse_w,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vector2;
    use crate::scene::{Camera, Color, Cube, Triangle, Vertex};

    const W: usize = 640;
    const H: usize = 480;

    fn scene() -> Scene {
        let zero = Vector3::default();
        Scene::new(Camera::new(0.1, 10.0, 90.0, zero, zero))
    }

    fn render(scene: &Scene, threads: usize) -> Vec<u32> {
        let mut buffer = vec![0x123456; W * H];
        Renderer::with_threads(threads).render(scene, &mut buffer, W, H);
        buffer
    }

    fn triangle(points: [(f32, f32, f32); 3], color: Color) -> Mesh {
        let vertices = points
            .map(|(x, y, z)| Vertex::new(Vector3::new(x, y, z)))
            .to_vec();
        Mesh::new(
            vertices,
            vec![Triangle::new(0, 1, 2, color)],
            Vector3::default(),
        )
    }

    /// Large triangle facing the camera at depth `z`.
    fn wall(z: f32, color: Color) -> Mesh {
        triangle([(-20.0, 20.0, z), (20.0, 20.0, z), (0.0, -20.0, z)], color)
    }

    #[test]
    fn cube_covers_the_center_and_leaves_the_corners_black() {
        let mut scene = scene();
        scene.add(Cube::new(Vector3::new(0.0, 0.0, 3.0)));
        let image = render(&scene, 1);
        assert_eq!(image[H / 2 * W + W / 2], Color::BLUE.to_u32());
        assert_eq!(image[0], 0);
        assert_eq!(image[W * H - 1], 0);
    }

    #[test]
    fn empty_pixels_take_the_background_color() {
        let mut scene = scene();
        scene.background = Color::BLUE;
        assert!(render(&scene, 1).iter().all(|&p| p == Color::BLUE.to_u32()));
    }

    #[test]
    fn nearer_triangle_wins_in_both_draw_orders() {
        for order in [[2.0, 4.0], [4.0, 2.0]] {
            let mut scene = scene();
            for z in order {
                let color = if z == 2.0 { Color::RED } else { Color::GREEN };
                scene.add(wall(z, color));
            }
            assert_eq!(render(&scene, 1)[H / 2 * W + W / 2], Color::RED.to_u32());
        }
    }

    #[test]
    fn back_faces_are_not_drawn() {
        let mut scene = scene();
        let mut mesh = wall(3.0, Color::RED);
        mesh.triangles[0].indices = [0, 2, 1];
        scene.add(mesh);
        assert!(render(&scene, 1).iter().all(|&p| p == 0));
    }

    #[test]
    fn near_and_far_are_respected() {
        for (z, visible) in [(0.07, false), (0.11, true), (9.9, true), (10.1, false)] {
            let mut scene = scene();
            scene.add(wall(z, Color::RED));
            let drawn = render(&scene, 1).contains(&Color::RED.to_u32());
            assert_eq!(drawn, visible, "z = {z}");
        }
    }

    #[test]
    fn huge_triangle_crossing_every_plane_fills_the_screen() {
        let mut scene = scene();
        // A slope from behind the camera to beyond the far plane, passing
        // through (0, 0, 5).
        scene.add(triangle(
            [
                (-500.0, 500.0, -5.0),
                (500.0, 500.0, -5.0),
                (0.0, -500.0, 15.0),
            ],
            Color::GREEN,
        ));
        assert_eq!(render(&scene, 1)[H / 2 * W + W / 2], Color::GREEN.to_u32());
    }

    #[test]
    fn triangles_cut_at_the_screen_edges_cover_the_edge_pixels() {
        let mut scene = scene();
        for step in 0..100 {
            // Far bigger than the screen, at many depths.
            let mut mesh = wall(1.0 + step as f32 * 0.0137, Color::RED);
            mesh.scale = Vector3::new(3.0, 3.0, 1.0);
            scene.add(mesh);
            let image = render(&scene, 1);
            assert!(image.iter().all(|&p| p == Color::RED.to_u32()), "{step}");
        }
    }

    #[test]
    fn a_detailed_ball_does_not_show_through_a_wall_in_front_of_it() {
        // Thousands of triangles, many of them slivers at the ball's outline.
        let (rings, segments) = (48, 64);
        let point = |ring: usize, segment: usize| {
            let down = std::f32::consts::PI * ring as f32 / rings as f32;
            let around = std::f32::consts::TAU * segment as f32 / segments as f32;
            Vertex::new(Vector3::new(
                2.2 * down.sin() * around.cos(),
                2.2 * down.cos(),
                2.2 * down.sin() * around.sin(),
            ))
        };
        let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
        for ring in 0..rings {
            for segment in 0..segments {
                let n = vertices.len();
                vertices.extend([
                    point(ring, segment),
                    point(ring, segment + 1),
                    point(ring + 1, segment + 1),
                    point(ring + 1, segment),
                ]);
                // Both windings, so that the test does not depend on which is out.
                for [a, b, c] in [[0, 1, 2], [0, 2, 3], [0, 2, 1], [0, 3, 2]] {
                    triangles.push(Triangle::new(n + a, n + b, n + c, Color::GREEN));
                }
            }
        }
        let mut scene = scene();
        scene.current_camera.far = 80.0;
        scene.current_camera.near = 0.05;
        scene.add(wall(9.0, Color::RED));
        let ball = scene.add(Mesh::new(vertices, triangles, Vector3::default()));
        for step in 0..50 {
            let mesh = scene.mesh_mut(ball).unwrap();
            mesh.position = Vector3::new(step as f32 * 0.037 - 0.9, 0.3, 18.0);
            mesh.rotation = Vector3::new(step as f32 * 3.1, step as f32 * 7.3, 0.0);
            let image = render(&scene, 1);
            let through = image.iter().filter(|&&p| p == Color::GREEN.to_u32());
            assert_eq!(through.count(), 0, "step {step}");
        }
    }

    #[test]
    fn neighbouring_triangles_leave_no_gap() {
        let mut scene = scene();
        let corner = |x: f32, y: f32| Vertex::new(Vector3::new(x, y, 3.0));
        scene.add(Mesh::new(
            vec![
                corner(-9.0, 9.0),
                corner(9.0, 9.0),
                corner(9.0, -9.0),
                corner(-9.0, -9.0),
            ],
            vec![
                Triangle::new(0, 1, 2, Color::RED),
                Triangle::new(0, 2, 3, Color::RED),
            ],
            Vector3::default(),
        ));
        assert!(render(&scene, 1).iter().all(|&p| p == Color::RED.to_u32()));
    }

    #[test]
    fn threads_do_not_change_the_image() {
        let mut scene = scene();
        for i in 0..200 {
            let mut cube = Cube::new(Vector3::new(
                (i % 20) as f32 * 0.4 - 4.0,
                (i / 20) as f32 * 0.4 - 2.0,
                4.0,
            ));
            cube.rotation = Vector3::new(i as f32 * 17.0, i as f32 * 29.0, 0.0);
            scene.add(cube);
        }
        assert!(render(&scene, 1) == render(&scene, 8));
    }

    #[test]
    fn odd_sizes_and_empty_buffers_do_not_panic() {
        let mut scene = scene();
        scene.add(Cube::new(Vector3::new(0.0, 0.0, 1.5)));
        let mut renderer = Renderer::new();
        for (w, h) in [(0, 0), (1, 1), (7, 3), (333, 1), (1, 333), (1001, 777)] {
            renderer.render(&scene, &mut vec![0; w * h], w, h);
        }
    }

    fn light(x: f32, y: f32, z: f32) -> DirectionalLight {
        DirectionalLight::new(Vector3::new(x, y, z))
    }

    /// Red channel of the middle pixel.
    fn center_red(image: &[u32]) -> u32 {
        image[H / 2 * W + W / 2] >> 16
    }

    #[test]
    fn light_depends_on_the_direction_a_face_is_turned() {
        // The wall faces -Z, so light traveling toward +Z hits it head on.
        for (direction, red) in [
            (light(0.0, 0.0, 1.0), 255),
            (light(0.0, 0.0, -1.0), 51), // From behind: ambient only.
            (light(1.0, 0.0, 0.0), 51),  // Grazing.
            (light(0.0, 0.0, 0.0), 51),  // No direction.
        ] {
            let mut scene = scene();
            scene.light = Some(direction);
            scene.add(wall(3.0, Color::RED));
            let shown = center_red(&render(&scene, 1));
            assert!(shown.abs_diff(red) <= 1, "{direction:?}: {shown}");
        }
    }

    #[test]
    fn light_stays_in_the_world_when_the_camera_turns() {
        // A wall facing -X, seen by a camera turned to look at it.
        let mut scene = scene();
        scene.current_camera.orientation.y = 90.0;
        let mut mesh = wall(3.0, Color::RED);
        mesh.rotation.y = -90.0;
        scene.add(mesh);
        for (direction, red) in [(light(1.0, 0.0, 0.0), 255), (light(0.0, 0.0, 1.0), 51)] {
            scene.light = Some(direction);
            let shown = center_red(&render(&scene, 1));
            assert!(shown.abs_diff(red) <= 1, "{direction:?}: {shown}");
        }
    }

    #[test]
    fn every_cube_face_points_outward() {
        let mesh = Cube::new(Vector3::default());
        for t in &mesh.triangles {
            let [a, b, c] = t.indices.map(|i| {
                let p = mesh.vertices[i].position;
                [p.x, p.y, p.z, 1.0]
            });
            let n = face_normal(a, b, c);
            assert!(n[0] * a[0] + n[1] * a[1] + n[2] * a[2] > 0.0);
        }
    }

    /// 2x2 image: red and green on top, blue and white below.
    fn four_colors() -> Arc<Texture> {
        let white = Color::new(255, 255, 255);
        let colors = [Color::RED, Color::GREEN, Color::BLUE, white];
        Arc::new(Texture::new(2, 2, &colors))
    }

    #[test]
    fn every_face_of_a_textured_cube_is_upright() {
        // Turn each face of the cube toward the camera in the upright way.
        for (x, y) in [
            (0.0, 0.0),
            (0.0, 90.0),
            (0.0, 180.0),
            (0.0, 270.0),
            (90.0, 0.0),
            (-90.0, 0.0),
        ] {
            let mut scene = scene();
            let mut cube = Cube::textured(Vector3::new(0.0, 0.0, 3.0), four_colors());
            cube.rotation = Vector3::new(x, y, 0.0);
            scene.add(cube);
            let image = render(&scene, 1);
            let at = |dx: isize, dy: isize| {
                image[(H as isize / 2 + dy) as usize * W + (W as isize / 2 + dx) as usize]
            };
            let seen = [at(-20, -20), at(20, -20), at(-20, 20), at(20, 20)];
            assert_eq!(
                seen,
                [0xFF0000, 0x00FF00, 0x0000FF, 0xFFFFFF],
                "rotation {x}, {y}"
            );
        }
    }

    /// A floor 1 below the eye from `near` to `far`, its texture green on the
    /// far half and red on the near half.
    fn floor(near: f32, far: f32) -> Mesh {
        let corner = |x: f32, z: f32| Vertex::new(Vector3::new(x, 1.0, z));
        let uv = Vector2::new;
        let white = Color::new(255, 255, 255);
        let mut mesh = Mesh::new(
            vec![
                corner(9.0, far),
                corner(-9.0, far),
                corner(-9.0, near),
                corner(9.0, near),
            ],
            vec![
                Triangle::new(0, 1, 2, white).with_uvs([uv(0.0, 0.0), uv(1.0, 0.0), uv(1.0, 1.0)]),
                Triangle::new(0, 2, 3, white).with_uvs([uv(0.0, 0.0), uv(1.0, 1.0), uv(0.0, 1.0)]),
            ],
            Vector3::default(),
        );
        mesh.texture = Some(Arc::new(Texture::new(1, 2, &[Color::GREEN, Color::RED])));
        mesh
    }

    /// The row where the middle column turns from the far color to the near one.
    fn color_change_row(image: &[u32]) -> usize {
        (H / 2..H)
            .find(|&y| image[y * W + W / 2] == Color::RED.to_u32())
            .expect("red below green")
    }

    #[test]
    fn textures_follow_perspective() {
        // The middle of the floor is at z = 5. With the eye 1 above it and a
        // 90 degree view, that is H/2 * 1/5 = 48 rows below the center.
        // Ignoring perspective would put the change halfway between the ends.
        let mut scene = scene();
        scene.add(floor(2.0, 8.0));
        let row = color_change_row(&render(&scene, 1));
        assert!(row.abs_diff(H / 2 + 48) <= 1, "{row}");
    }

    #[test]
    fn clipping_keeps_the_texture_in_place() {
        // The floor starts behind the camera, so it is cut at the near plane.
        // Its middle is at z = 4: H/2 * 1/4 = 60 rows below the center.
        let mut scene = scene();
        scene.add(floor(-1.0, 9.0));
        assert!(color_change_row(&render(&scene, 1)).abs_diff(H / 2 + 60) <= 1);
    }

    #[test]
    fn threads_do_not_change_a_lit_textured_image() {
        let mut scene = scene();
        scene.light = Some(light(0.3, 1.0, 0.5));
        let texture = four_colors();
        for i in 0..200 {
            let position = Vector3::new(
                (i % 20) as f32 * 0.4 - 4.0,
                (i / 20) as f32 * 0.4 - 2.0,
                4.0,
            );
            let mut cube = Cube::textured(position, texture.clone());
            cube.rotation = Vector3::new(i as f32 * 17.0, i as f32 * 29.0, 0.0);
            scene.add(cube);
        }
        assert!(render(&scene, 1) == render(&scene, 8));
    }
}
