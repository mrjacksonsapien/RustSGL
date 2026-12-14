//! Every picture in the game, drawn by code: small square "tiles" side by side
//! in one image (a texture atlas), because a mesh has a single texture.

use rust_sgl::{Color, Texture, Vector2};

/// Width and height of one tile, in pixels.
pub const TILE: usize = 16;

#[derive(Clone, Copy)]
pub enum Tile {
    GrassTop,
    GrassSide,
    Dirt,
    Stone,
    Sand,
    Bark,
    Rings,
    Leaves,
    Planks,
}

const TILES: [Tile; 9] = [
    Tile::GrassTop,
    Tile::GrassSide,
    Tile::Dirt,
    Tile::Stone,
    Tile::Sand,
    Tile::Bark,
    Tile::Rings,
    Tile::Leaves,
    Tile::Planks,
];

/// A number that looks random but is always the same for the same input.
pub fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut n = x
        .wrapping_mul(0x8DA6_B343)
        .wrapping_add(y.wrapping_mul(0xD816_3841))
        .wrapping_add(seed.wrapping_mul(0xCB1A_B31F));
    n = (n ^ (n >> 13)).wrapping_mul(0x5BD1_E995);
    n ^ (n >> 15)
}

/// The color of pixel `(x, y)` of a tile.
pub fn pixel(tile: Tile, x: usize, y: usize) -> Color {
    let noise = (hash(x as u32, y as u32, tile as u32 + 1) % 24) as i32 - 12;
    let grass = (92, 160, 72);
    let dirt = (134, 96, 66);
    let (r, g, b) = match tile {
        Tile::GrassTop => grass,
        // Grass hanging over the dirt, with a ragged lower edge.
        Tile::GrassSide if y < 3 + hash(x as u32, 0, 7) as usize % 3 => grass,
        Tile::GrassSide | Tile::Dirt => dirt,
        Tile::Stone if hash(x as u32 / 3, y as u32 / 2, 3).is_multiple_of(5) => (100, 100, 106),
        Tile::Stone => (128, 128, 132),
        Tile::Sand => (214, 198, 142),
        Tile::Bark if x % 5 < 2 => (84, 60, 38),
        Tile::Bark => (108, 80, 50),
        Tile::Rings if x.abs_diff(8).max(y.abs_diff(8)).is_multiple_of(3) => (108, 80, 50),
        Tile::Rings => (172, 136, 88),
        Tile::Leaves if hash(x as u32 / 2, y as u32 / 2, 9).is_multiple_of(4) => (38, 92, 40),
        Tile::Leaves => (56, 122, 52),
        // Four boards with dark seams.
        Tile::Planks if y % 4 == 3 || (x + y / 4 * 5).is_multiple_of(16) => (120, 88, 52),
        Tile::Planks => (176, 134, 80),
    };
    let channel = |c: i32| (c + noise).clamp(0, 255) as u8;
    Color::new(channel(r), channel(g), channel(b))
}

/// All tiles in one image.
pub fn atlas() -> Texture {
    Texture::from_fn(TILE * TILES.len(), TILE, |x, y| {
        pixel(TILES[x / TILE], x % TILE, y)
    })
}

/// UVs of a tile's corners: top-left, top-right, bottom-right, bottom-left.
pub fn corners(tile: Tile) -> [Vector2; 4] {
    let width = 1.0 / TILES.len() as f32;
    let left = tile as usize as f32 * width;
    let right = left + width;
    [
        Vector2::new(left, 0.0),
        Vector2::new(right, 0.0),
        Vector2::new(right, 1.0),
        Vector2::new(left, 1.0),
    ]
}
