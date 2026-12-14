//! Ties the world and the player to the engine: the scene, input and overlay.

use std::collections::HashSet;
use std::sync::Arc;

use rust_sgl::{
    Camera, Color, DirectionalLight, InputEvent, KeyCode, MeshId, MouseButton, SGLApp, Scene,
    Vector3,
};

use crate::art::{self, hash};
use crate::player::{Controls, Player};
use crate::shapes::{along, sphere, to_engine};
use crate::world::{Block, HEIGHT, SIZE, World};

/// Degrees per unit of mouse movement.
const MOUSE_SENSITIVITY: f32 = 0.12;
/// How far away a block can be broken or placed.
const REACH: f32 = 5.0;
/// Keys 1 to 7 choose what to place.
const PLACEABLE: [(KeyCode, Block); 7] = [
    (KeyCode::Digit1, Block::Planks),
    (KeyCode::Digit2, Block::Stone),
    (KeyCode::Digit3, Block::Dirt),
    (KeyCode::Digit4, Block::Grass),
    (KeyCode::Digit5, Block::Sand),
    (KeyCode::Digit6, Block::Log),
    (KeyCode::Digit7, Block::Leaves),
];

pub struct Game {
    pub world: World,
    pub player: Player,
    keys: HashSet<KeyCode>,
    terrain: MeshId,
    /// Only in third person.
    character: Option<MeshId>,
    pub third_person: bool,
    selected: Block,
    seed: u32,
}

impl Game {
    pub fn new(seed: u32) -> (Scene, Game) {
        let zero = Vector3::default();
        let mut scene = Scene::new(Camera::new(0.05, 80.0, 75.0, zero, zero));
        scene.background = Color::new(142, 190, 234);
        // Sunlight from high up, a little to one side. Engine coordinates.
        let mut sun = DirectionalLight::new(Vector3::new(0.35, 0.85, 0.4));
        sun.ambient = 0.5;
        sun.diffuse = 0.55;
        scene.light = Some(sun);

        let world = World::generate(seed);
        let player = Player::spawn(&world);

        let mut terrain = world.build().into_mesh();
        terrain.texture = Some(Arc::new(art::atlas()));
        let terrain = scene.add(terrain);

        // A detailed ball hanging over the far side: 6,000 triangles.
        let mut moon = sphere(2.2, 48, 64, |n| {
            let tone = (hash(n as u32 / 3, 0, 5) % 40) as u8;
            Color::new(200 + tone, 200 + tone, 180 + tone)
        });
        let above = Vector3::new(SIZE as f32 / 2.0, HEIGHT as f32, SIZE as f32 + 6.0);
        moon.position = to_engine(above);
        moon.set_act(|moon, delta_time| moon.rotation.y += 12.0 * delta_time);
        scene.add(moon);

        let mut game = Game {
            world,
            player,
            keys: HashSet::new(),
            terrain,
            character: None,
            third_person: false,
            selected: Block::Planks,
            seed,
        };
        game.place_camera(&mut scene);
        (scene, game)
    }

    fn rebuild_terrain(&self, scene: &mut Scene) {
        if let Some(mesh) = scene.mesh_mut(self.terrain) {
            let builder = self.world.build();
            mesh.vertices = builder.vertices;
            mesh.triangles = builder.triangles;
        }
    }

    /// Puts the camera in the player's eyes, or behind them, and poses the
    /// character to match.
    pub fn place_camera(&mut self, scene: &mut Scene) {
        let mut eye = self.player.eye();
        if self.third_person {
            // Back away from the head, but not through a block.
            let back = along(Vector3::default(), self.player.look(), -1.0);
            let mut distance = 4.0;
            if let Some(((x, y, z), _)) = self.world.raycast(eye, back, distance) {
                let block = Vector3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                let to_block = along(block, eye, -1.0);
                let along_ray = to_block.x * back.x + to_block.y * back.y + to_block.z * back.z;
                distance = (along_ray - 1.0).clamp(0.5, distance);
            }
            eye = along(eye, back, distance);

            let pose = self.player.character();
            match self.character.and_then(|id| scene.mesh_mut(id)) {
                Some(mesh) => {
                    mesh.vertices = pose.vertices;
                    mesh.triangles = pose.triangles;
                }
                None => self.character = Some(scene.add(pose.into_mesh())),
            }
        } else if let Some(id) = self.character.take() {
            scene.remove(id);
        }

        let camera = &mut scene.current_camera;
        // SGL adds the camera position to the world, so it is the eye negated.
        let engine = to_engine(eye);
        camera.position = Vector3::new(-engine.x, -engine.y, -engine.z);
        camera.orientation = Vector3::new(self.player.pitch, self.player.yaw, 0.0);
    }

