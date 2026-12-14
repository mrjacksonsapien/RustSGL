//! The grid of blocks: generating it, turning it into triangles, and finding
//! the block you are looking at.

use rust_sgl::{Color, Vector3};

use crate::art::{self, Tile, hash};
use crate::shapes::{Builder, SIDES, side_corners};

/// Blocks along X and along Z.
pub const SIZE: i32 = 20;
/// Blocks upward.
pub const HEIGHT: i32 = 16;

pub type Cell = (i32, i32, i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    Air,
    Grass,
    Dirt,
    Stone,
    Sand,
    Log,
    Leaves,
    Planks,
}

impl Block {
    /// The image on the given side (an index into [`SIDES`]).
    pub fn tile(self, side: usize) -> Tile {
        const TOP: usize = 4;
        const BOTTOM: usize = 5;
        match (self, side) {
            (Block::Grass, TOP) => Tile::GrassTop,
            (Block::Grass, BOTTOM) | (Block::Dirt, _) => Tile::Dirt,
            (Block::Grass, _) => Tile::GrassSide,
            (Block::Stone, _) => Tile::Stone,
            (Block::Sand, _) => Tile::Sand,
            (Block::Log, TOP | BOTTOM) => Tile::Rings,
            (Block::Log, _) => Tile::Bark,
            (Block::Leaves, _) => Tile::Leaves,
            (Block::Planks | Block::Air, _) => Tile::Planks,
        }
    }
}

pub struct World {
    blocks: Vec<Block>,
}

/// Smooth random hills: random heights on a coarse grid, blended in between.
fn noise(x: f32, z: f32, seed: u32) -> f32 {
    let (x0, z0) = (x.floor(), z.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, tz) = (ease(x - x0), ease(z - z0));
    let corner =
        |dx: u32, dz: u32| (hash(x0 as u32 + dx, z0 as u32 + dz, seed) % 1000) as f32 / 1000.0;
    let near = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * tx;
    let far = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * tx;
    near + (far - near) * tz
}

impl World {
    pub fn empty() -> Self {
        Self {
            blocks: vec![Block::Air; (SIZE * HEIGHT * SIZE) as usize],
        }
    }

    pub fn generate(seed: u32) -> Self {
        let mut world = Self::empty();
        for x in 0..SIZE {
            for z in 0..SIZE {
                let (fx, fz) = (x as f32, z as f32);
                let hills = noise(fx / 7.0, fz / 7.0, seed) * 6.0;
                let bumps = noise(fx / 3.0, fz / 3.0, seed + 1) * 1.5;
                let top = 1 + (hills + bumps) as i32;
                for y in 0..=top {
                    let block = if y + 2 < top {
                        Block::Stone
                    } else if top <= 2 {
                        Block::Sand
                    } else if y < top {
                        Block::Dirt
                    } else {
                        Block::Grass
                    };
                    world.set((x, y, z), block);
                }
            }
        }
        // A few trees, away from the edges so their leaves fit.
        for n in 0..6 {
            let x = 2 + (hash(n, 0, seed) % (SIZE as u32 - 4)) as i32;
            let z = 2 + (hash(n, 1, seed) % (SIZE as u32 - 4)) as i32;
            world.plant_tree(x, z);
        }
        world
    }

    fn plant_tree(&mut self, x: i32, z: i32) {
        let ground = self.surface(x, z);
        if self.get((x, ground - 1, z)) != Block::Grass || ground + 6 >= HEIGHT {
            return;
        }
        for dx in -2..=2_i32 {
            for dz in -2..=2_i32 {
                for dy in 3..=5 {
                    let reach = if dy == 5 { 1 } else { 2 };
                    let corner = dx.abs() == reach && dz.abs() == reach;
                    if dx.abs() <= reach && dz.abs() <= reach && !corner {
                        let cell = (x + dx, ground + dy, z + dz);
                        if self.get(cell) == Block::Air {
                            self.set(cell, Block::Leaves);
                        }
                    }
                }
            }
        }
        for dy in 0..5 {
            self.set((x, ground + dy, z), Block::Log);
        }
    }

    fn index((x, y, z): Cell) -> Option<usize> {
        let inside = (0..SIZE).contains(&x) && (0..HEIGHT).contains(&y) && (0..SIZE).contains(&z);
        inside.then(|| ((y * SIZE + z) * SIZE + x) as usize)
    }

    /// Cells outside the world are air.
    pub fn get(&self, cell: Cell) -> Block {
        Self::index(cell).map_or(Block::Air, |i| self.blocks[i])
    }

