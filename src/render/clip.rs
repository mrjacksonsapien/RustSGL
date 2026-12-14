//! Cuts triangles to the part the camera can see (Sutherland–Hodgman).
//!
//! In SGL's clip space `w` is negative in front of the camera. Each plane below
//! keeps the points where `dot(plane, point) >= 0`.

const PLANES: [[f32; 4]; 6] = [
    [1.0, 0.0, 0.0, -1.0],  // x >= w
    [-1.0, 0.0, 0.0, -1.0], // x <= -w
    [0.0, 1.0, 0.0, -1.0],  // y >= w
    [0.0, -1.0, 0.0, -1.0], // y <= -w
    [0.0, 0.0, 1.0, -1.0],  // not beyond far
    [0.0, 0.0, -1.0, 0.0],  // not closer than near
];

/// A triangle gains at most one corner per plane.
const MAX_CORNERS: usize = 3 + PLANES.len();

/// Only the first four numbers of `v` are its position.
#[inline]
fn distance<const N: usize>(plane: &[f32; 4], v: &[f32; N]) -> f32 {
    plane[0] * v[0] + plane[1] * v[1] + plane[2] * v[2] + plane[3] * v[3]
}

/// One bit per plane the point is outside of.
#[inline]
pub(crate) fn outcode(v: &[f32; 4]) -> u8 {
    let mut code = 0;
    for (i, plane) in PLANES.iter().enumerate() {
        code |= u8::from(distance(plane, v) < 0.0) << i;
    }
    code
}

pub(crate) struct Polygon<const N: usize> {
    pub corners: [[f32; N]; MAX_CORNERS],
    pub len: usize,
}

/// Clips against the planes named in `planes` (bits as in [`outcode`]).
/// The corners keep their order, so the winding is preserved.
///
/// A corner is `[x, y, z, w]` followed by any values that change evenly across
/// the triangle (texture coordinates), which are cut along with the position.
/// `N` is a "const generic": the compiler builds one version per corner size.
pub(crate) fn clip<const N: usize>(triangle: [[f32; N]; 3], planes: u8) -> Polygon<N> {
    let mut input = Polygon {
        corners: [[0.0; N]; MAX_CORNERS],
        len: 3,
    };
    input.corners[..3].copy_from_slice(&triangle);

    for (i, plane) in PLANES.iter().enumerate() {
        if planes & (1 << i) == 0 {
            continue;
        }
        let mut output = Polygon {
            corners: [[0.0; N]; MAX_CORNERS],
            len: 0,
        };
        let mut push = |v: [f32; N]| {
            // The limit cannot be reached in exact math; this guards rounding.
            if output.len < MAX_CORNERS {
                output.corners[output.len] = v;
                output.len += 1;
            }
        };
        for k in 0..input.len {
            let a = input.corners[k];
            let b = input.corners[(k + 1) % input.len];
            let (da, db) = (distance(plane, &a), distance(plane, &b));
            if da >= 0.0 {
                push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                let t = da / (da - db);
                push(std::array::from_fn(|n| a[n] + t * (b[n] - a[n])));
            }
        }
        input = output;
        if input.len < 3 {
            break;
        }
    }
    input
}