    /// Breaks the block in view, or puts one against it.
    fn use_mouse(&mut self, button: MouseButton, scene: &mut Scene) {
        let hit = self
            .world
            .raycast(self.player.eye(), self.player.look(), REACH);
        let Some((block, before)) = hit else { return };
        match button {
            MouseButton::Left => self.world.set(block, Block::Air),
            MouseButton::Right if !self.player.overlaps(before) => {
                self.world.set(before, self.selected);
            }
            _ => return,
        }
        self.rebuild_terrain(scene);
    }

    fn new_world(&mut self, scene: &mut Scene) {
        self.seed += 1;
        self.world = World::generate(self.seed);
        self.player = Player::spawn(&self.world);
        self.rebuild_terrain(scene);
    }
}

impl SGLApp for Game {
    fn update(&mut self, scene: &mut Scene, delta_time: f32) -> Option<Scene> {
        let held = |key| self.keys.contains(&key);
        let axis = |plus, minus| f32::from(u8::from(held(plus))) - f32::from(u8::from(held(minus)));
        let controls = Controls {
            forward: axis(KeyCode::KeyW, KeyCode::KeyS),
            right: axis(KeyCode::KeyD, KeyCode::KeyA),
            jump: held(KeyCode::Space),
            run: held(KeyCode::ShiftLeft),
        };
        // After a stall (dragging the window), do not simulate it all at once.
        self.player
            .update(&self.world, controls, delta_time.min(0.1));
        self.place_camera(scene);
        None
    }

    fn on_input(&mut self, event: InputEvent, scene: &mut Scene) {
        match event {
            InputEvent::Keyboard { key, pressed: true } => {
                self.keys.insert(key);
                match key {
                    KeyCode::KeyV => self.third_person = !self.third_person,
                    KeyCode::KeyR => self.new_world(scene),
                    _ => {}
                }
                if let Some(&(_, block)) = PLACEABLE.iter().find(|(k, _)| *k == key) {
                    self.selected = block;
                }
            }
            InputEvent::Keyboard {
                key,
                pressed: false,
            } => {
                self.keys.remove(&key);
            }
            InputEvent::MouseMotion { dx, dy } => {
                let player = &mut self.player;
                player.yaw = (player.yaw - dx as f32 * MOUSE_SENSITIVITY) % 360.0;
                player.pitch = (player.pitch - dy as f32 * MOUSE_SENSITIVITY).clamp(-89.0, 89.0);
            }
            InputEvent::MouseButton {
                button,
                pressed: true,
            } => self.use_mouse(button, scene),
            _ => {}
        }
    }

    /// A crosshair, and a picture of the block that right click places.
    fn overlay(&mut self, buffer: &mut [u32], width: usize, height: usize) {
        let mut rectangle = |x: usize, y: usize, w: usize, h: usize, color: u32| {
            for row in y..(y + h).min(height) {
                let start = row * width + x.min(width);
                let end = row * width + (x + w).min(width);
                buffer[start..end].fill(color);
            }
        };
        let unit = (height / 240).max(1);
        let (cx, cy) = (width / 2, height / 2);
        rectangle(cx.saturating_sub(5 * unit), cy, 11 * unit, unit, 0xFF_FF_FF);
        rectangle(cx, cy.saturating_sub(5 * unit), unit, 11 * unit, 0xFF_FF_FF);

        let size = art::TILE * 2 * unit;
        let (left, top) = (
            cx.saturating_sub(size / 2),
            height.saturating_sub(size + 8 * unit),
        );
        rectangle(
            left.saturating_sub(unit),
            top.saturating_sub(unit),
            size + 2 * unit,
            size + 2 * unit,
            0x20_20_20,
        );
        let tile = self.selected.tile(0);
        for y in 0..art::TILE {
            for x in 0..art::TILE {
                let color = art::pixel(tile, x, y).to_u32();
                rectangle(
                    left + x * 2 * unit,
                    top + y * 2 * unit,
                    2 * unit,
                    2 * unit,
                    color,
                );
            }
        }
    }
}
