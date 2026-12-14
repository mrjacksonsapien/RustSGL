//! Images that can be put on triangles, and loading them from BMP files.

use std::{fmt, io, path::Path};

use crate::scene::Color;

/// Brightness that leaves a color unchanged.
pub(crate) const FULL_LIGHT: u32 = 256;

/// Darkens a `0x00RRGGBB` color: `light` goes from 0 (black) to [`FULL_LIGHT`].
///
/// Red and blue are multiplied in one go: there are 8 free bits above each of
/// them, so neither result spills into the other.
#[inline]
pub(crate) fn shade(color: u32, light: u32) -> u32 {
    let red_blue = ((color & 0xFF00FF) * light) >> 8;
    let green = ((color & 0x00FF00) * light) >> 8;
    (red_blue & 0xFF00FF) | (green & 0x00FF00)
}

/// An image. Share one between meshes with `Arc::new(texture)`.
pub struct Texture {
    width: usize,
    height: usize,
    /// `0x00RRGGBB`, row by row from the top.
    pixels: Vec<u32>,
}

/// Why a texture could not be loaded.
#[derive(Debug)]
pub enum TextureError {
    /// The file could not be read.
    Io(io::Error),
    /// The data is not a BMP this loader understands.
    Bmp(&'static str),
}

impl fmt::Display for TextureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "cannot read the file: {error}"),
            Self::Bmp(reason) => write!(f, "unsupported BMP: {reason}"),
        }
    }
}

impl std::error::Error for TextureError {}

/// Larger sides are refused, so a damaged file cannot ask for absurd memory.
const MAX_SIDE: usize = 16_384;

impl Texture {
    /// `pixels` go row by row, starting at the top-left.
    ///
    /// # Panics
    /// If a side is 0 or there are not exactly `width * height` pixels.
    pub fn new(width: usize, height: usize, pixels: &[Color]) -> Self {
        assert!(width > 0 && height > 0, "a texture cannot be empty");
        assert_eq!(pixels.len(), width * height, "pixel count");
        Self {
            width,
            height,
            pixels: pixels.iter().map(|c| c.to_u32()).collect(),
        }
    }

