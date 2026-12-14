//! Times the renderer without opening a window.
//!
//! cargo run --release --example benchmark

use std::sync::Arc;
use std::time::{Duration, Instant};

use rust_sgl::{
    Camera, Color, Cube, DirectionalLight, Mesh, Renderer, Scene, Texture, Triangle, Vector2,
    Vector3, Vertex,
};

const WIDTH: usize = 640;
const HEIGHT: usize = 480;

fn empty_scene() -> Scene {
    let zero = Vector3::default();
    Scene::new(Camera::new(0.1, 100.0, 90.0, zero, zero))
}

/// The demo scene.
fn one_cube() -> Scene {
    let mut scene = empty_scene();
    let mut cube = Cube::new(Vector3::new(0.0, 0.0, 3.0));
    cube.rotation = Vector3::new(30.0, 40.0, 0.0);
    scene.add(cube);
    scene
}

/// Lots of geometry: 500 cubes, 6000 triangles.
fn many_cubes() -> Scene {
    let mut scene = empty_scene();
    for i in 0..500 {
        let (column, row, layer) = (i % 10, (i / 10) % 10, i / 100);
        let mut cube = Cube::new(Vector3::new(
            (column as f32 - 4.5) * 3.5,
            (row as f32 - 4.5) * 3.5,
            18.0 + layer as f32 * 4.0,
        ));
        cube.rotation = Vector3::new(i as f32 * 17.0, i as f32 * 29.0, 0.0);
        scene.add(cube);
    }
    scene
}

/// Lots of pixels: 20 screen-filling walls, drawn from the farthest.
fn overdraw() -> Scene {
    let mut scene = empty_scene();
    for i in (0..20).rev() {
        let z = 3.0 + i as f32 * 0.5;
        let s = z * 2.0;
        let corner = |x: f32, y: f32| Vertex::new(Vector3::new(x, y, z));
        let color = Color::new(i * 12, 255 - i * 12, 128);
        scene.add(Mesh::new(
            vec![corner(-s, s), corner(s, s), corner(s, -s), corner(-s, -s)],
            vec![Triangle::new(0, 1, 2, color), Triangle::new(0, 2, 3, color)],
            Vector3::default(),
        ));
    }
    scene
}

fn checkers() -> Arc<Texture> {
    Arc::new(Texture::from_fn(64, 64, |x, y| {
        if (x / 8 + y / 8) % 2 == 0 {
            Color::RED
        } else {
            Color::GREEN
        }
    }))
}

/// Puts a light on a scene and a texture on every one of its triangles.
fn lit_and_textured(mut scene: Scene) -> Scene {
    scene.light = Some(DirectionalLight::new(Vector3::new(0.3, 0.7, 0.6)));
    let texture = checkers();
    let uv = Vector2::new;
    let mut result = Scene::new(scene.current_camera);
    result.light = scene.light;
    for mesh in scene.meshes() {
        let mut copy = Mesh::new(mesh.vertices.clone(), mesh.triangles.clone(), mesh.position);
        copy.rotation = mesh.rotation;
        for t in &mut copy.triangles {
            t.uvs = Some([uv(0.0, 0.0), uv(1.0, 0.0), uv(1.0, 1.0)]);
        }
        copy.texture = Some(texture.clone());
        result.add(copy);
    }
    result
}

/// Average time of one frame over about a second.
fn measure(renderer: &mut Renderer, scene: &Scene) -> Duration {
    let mut buffer = vec![0; WIDTH * HEIGHT];
    renderer.render(scene, &mut buffer, WIDTH, HEIGHT); // Warm up.
    let start = Instant::now();
    let mut frames = 0;
    while start.elapsed() < Duration::from_secs(1) {
        renderer.render(scene, &mut buffer, WIDTH, HEIGHT);
        std::hint::black_box(&buffer);
        frames += 1;
    }
    start.elapsed() / frames
}

type Builder = fn() -> Scene;

fn main() {
    let scenes: [(&str, Builder); 6] = [
        ("one cube", one_cube),
        ("500 cubes", many_cubes),
        ("20x overdraw", overdraw),
        ("one cube, lit+textured", || lit_and_textured(one_cube())),
        ("500, lit+textured", || lit_and_textured(many_cubes())),
        ("20x, lit+textured", || lit_and_textured(overdraw())),
    ];
    println!("{WIDTH}x{HEIGHT}, milliseconds per frame");
    println!("{:<24}{:>10}{:>14}", "scene", "1 thread", "all threads");
    for (name, build) in scenes {
        let scene = build();
        let ms = |mut r: Renderer| measure(&mut r, &scene).as_secs_f64() * 1000.0;
        println!(
            "{name:<24}{:>10.3}{:>14.3}",
            ms(Renderer::with_threads(1)),
            ms(Renderer::new())
        );
    }
}
