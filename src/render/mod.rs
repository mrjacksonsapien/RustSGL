//! The pipeline, in the same order as SGL: model and view transform, back-face
//! culling, projection, clipping, pixel coordinates, then filling.

mod clip;
mod raster;

use std::sync::Mutex;
use std::thread;

use crate::math::{Matrix, transform};
use crate::scene::{Mesh, Scene};
use raster::ScreenTriangle;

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

        self.triangles.clear();
        for mesh in scene.meshes() {
            self.process_mesh(mesh, view, &projection, width, height);
        }

        self.depth.resize(width * height, f32::INFINITY);
        self.fill(buffer, width, height);
    }

    /// Everything up to pixel coordinates, for one mesh.
    fn process_mesh(
        &mut self,
        mesh: &Mesh,
        view: Matrix,
        projection: &Matrix,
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

        for triangle in &mesh.triangles {
            let [i, j, k] = triangle.indices;
            // `Mesh`'s fields are public, so an index can have been made invalid.
            if i.max(j).max(k) >= self.view.len() {
                continue;
            }
            if !faces_camera(self.view[i], self.view[j], self.view[k]) {
                continue;
            }

            let corners = [self.projected[i], self.projected[j], self.projected[k]];
            let codes = corners.map(|c| clip::outcode(&c));
            if codes[0] & codes[1] & codes[2] != 0 {
                continue; // All three are beyond the same plane.
            }

            let color = triangle.color.to_u32();
            let crossed = codes[0] | codes[1] | codes[2];
            let mut emit = |corners: [[f32; 4]; 3]| {
                let screen = corners.map(|c| to_screen(c, width, height));
                self.triangles
                    .extend(ScreenTriangle::new(screen, color, width, height));
            };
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
    }

    /// Clears the image and fills the triangles, in horizontal bands shared
    /// between threads. Bands never overlap, so threads need no locking per pixel.
    fn fill(&mut self, buffer: &mut [u32], width: usize, height: usize) {
        let triangles = &self.triangles;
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
            color.fill(0);
            depth.fill(f32::INFINITY);
            let first_row = index * band_rows;
            let end_row = first_row + depth.len() / width;
            for t in triangles {
                if t.min_y < end_row && t.max_y > first_row {
                    t.draw(color, depth, width, first_row);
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

/// SGL's back-face test in view space: the normal given by the corner order must
/// point toward the camera (which sits at the origin).
fn faces_camera(a: [f32; 4], b: [f32; 4], c: [f32; 4]) -> bool {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    normal[0] * a[0] + normal[1] * a[1] + normal[2] * a[2] < 0.0
}

/// Perspective division, then the same pixel mapping as SGL.
fn to_screen(c: [f32; 4], width: usize, height: usize) -> [f32; 3] {
    let inverse_w = 1.0 / c[3];
    [
        (c[0] * inverse_w + 1.0) * 0.5 * width as f32,
        (1.0 - c[1] * inverse_w) * 0.5 * height as f32,
        c[2] * inverse_w,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vector3;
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
}