    /// Builds an image by asking for the color of each pixel.
    ///
    /// # Panics
    /// If a side is 0.
    pub fn from_fn(width: usize, height: usize, color: impl Fn(usize, usize) -> Color) -> Self {
        let color = &color;
        let pixels: Vec<Color> = (0..height)
            .flat_map(|y| (0..width).map(move |x| color(x, y)))
            .collect();
        Self::new(width, height, &pixels)
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Reads an uncompressed 24 or 32 bit BMP file. Transparency is ignored.
    pub fn load_bmp(path: impl AsRef<Path>) -> Result<Self, TextureError> {
        Self::from_bmp(&std::fs::read(path).map_err(TextureError::Io)?)
    }

    /// Like [`Texture::load_bmp`], for a file already in memory.
    pub fn from_bmp(data: &[u8]) -> Result<Self, TextureError> {
        use TextureError::Bmp;

        // BMP numbers are little-endian. `get` returns `None` past the end.
        let number = |at: usize, size: usize| -> Result<u32, TextureError> {
            let bytes = data
                .get(at..at + size)
                .ok_or(Bmp("the file is too short"))?;
            Ok(bytes.iter().rev().fold(0, |n, &b| n << 8 | u32::from(b)))
        };

        if !data.starts_with(b"BM") {
            return Err(Bmp("it does not start with \"BM\""));
        }
        let start = number(10, 4)? as usize;
        if number(14, 4)? < 40 {
            return Err(Bmp("the header is an old kind"));
        }
        let width = number(18, 4)? as i32;
        // Positive heights store the bottom row first, negative ones the top row.
        let height = number(22, 4)? as i32;
        let bits = number(28, 2)?;
        let compression = number(30, 4)?;

        // Compression 3 only says which bits hold which color. Accept it when
        // the answer is the usual one, as many programs write 32 bit files so.
        let plain = compression == 0
            || (compression == 3
                && bits == 32
                && number(54, 4)? == 0x00FF_0000
                && number(58, 4)? == 0x0000_FF00
                && number(62, 4)? == 0x0000_00FF);
        if !plain || (bits != 24 && bits != 32) {
            return Err(Bmp("only uncompressed 24 or 32 bit images are read"));
        }

        let top_down = height < 0;
        let (width, height) = (width.max(0) as usize, height.unsigned_abs() as usize);
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(Bmp("the size is out of range"));
        }

        let bytes_per_pixel = bits as usize / 8;
        // Every row is padded to a multiple of 4 bytes.
        let stride = (width * bytes_per_pixel).next_multiple_of(4);
        let rows = data
            .get(start..)
            .filter(|rows| rows.len() / stride >= height)
            .ok_or(Bmp("the pixel data is cut off"))?;

        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            let stored = if top_down { y } else { height - 1 - y };
            let row = &rows[stored * stride..][..width * bytes_per_pixel];
            // Pixels are stored blue, green, red.
            pixels.extend(
                row.chunks_exact(bytes_per_pixel)
                    .map(|p| Color::new(p[2], p[1], p[0]).to_u32()),
            );
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// The pixel nearest to `(u, v)`. The image repeats outside 0..1.
    #[inline]
    pub(crate) fn sample(&self, u: f32, v: f32) -> u32 {
        let x = wrap(u, self.width);
        let y = wrap(v, self.height);
        self.pixels[y * self.width + x]
    }
}

/// Which of `size` pixels the coordinate `t` falls on.
#[inline]
fn wrap(t: f32, size: usize) -> usize {
    let scaled = t * size as f32;
    // Round down. `as` rounds toward zero, which is up for negative numbers.
    let mut index = scaled as i32;
    if index as f32 > scaled {
        index = index.saturating_sub(1);
    }
    // Already in range for most pixels, which saves a division.
    if (index as u32) < size as u32 {
        index as usize
    } else {
        index.rem_euclid(size as i32) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A BMP with a 40 byte header. `rows` are the stored bytes, padding included.
    fn bmp(width: i32, height: i32, bits: u16, rows: &[u8]) -> Vec<u8> {
        let mut data = b"BM".to_vec();
        data.extend((54 + rows.len() as u32).to_le_bytes());
        data.extend([0; 4]);
        data.extend(54u32.to_le_bytes());
        data.extend(40u32.to_le_bytes());
        data.extend(width.to_le_bytes());
        data.extend(height.to_le_bytes());
        data.extend(1u16.to_le_bytes());
        data.extend(bits.to_le_bytes());
        data.extend([0; 24]);
        data.extend(rows);
        data
    }

    #[test]
    fn reads_bottom_up_rows_with_padding() {
        // Stored bottom row first; each row is 2 pixels * 3 bytes + 2 padding.
        let rows = [
            255, 0, 0, 255, 255, 255, 0, 0, // blue, white
            0, 0, 255, 0, 255, 0, 0, 0, // red, green
        ];
        let texture = Texture::from_bmp(&bmp(2, 2, 24, &rows)).unwrap();
        assert_eq!(texture.pixels, [0xFF0000, 0x00FF00, 0x0000FF, 0xFFFFFF]);
    }

    #[test]
    fn reads_top_down_32_bit() {
        let rows = [0, 0, 255, 9, 0, 255, 0, 9];
        let texture = Texture::from_bmp(&bmp(1, -2, 32, &rows)).unwrap();
        assert_eq!(texture.pixels, [0xFF0000, 0x00FF00]);
    }

    #[test]
    fn damaged_files_are_errors_not_panics() {
        let good = bmp(2, 2, 24, &[0; 16]);
        for length in 0..good.len() {
            assert!(Texture::from_bmp(&good[..length]).is_err(), "{length}");
        }
        for bad in [
            bmp(0, 2, 24, &[0; 16]),
            bmp(i32::MAX, i32::MIN, 32, &[0; 16]),
            bmp(2, 2, 8, &[0; 16]),
        ] {
            assert!(Texture::from_bmp(&bad).is_err());
        }
    }

    #[test]
    fn coordinates_repeat() {
        for (t, index) in [
            (0.0, 0),
            (0.99, 3),
            (1.0, 0),
            (-0.1, 3),
            (2.6, 2),
            (-1.0, 0),
        ] {
            assert_eq!(wrap(t, 4), index, "{t}");
        }
    }

    #[test]
    fn shading_scales_each_channel() {
        assert_eq!(shade(0xFF8040, FULL_LIGHT), 0xFF8040);
        assert_eq!(shade(0xFF8040, FULL_LIGHT / 2), 0x7F4020);
        assert_eq!(shade(0xFFFFFF, 0), 0);
    }
}
