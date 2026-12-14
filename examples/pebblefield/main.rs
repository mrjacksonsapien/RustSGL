//! Pebblefield: a tiny block sandbox, 20 by 20 blocks of generated land.
//!
//!     cargo run --release --example pebblefield
//!
//! Click to capture the mouse, Escape to release it.
//! WASD walk, Shift run, Space jump. Left click break, right click place,
//! 1-7 choose the block. V third person, R new world.

mod art;
mod game;
mod player;
mod shapes;
mod world;

use rust_sgl::SGLContext;

fn main() {
    // A different world each run.
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |time| time.as_secs() as u32 % 100_000);
    let (scene, game) = game::Game::new(seed);
    SGLContext::new(scene, game, "Pebblefield")
        .with_pointer_lock()
        .run();
}
