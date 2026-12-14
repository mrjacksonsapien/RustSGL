//! Fills triangles, 8 pixels at a time, with a depth test.
//!
//! An "edge function" tells on which side of a triangle edge a pixel is. It is
//! a flat function of x and y (`a*x + b*y + c`), so moving one pixel to the
//! right only adds `a`. Depth behaves the same way.

use std::sync::Arc;

use wide::{CmpGe, CmpLt, f32x8};

use crate::texture::{Texture, shade};

const LANES: [f32; 8] = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];

/// Where a triangle's pixel colors come from.
#[derive(Clone, Copy)]
pub(crate) enum Paint {
    /// One color for every pixel, lighting already applied.
    Solid(u32),
    /// Position in the renderer's list of [`Textured`].
    Textured(u32),
}

/// What only textured triangles need. Kept apart so solid ones stay small.
pub(crate) struct Textured {
    /// `[a, b, c]` of `1/w`, `u/w` and `v/w`. Unlike `u` and `v` themselves,
    /// these change evenly across the screen, so perspective comes out right.
    pub planes: [[f32; 3]; 3],
    /// Smallest and largest `[u, v]` the pixels may use: the range of the
    /// corners, stopping just short of the largest. A pixel exactly on an edge
    /// would otherwise wrap around and show the opposite side of the image.
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    /// Position in the renderer's list of textures.
    pub texture: u32,
    /// Brightness, 0 to 256.
    pub light: u32,
}

/// A triangle already in pixel coordinates, ready to fill.
#[derive(Clone, Copy)]
pub(crate) struct ScreenTriangle {
    /// `[a, b, c]` of the three edge functions; all are >= 0 inside. Their x
    /// and y, like those of every `[a, b, c]` here, count from `(min_x, min_y)`.
    edges: [[f32; 3]; 3],
    /// `[a, b, c]` of the depth.
    depth: [f32; 3],
    /// Twice the triangle's size in pixels.
    area: f32,
    paint: Paint,
    min_x: usize,
    max_x: usize,
    pub min_y: usize,
    pub max_y: usize,
}

impl ScreenTriangle {
    /// Corners are `[x, y, depth]`. Returns `None` if no pixel can be covered.
    pub fn new(corners: [[f32; 3]; 3], paint: Paint, width: usize, height: usize) -> Option<Self> {
        let [p0, p1, p2] = corners;

        let low = |a: f32, b: f32, c: f32| a.min(b).min(c).floor().max(0.0) as usize;
        let high = |a: f32, b: f32, c: f32, limit: usize| {
            (a.max(b).max(c).ceil().max(0.0) as usize).min(limit)
        };
        let min_x = low(p0[0], p1[0], p2[0]);
        let max_x = high(p0[0], p1[0], p2[0], width);
        let min_y = low(p0[1], p1[1], p2[1]);
        let max_y = high(p0[1], p1[1], p2[1], height);
        if min_x >= max_x || min_y >= max_y {
            return None;
        }

        // From here on, positions are measured from the triangle's own top-left
        // pixel. Numbers stay small, which keeps thin triangles accurate:
        // measured from the screen's corner, their depth could come out so
        // wrong that they showed through walls.
        let relative = |p: [f32; 3]| [p[0] - min_x as f32, p[1] - min_y as f32, p[2]];
        let [p0, p1, p2] = [p0, p1, p2].map(relative);

        let edge = |from: [f32; 3], to: [f32; 3]| {
            [
                from[1] - to[1],
                to[0] - from[0],
                from[0] * to[1] - from[1] * to[0],
            ]
        };
        // Edge i is the one opposite corner i.
        let mut edges = [edge(p1, p2), edge(p2, p0), edge(p0, p1)];

        let area = (p1[0] - p0[0]) * (p2[1] - p0[1]) - (p1[1] - p0[1]) * (p2[0] - p0[0]);
        if area == 0.0 || !area.is_finite() {
            return None;
        }
        // Accept both windings, as SGL does.
        if area < 0.0 {
            edges = edges.map(|e| e.map(|v| -v));
        }
        let area = area.abs();

        let mut triangle = Self {
            edges,
            depth: [0.0; 3],
            area,
            paint,
            min_x,
            max_x,
            min_y,
            max_y,
        };
        triangle.depth = triangle.plane([p0[2], p1[2], p2[2]]);
        Some(triangle)
    }

    /// The `[a, b, c]` of a value given at the three corners: the corner values
    /// weighted by the edge functions.
    pub fn plane(&self, corners: [f32; 3]) -> [f32; 3] {
        let e = &self.edges;
        std::array::from_fn(|k| {
            (e[0][k] * corners[0] + e[1][k] * corners[1] + e[2][k] * corners[2]) / self.area
        })
    }

