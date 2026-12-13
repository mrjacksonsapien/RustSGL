//! Fills triangles, 8 pixels at a time, with a depth test.
//!
//! An "edge function" tells on which side of a triangle edge a pixel is. It is
//! a flat function of x and y (`a*x + b*y + c`), so moving one pixel to the
//! right only adds `a`. Depth behaves the same way.

use wide::{CmpGe, CmpLt, f32x8};

/// A triangle already in pixel coordinates, ready to fill.
#[derive(Clone, Copy)]
pub(crate) struct ScreenTriangle {
    /// `[a, b, c]` of the three edge functions; all are >= 0 inside.
    edges: [[f32; 3]; 3],
    /// `[a, b, c]` of the depth.
    depth: [f32; 3],
    color: u32,
    min_x: usize,
    max_x: usize,
    pub min_y: usize,
    pub max_y: usize,
}

impl ScreenTriangle {
    /// Corners are `[x, y, depth]`. Returns `None` if no pixel can be covered.
    pub fn new(corners: [[f32; 3]; 3], color: u32, width: usize, height: usize) -> Option<Self> {
        let [p0, p1, p2] = corners;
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

        // Depth is the corner depths weighted by the edge functions.
        let depth = std::array::from_fn(|k| {
            (edges[0][k] * p0[2] + edges[1][k] * p1[2] + edges[2][k] * p2[2]) / area
        });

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

        Some(Self {
            edges,
            depth,
            color,
            min_x,
            max_x,
            min_y,
            max_y,
        })
    }

    /// Size of the rectangle around the triangle, used to estimate the work.
    pub fn bounds_area(&self) -> usize {
        (self.max_x - self.min_x) * (self.max_y - self.min_y)
    }

    /// Draws the part of the triangle that lies in the rows of this band.
    /// `color` and `depth` hold whole rows, starting at screen row `first_row`.
    pub fn draw(&self, color: &mut [u32], depth: &mut [f32], width: usize, first_row: usize) {
        let rows = depth.len() / width;
        let y_start = self.min_y.max(first_row);
        let y_end = self.max_y.min(first_row + rows);

        const LANES: [f32; 8] = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        let lanes = f32x8::from(LANES);
        let zero = f32x8::splat(0.0);
        let eight = f32x8::splat(8.0);

        // Like SGL, a pixel is sampled at its top-left corner.
        let start_x = self.min_x as f32;

        for y in y_start..y_end {
            let py = y as f32;
            let at_start = |f: [f32; 3]| {
                f32x8::splat(f[0] * start_x + f[1] * py + f[2]) + lanes * f32x8::splat(f[0])
            };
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
            for (depths, colors) in depth_row.chunks_mut(8).zip(color_row.chunks_mut(8)) {
                let inside = e0.simd_ge(zero) & e1.simd_ge(zero) & e2.simd_ge(zero);
                if inside.any() {
                    entered = true;
                    // The last chunk of a row can be shorter than 8 pixels.
                    let mut old = [f32::NEG_INFINITY; 8];
                    old[..depths.len()].copy_from_slice(depths);
                    let old = f32x8::from(old);

                    let visible = inside & z.simd_lt(old);
                    let mut bits = visible.to_bitmask();
                    if bits != 0 {
                        let new = visible.blend(z, old).to_array();
                        depths.copy_from_slice(&new[..depths.len()]);
                        if bits == 0xFF {
                            colors.fill(self.color);
                        } else {
                            while bits != 0 {
                                colors[bits.trailing_zeros() as usize] = self.color;
                                bits &= bits - 1;
                            }
                        }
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
