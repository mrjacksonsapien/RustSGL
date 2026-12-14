//! The player: walking, gravity, jumping, bumping into blocks, and the
//! character you see in third person.

use rust_sgl::{Color, SGLMath, Vector3};

use crate::shapes::{Builder, along, side_corners};
use crate::world::{SIZE, World};

const HALF_WIDTH: f32 = 0.3;
pub const HEIGHT: f32 = 1.8;
const EYE_HEIGHT: f32 = 1.62;
const GRAVITY: f32 = 25.0;
/// Enough to clear a bit more than one block.
const JUMP_SPEED: f32 = 8.2;
/// Keeps the player a hair away from surfaces it touches.
const SKIN: f32 = 0.001;

/// What the keys ask for this frame.
#[derive(Default, Clone, Copy)]
pub struct Controls {
    /// -1 to 1.
    pub forward: f32,
    /// -1 to 1.
    pub right: f32,
    pub jump: bool,
    pub run: bool,
}

pub struct Player {
    /// The middle of the soles, in game coordinates.
    pub feet: Vector3,
    /// Degrees. 0 looks toward +Z, and turning left makes it grow.
    pub yaw: f32,
    /// Degrees, positive is up.
    pub pitch: f32,
    fall_speed: f32,
    on_ground: bool,
    /// Where the walking animation is, in radians.
    stride: f32,
    swing: f32,
}

impl Player {
    /// Stands in the middle of the world.
    pub fn spawn(world: &World) -> Self {
        let middle = SIZE / 2;
        let ground = world.surface(middle, middle) as f32;
        Self {
            feet: Vector3::new(middle as f32 + 0.5, ground, middle as f32 + 0.5),
            yaw: 0.0,
            pitch: -15.0,
            fall_speed: 0.0,
            on_ground: true,
            stride: 0.0,
            swing: 0.0,
        }
    }

    pub fn eye(&self) -> Vector3 {
        along(self.feet, Vector3::new(0.0, 1.0, 0.0), EYE_HEIGHT)
    }

    /// Level directions: where the body faces, and its right-hand side.
    fn headings(&self) -> (Vector3, Vector3) {
        let (sin, cos) = SGLMath::deg_to_rad(self.yaw).sin_cos();
        (Vector3::new(-sin, 0.0, cos), Vector3::new(cos, 0.0, sin))
    }

    /// The direction the eyes look, with length 1.
    pub fn look(&self) -> Vector3 {
        let (forward, _) = self.headings();
        let (sin, cos) = SGLMath::deg_to_rad(self.pitch).sin_cos();
        Vector3::new(forward.x * cos, sin, forward.z * cos)
    }

    /// Is any part of the player inside this block?
    pub fn overlaps(&self, (x, y, z): (i32, i32, i32)) -> bool {
        let p = self.feet;
        p.x + HALF_WIDTH > x as f32
            && p.x - HALF_WIDTH < (x + 1) as f32
            && p.y + HEIGHT > y as f32
            && p.y < (y + 1) as f32
            && p.z + HALF_WIDTH > z as f32
            && p.z - HALF_WIDTH < (z + 1) as f32
    }

    pub fn update(&mut self, world: &World, controls: Controls, delta_time: f32) {
        let (forward, right) = self.headings();
        let mut walk = along(
            Vector3::new(0.0, 0.0, 0.0),
            forward,
            controls.forward.clamp(-1.0, 1.0),
        );
        walk = along(walk, right, controls.right.clamp(-1.0, 1.0));
        let length = walk.x.hypot(walk.z);
        let speed = if controls.run { 6.5 } else { 4.3 };
        // Walking diagonally is no faster than straight.
        let scale = if length > 0.0 { speed / length } else { 0.0 };

        if controls.jump && self.on_ground {
            self.fall_speed = -JUMP_SPEED;
        }
        self.fall_speed = (self.fall_speed + GRAVITY * delta_time).min(30.0);
        self.on_ground = false;

        let movement = [
            walk.x * scale * delta_time,
            -self.fall_speed * delta_time,
            walk.z * scale * delta_time,
        ];
        // Small steps, so that a slow frame cannot jump through a block.
        let longest = movement.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        let steps = (longest / 0.25).ceil().max(1.0);
        for _ in 0..steps as usize {
            for (axis, amount) in movement.into_iter().enumerate() {
                self.slide(world, axis, amount / steps);
            }
        }

        let target = if length > 0.0 { 1.0 } else { 0.0 };
        self.swing += (target - self.swing) * (delta_time * 10.0).min(1.0);
        self.stride += delta_time * speed * 2.0;
    }