    /// Size of the rectangle around the triangle, used to estimate the work.
    pub fn bounds_area(&self) -> usize {
        (self.max_x - self.min_x) * (self.max_y - self.min_y)
    }

    /// Draws the part of the triangle that lies in the rows of this band.
    /// `color` and `depth` hold whole rows, starting at screen row `first_row`.
    pub fn draw(
        &self,
        color: &mut [u32],
        depth: &mut [f32],
        width: usize,
        first_row: usize,
        textured: &[Textured],
        textures: &[Arc<Texture>],
    ) {
        match self.paint {
            Paint::Solid(solid) => {
                self.scan(color, depth, width, first_row, |mut bits, colors, _, _| {
                    if bits == 0xFF {
                        colors.fill(solid);
                    } else {
                        while bits != 0 {
                            colors[bits.trailing_zeros() as usize] = solid;
                            bits &= bits - 1;
                        }
                    }
                });
            }
            Paint::Textured(index) => {
                let t = &textured[index as usize];
                let texture = &*textures[t.texture as usize];
                let lanes = f32x8::from(LANES);
                self.scan(color, depth, width, first_row, |mut bits, colors, x, y| {
                    let px = f32x8::splat(x as f32) + lanes;
                    let at = |f: [f32; 3]| {
                        px * f32x8::splat(f[0]) + f32x8::splat(f[1] * y as f32 + f[2])
                    };
                    let w = f32x8::splat(1.0) / at(t.planes[0]);
                    let within = |value: f32x8, n: usize| {
                        value
                            .min(f32x8::splat(t.uv_max[n]))
                            .max(f32x8::splat(t.uv_min[n]))
                            .to_array()
                    };
                    let u = within(at(t.planes[1]) * w, 0);
                    let v = within(at(t.planes[2]) * w, 1);
                    while bits != 0 {
                        let lane = bits.trailing_zeros() as usize;
                        colors[lane] = shade(texture.sample(u[lane], v[lane]), t.light);
                        bits &= bits - 1;
                    }
                });
            }
        }
    }

    /// Finds the visible pixels and updates their depth. `paint` gets them 8 at
    /// a time: which ones (one bit each), where to write, and the screen x and y
    /// of the first, counted from the triangle's own corner. It is a generic parameter, so each kind of paint gets its
    /// own compiled loop with no call overhead.
    #[inline(always)]
    fn scan(
        &self,
        color: &mut [u32],
        depth: &mut [f32],
        width: usize,
        first_row: usize,
        mut paint: impl FnMut(u32, &mut [u32], usize, usize),
    ) {
        let rows = depth.len() / width;
        let y_start = self.min_y.max(first_row);
        let y_end = self.max_y.min(first_row + rows);

        let lanes = f32x8::from(LANES);
        let zero = f32x8::splat(0.0);
        let eight = f32x8::splat(8.0);

        for y in y_start..y_end {
            // Like SGL, a pixel is sampled at its top-left corner.
            let py = (y - self.min_y) as f32;
            let at_start =
                |f: [f32; 3]| f32x8::splat(f[1] * py + f[2]) + lanes * f32x8::splat(f[0]);
            let mut e0 = at_start(self.edges[0]);
            let mut e1 = at_start(self.edges[1]);
            let mut e2 = at_start(self.edges[2]);
            let mut z = at_start(self.depth);
            let step0 = eight * f32x8::splat(self.edges[0][0]);
            let step1 = eight * f32x8::splat(self.edges[1][0]);
            let step2 = eight * f32x8::splat(self.edges[2][0]);
            let step_z = eight * f32x8::splat(self.depth[0]);

            let row = (y - first_row) * width;
            let depth_row = &mut depth[row + self.min_x..row + self.max_x];
            let color_row = &mut color[row + self.min_x..row + self.max_x];

            let mut entered = false;
            let chunks = depth_row.chunks_mut(8).zip(color_row.chunks_mut(8));
            for (chunk, (depths, colors)) in chunks.enumerate() {
                let inside = e0.simd_ge(zero) & e1.simd_ge(zero) & e2.simd_ge(zero);
                if inside.any() {
                    entered = true;
                    // The last chunk of a row can be shorter than 8 pixels.
                    let mut old = [f32::NEG_INFINITY; 8];
                    old[..depths.len()].copy_from_slice(depths);
                    let old = f32x8::from(old);

                    let visible = inside & z.simd_lt(old);
                    let bits = visible.to_bitmask();
                    if bits != 0 {
                        let new = visible.blend(z, old).to_array();
                        depths.copy_from_slice(&new[..depths.len()]);
                        paint(bits, colors, chunk * 8, y - self.min_y);
                    }
                } else if entered {
                    // A triangle covers one stretch per row: nothing further right.
                    break;
                }
                e0 += step0;
                e1 += step1;
                e2 += step2;
                z += step_z;
            }
        }
    }
}
