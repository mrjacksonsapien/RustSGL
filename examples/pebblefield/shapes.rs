//! Building blocks for meshes.
//!
//! The game thinks in "game coordinates": +X right, +Y up, +Z forward. SGL's
//! world has +X left and +Y down, so [`to_engine`] flips both. Flipping two
//! axes is a half turn, not a mirror image, so triangles keep their winding.

use rust_sgl::{Color, Mesh, Triangle, Vector2, Vector3, Vertex};

pub fn to_engine(p: Vector3) -> Vector3 {
    Vector3::new(-p.x, -p.y, p.z)
}

/// `a + b * s`
pub fn along(a: Vector3, b: Vector3, s: f32) -> Vector3 {
    Vector3::new(a.x + b.x * s, a.y + b.y * s, a.z + b.z * s)
}

/// The six sides of a box: outward normal, then "right" and "up" as seen by
/// someone looking at that side from outside.
pub const SIDES: [[(f32, f32, f32); 3]; 6] = [
    [(0.0, 0.0, -1.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0)],
    [(0.0, 0.0, 1.0), (-1.0, 0.0, 0.0), (0.0, 1.0, 0.0)],
    [(1.0, 0.0, 0.0), (0.0, 0.0, 1.0), (0.0, 1.0, 0.0)],
    [(-1.0, 0.0, 0.0), (0.0, 0.0, -1.0), (0.0, 1.0, 0.0)],
    [(0.0, 1.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, 1.0)],
    [(0.0, -1.0, 0.0), (1.0, 0.0, 0.0), (0.0, 0.0, -1.0)],
];

fn vector((x, y, z): (f32, f32, f32)) -> Vector3 {
    Vector3::new(x, y, z)
}

/// Corners of one side of a box: top-left, top-right, bottom-right, bottom-left.
pub fn side_corners(center: Vector3, size: Vector3, side: usize) -> [Vector3; 4] {
    let [normal, right, up] = SIDES[side].map(vector);
    let half =
        |v: Vector3| Vector3::new(v.x * size.x / 2.0, v.y * size.y / 2.0, v.z * size.z / 2.0);
    let middle = along(center, half(normal), 1.0);
    [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
        .map(|(r, u)| along(along(middle, half(right), r), half(up), u))
}

#[derive(Default)]
pub struct Builder {
    pub vertices: Vec<Vertex>,
    pub triangles: Vec<Triangle>,
}

impl Builder {
    /// Adds a four-cornered face, given clockwise in game coordinates as seen
    /// from its front.
    pub fn quad(&mut self, corners: [Vector3; 4], color: Color, uvs: Option<[Vector2; 4]>) {
        let first = self.vertices.len();
        self.vertices
            .extend(corners.map(|p| Vertex::new(to_engine(p))));
        for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
            let mut triangle = Triangle::new(first + a, first + b, first + c, color);
            triangle.uvs = uvs.map(|uv| [uv[a], uv[b], uv[c]]);
            self.triangles.push(triangle);
        }
    }

    pub fn into_mesh(self) -> Mesh {
        Mesh::new(self.vertices, self.triangles, Vector3::default())
    }
}

/// A ball made of thousands of small flat triangles, centered on its own origin.
pub fn sphere(radius: f32, rings: usize, segments: usize, color: impl Fn(usize) -> Color) -> Mesh {
    let mut builder = Builder::default();
    let point = |ring: usize, segment: usize| {
        let down = std::f32::consts::PI * ring as f32 / rings as f32;
        let around = std::f32::consts::TAU * segment as f32 / segments as f32;
        Vector3::new(
            radius * down.sin() * around.cos(),
            radius * down.cos(),
            radius * down.sin() * around.sin(),
        )
    };
    for ring in 0..rings {
        for segment in 0..segments {
            builder.quad(
                [
                    point(ring, segment),
                    point(ring, segment + 1),
                    point(ring + 1, segment + 1),
                    point(ring + 1, segment),
                ],
                color(ring * segments + segment),
                None,
            );
        }
    }
    builder.into_mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every triangle's normal (from its corner order) must leave the solid.
    fn assert_outward(mesh: &Mesh) {
        for t in &mesh.triangles {
            let [a, b, c] = t.indices.map(|i| mesh.vertices[i].position);
            let u = Vector3::new(b.x - a.x, b.y - a.y, b.z - a.z);
            let v = Vector3::new(c.x - a.x, c.y - a.y, c.z - a.z);
            let n = Vector3::new(
                u.y * v.z - u.z * v.y,
                u.z * v.x - u.x * v.z,
                u.x * v.y - u.y * v.x,
            );
            // The triangles at a sphere's poles have no area.
            let length = n.x * n.x + n.y * n.y + n.z * n.z;
            if length > 1e-10 {
                let middle = Vector3::new(a.x + b.x + c.x, a.y + b.y + c.y, a.z + b.z + c.z);
                assert!(n.x * middle.x + n.y * middle.y + n.z * middle.z > 0.0);
            }
        }
    }

    #[test]
    fn boxes_and_spheres_face_outward() {
        let mut builder = Builder::default();
        for side in 0..6 {
            let size = Vector3::new(1.0, 2.0, 3.0);
            builder.quad(
                side_corners(Vector3::default(), size, side),
                Color::RED,
                None,
            );
        }
        assert_outward(&builder.into_mesh());
        assert_outward(&sphere(2.0, 12, 16, |_| Color::RED));
    }
}