    /// Moves along one axis (0 = x, 1 = y, 2 = z), stopping at blocks. Doing
    /// one axis at a time lets the player slide along walls.
    fn slide(&mut self, world: &World, axis: usize, amount: f32) {
        if amount == 0.0 {
            return;
        }
        let mut feet = [self.feet.x, self.feet.y, self.feet.z];
        feet[axis] += amount;
        let low = [feet[0] - HALF_WIDTH, feet[1], feet[2] - HALF_WIDTH];
        let high = [feet[0] + HALF_WIDTH, feet[1] + HEIGHT, feet[2] + HALF_WIDTH];
        let first = low.map(|v| v.floor() as i32);
        let last = high.map(|v| v.floor() as i32);

        let mut hit = false;
        for x in first[0]..=last[0] {
            for y in first[1]..=last[1] {
                for z in first[2]..=last[2] {
                    hit |= world.solid((x, y, z));
                }
            }
        }
        if hit {
            // Go back to just touching the block that was entered.
            let below_size = if axis == 1 { 0.0 } else { HALF_WIDTH };
            let above_size = if axis == 1 { HEIGHT } else { HALF_WIDTH };
            feet[axis] = if amount > 0.0 {
                last[axis] as f32 - above_size - SKIN
            } else {
                (first[axis] + 1) as f32 + below_size + SKIN
            };
            if axis == 1 {
                self.on_ground |= amount < 0.0;
                self.fall_speed = 0.0;
            }
        }
        self.feet = Vector3::new(feet[0], feet[1], feet[2]);
    }

    /// The character: boxes for legs, body, arms and head, posed for this frame.
    pub fn character(&self) -> Builder {
        let (forward, right) = self.headings();
        let mut builder = Builder::default();
        let swing = self.stride.sin() * 0.7 * self.swing;
        let coat = Color::new(214, 122, 44);
        let trousers = Color::new(60, 66, 92);
        let skin = Color::new(236, 190, 150);
        let hair = Color::new(70, 44, 30);

        // Center, size, color, height of the joint and swing around it.
        let parts = [
            ((-0.13, 0.35, 0.0), (0.22, 0.7, 0.24), trousers, 0.7, swing),
            ((0.13, 0.35, 0.0), (0.22, 0.7, 0.24), trousers, 0.7, -swing),
            ((0.0, 1.0, 0.0), (0.5, 0.62, 0.28), coat, 0.0, 0.0),
            ((-0.35, 0.99, 0.0), (0.18, 0.62, 0.2), coat, 1.25, -swing),
            ((0.35, 0.99, 0.0), (0.18, 0.62, 0.2), coat, 1.25, swing),
            ((0.0, 1.55, 0.0), (0.42, 0.42, 0.42), skin, 0.0, 0.0),
            ((0.0, 1.79, -0.02), (0.46, 0.1, 0.48), hair, 0.0, 0.0),
            ((-0.1, 1.58, 0.215), (0.07, 0.07, 0.02), hair, 0.0, 0.0),
            ((0.1, 1.58, 0.215), (0.07, 0.07, 0.02), hair, 0.0, 0.0),
        ];
        for ((x, y, z), (w, h, d), color, joint, angle) in parts {
            let (sin, cos) = f32::sin_cos(angle);
            for side in 0..6 {
                let corners =
                    side_corners(Vector3::new(x, y, z), Vector3::new(w, h, d), side).map(|p| {
                        // Swing around the joint, then turn to the heading.
                        let (up, ahead) = (p.y - joint, p.z);
                        let y = joint + up * cos + ahead * sin;
                        let z = ahead * cos - up * sin;
                        let turned = along(along(self.feet, right, p.x), forward, z);
                        Vector3::new(turned.x, turned.y + y, turned.z)
                    });
                builder.quad(corners, color, None);
            }
        }
        builder
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Block;

    /// A flat floor at height 1.
    fn floor() -> World {
        let mut world = World::empty();
        for x in 0..SIZE {
            for z in 0..SIZE {
                world.set((x, 0, z), Block::Stone);
            }
        }
        world
    }

    fn run(player: &mut Player, world: &World, controls: Controls, seconds: f32) -> f32 {
        let mut highest = player.feet.y;
        for _ in 0..(seconds * 60.0) as usize {
            player.update(world, controls, 1.0 / 60.0);
            highest = highest.max(player.feet.y);
        }
        highest
    }

    #[test]
    fn jumping_goes_a_bit_over_one_block_and_lands_again() {
        let world = floor();
        let mut player = Player::spawn(&world);
        let jump = Controls {
            jump: true,
            ..Controls::default()
        };
        let highest = run(&mut player, &world, jump, 0.3);
        assert!(highest > 2.1 && highest < 2.6, "{highest}");
        run(&mut player, &world, Controls::default(), 1.0);
        assert!((player.feet.y - 1.0).abs() < 0.01);
    }

    #[test]
    fn walls_and_the_edge_of_the_world_stop_the_player() {
        let mut world = floor();
        world.set((10, 1, 12), Block::Stone);
        let mut player = Player::spawn(&world);
        let ahead = Controls {
            forward: 1.0,
            ..Controls::default()
        };
        run(&mut player, &world, ahead, 2.0);
        assert!((player.feet.z - (12.0 - HALF_WIDTH)).abs() < 0.01);
        let back = Controls {
            forward: -1.0,
            ..Controls::default()
        };
        run(&mut player, &world, back, 6.0);
        assert!((player.feet.z - HALF_WIDTH).abs() < 0.01);
    }

    #[test]
    fn a_very_slow_frame_does_not_fall_through_the_floor() {
        let world = floor();
        let mut player = Player::spawn(&world);
        player.feet.y = 10.0;
        for _ in 0..30 {
            player.update(&world, Controls::default(), 0.1);
        }
        assert!((player.feet.y - 1.0).abs() < 0.01);
    }
}