    /// Does nothing outside the world.
    pub fn set(&mut self, cell: Cell, block: Block) {
        if let Some(i) = Self::index(cell) {
            self.blocks[i] = block;
        }
    }

    /// What the player cannot walk through: blocks, plus invisible walls around
    /// the world and an unbreakable floor below it.
    pub fn solid(&self, (x, y, z): Cell) -> bool {
        !(0..SIZE).contains(&x)
            || !(0..SIZE).contains(&z)
            || y < 0
            || self.get((x, y, z)) != Block::Air
    }

    /// Height of the first free space above the highest block of a column.
    pub fn surface(&self, x: i32, z: i32) -> i32 {
        (0..HEIGHT)
            .rev()
            .find(|&y| self.get((x, y, z)) != Block::Air)
            .map_or(0, |y| y + 1)
    }

    /// Triangles for the block sides that touch air. Sides buried between two
    /// blocks can never be seen, and they are most of them.
    pub fn build(&self) -> Builder {
        let mut builder = Builder::default();
        let white = Color::new(255, 255, 255);
        for y in 0..HEIGHT {
            for z in 0..SIZE {
                for x in 0..SIZE {
                    let block = self.get((x, y, z));
                    if block == Block::Air {
                        continue;
                    }
                    let center = Vector3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
                    for (side, [(nx, ny, nz), ..]) in SIDES.into_iter().enumerate() {
                        let next = (x + nx as i32, y + ny as i32, z + nz as i32);
                        // The underside of the world is never visible.
                        if self.get(next) != Block::Air || next.1 < 0 {
                            continue;
                        }
                        let size = Vector3::new(1.0, 1.0, 1.0);
                        builder.quad(
                            side_corners(center, size, side),
                            white,
                            Some(art::corners(block.tile(side))),
                        );
                    }
                }
            }
        }
        builder
    }

    /// Follows a ray from `eye` cell by cell. Returns the first block it meets
    /// and the cell it was in just before (where a new block would go).
    /// `direction` must have length 1.
    pub fn raycast(&self, eye: Vector3, direction: Vector3, reach: f32) -> Option<(Cell, Cell)> {
        let origin = [eye.x, eye.y, eye.z];
        let direction = [direction.x, direction.y, direction.z];
        let mut cell = origin.map(|v| v.floor() as i32);
        let step = direction.map(|d| if d < 0.0 { -1 } else { 1 });
        // Distance along the ray between two walls of the grid, per axis...
        let gap = direction.map(|d| (1.0 / d).abs());
        // ...and to the first one.
        let mut next: [f32; 3] = std::array::from_fn(|a| {
            if direction[a] == 0.0 {
                return f32::INFINITY;
            }
            let wall = cell[a] + i32::from(step[a] > 0);
            (wall as f32 - origin[a]) / direction[a]
        });
        loop {
            let previous = (cell[0], cell[1], cell[2]);
            // Cross whichever wall comes first.
            let axis = (0..3).min_by(|&a, &b| next[a].total_cmp(&next[b]))?;
            if next[axis] > reach {
                return None;
            }
            cell[axis] += step[axis];
            next[axis] += gap[axis];
            let current = (cell[0], cell[1], cell[2]);
            if self.get(current) != Block::Air {
                return Some((current, previous));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_exposed_sides_become_triangles() {
        let mut world = World::empty();
        world.set((5, 5, 5), Block::Stone);
        assert_eq!(world.build().triangles.len(), 12);
        world.set((6, 5, 5), Block::Stone);
        assert_eq!(world.build().triangles.len(), 20);
    }

    #[test]
    fn raycast_finds_the_block_and_the_cell_before_it() {
        let mut world = World::empty();
        world.set((5, 5, 8), Block::Stone);
        let eye = Vector3::new(5.5, 5.5, 5.5);
        let ahead = Vector3::new(0.0, 0.0, 1.0);
        assert_eq!(world.raycast(eye, ahead, 5.0), Some(((5, 5, 8), (5, 5, 7))));
        assert_eq!(world.raycast(eye, ahead, 2.0), None);
        assert_eq!(world.raycast(eye, Vector3::new(0.0, 1.0, 0.0), 20.0), None);
    }

    #[test]
    fn every_column_of_a_generated_world_has_ground() {
        for seed in 0..20 {
            let world = World::generate(seed);
            for x in 0..SIZE {
                for z in 0..SIZE {
                    assert!((2..HEIGHT).contains(&world.surface(x, z)));
                }
            }
        }
    }
}
