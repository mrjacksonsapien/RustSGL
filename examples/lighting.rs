//! Lit cubes, one of them textured.
//!
//! cargo run --release --example lighting
//! cargo run --release --example lighting -- picture.bmp

use std::sync::Arc;

use rust_sgl::{
    Camera, Color, Cube, DirectionalLight, InputEvent, SGLApp, SGLContext, Scene, Texture, Vector3,
};

/// Nothing to control: the cubes move by themselves.
struct App;

impl SGLApp for App {
    fn update(&mut self, _scene: &mut Scene, _delta_time: f32) -> Option<Scene> {
        None
    }

    fn on_input(&mut self, _event: InputEvent, _scene: &mut Scene) {}
}

/// Bricks, made in code so that the example needs no image file.
fn bricks() -> Texture {
    Texture::from_fn(64, 64, |x, y| {
        let row = y / 16;
        // Every other row is shifted by half a brick.
        let shifted = x + row % 2 * 16;
        if y % 16 < 2 || shifted % 32 < 2 {
            Color::new(200, 195, 185) // Mortar.
        } else {
            // A little variation from brick to brick.
            let tone = ((shifted / 32 * 37 + row * 53) % 4) as u8 * 12;
            Color::new(150 + tone, 70 + tone / 2, 50)
        }
    })
}

fn main() {
    let texture = match std::env::args().nth(1) {
        Some(path) => match Texture::load_bmp(&path) {
            Ok(texture) => texture,
            Err(error) => {
                eprintln!("{path}: {error}");
                std::process::exit(1);
            }
        },
        None => bricks(),
    };

    let zero = Vector3::default();
    let mut scene = Scene::new(Camera::new(0.1, 20.0, 70.0, zero, zero));
    // Light from above, slightly from one side, going away from the camera.
    scene.light = Some(DirectionalLight::new(Vector3::new(0.4, 0.7, 0.6)));

    // +X is on the left in SGL.
    let mut textured = Cube::textured(Vector3::new(1.6, 0.0, 4.5), Arc::new(texture));
    textured.set_act(|cube, dt| {
        cube.rotation.x += 20.0 * dt;
        cube.rotation.y += 35.0 * dt;
    });
    scene.add(textured);

    let mut plain = Cube::new(Vector3::new(-1.6, 0.0, 4.5));
    plain.set_act(|cube, dt| {
        cube.rotation.x += 35.0 * dt;
        cube.rotation.y -= 25.0 * dt;
    });
    scene.add(plain);

    SGLContext::new(scene, App, "RustSGL: lighting and textures").run();
}
