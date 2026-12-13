//! Port of SGL's demo (`script.js`): a spinning cube you can fly around.
//!
//! Click to capture the mouse, Escape to release it. WASD to move, Space and
//! Shift to go up and down.

use std::collections::HashSet;

use rust_sgl::{Camera, Cube, InputEvent, KeyCode, SGLApp, SGLContext, SGLMath, Scene, Vector3};

/// Units per second.
const MOVE_SPEED: f32 = 3.0;
/// Degrees per unit of mouse movement.
const MOUSE_SENSITIVITY: f32 = 0.15;

#[derive(Default)]
struct App {
    keys: HashSet<KeyCode>,
}

impl SGLApp for App {
    fn update(&mut self, scene: &mut Scene, delta_time: f32) -> Option<Scene> {
        let camera = &mut scene.current_camera;
        let held = |key| self.keys.contains(&key) as i8 as f32;
        let step = MOVE_SPEED * delta_time;

        let forward = (held(KeyCode::KeyW) - held(KeyCode::KeyS)) * step;
        let right = (held(KeyCode::KeyD) - held(KeyCode::KeyA)) * step;
        let up = (held(KeyCode::Space) - held(KeyCode::ShiftLeft)) * step;

        let (sin, cos) = SGLMath::deg_to_rad(camera.orientation.y).sin_cos();
        camera.position.x += right * cos - forward * sin;
        camera.position.z += -forward * cos - right * sin;
        camera.position.y += up;

        None
    }

    fn on_input(&mut self, event: InputEvent, scene: &mut Scene) {
        match event {
            InputEvent::Keyboard { key, pressed: true } => {
                self.keys.insert(key);
            }
            InputEvent::Keyboard {
                key,
                pressed: false,
            } => {
                self.keys.remove(&key);
            }
            InputEvent::MouseMotion { dx, dy } => {
                let orientation = &mut scene.current_camera.orientation;
                orientation.y = (orientation.y - dx as f32 * MOUSE_SENSITIVITY) % 360.0;
                // Looking further than straight up or down would flip the view.
                orientation.x = (orientation.x - dy as f32 * MOUSE_SENSITIVITY).clamp(-90.0, 90.0);
            }
            _ => (),
        }
    }
}

fn main() {
    let camera = Camera::new(
        0.1,
        10.0,
        90.0,
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(0.0, 0.0, 0.0),
    );
    let mut scene = Scene::new(camera);

    let mut cube = Cube::new(Vector3::new(0.0, 0.0, 3.0));
    cube.set_act(|cube, delta_time| cube.rotation.x += delta_time * 100.0);
    scene.add(cube);

    SGLContext::new(scene, App::default(), "SGL")
        .with_pointer_lock()
        .run();
}
