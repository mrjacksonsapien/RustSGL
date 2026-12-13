//! Vectors and 4x4 matrices, written from scratch and following SGL's conventions.
//!
//! - A matrix is 16 numbers stored row by row.
//! - A vertex is a **row** vector on the left: `v' = v * M`.
//!   So `scale * rotation * translation` applies the scale first.
//! - Angles are in degrees.

use std::ops::Mul;

use wide::f32x4;

use crate::scene::Camera;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}

impl Vector2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

pub struct SGLMath;

impl SGLMath {
    pub fn deg_to_rad(degrees: f32) -> f32 {
        degrees.to_radians()
    }

    /// Cotangent of an angle given in degrees.
    pub fn cot(degrees: f32) -> f32 {
        1.0 / degrees.to_radians().tan()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix(pub [f32; 16]);

impl Matrix {
    pub const IDENTITY: Matrix = Matrix([
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]);

    /// The four rows as SIMD registers, ready to transform many vertices.
    #[inline]
    pub(crate) fn rows(&self) -> [f32x4; 4] {
        let m = &self.0;
        std::array::from_fn(|r| f32x4::from([m[r * 4], m[r * 4 + 1], m[r * 4 + 2], m[r * 4 + 3]]))
    }

    /// `vertex * self`.
    #[inline]
    pub fn multiply_matrix_with_vertex(&self, vertex: [f32; 4]) -> [f32; 4] {
        transform(&self.rows(), vertex)
    }

    pub fn create_translation_matrix(x: f32, y: f32, z: f32) -> Matrix {
        let mut m = Self::IDENTITY;
        m.0[12] = x;
        m.0[13] = y;
        m.0[14] = z;
        m
    }

    pub fn create_scale_matrix(x: f32, y: f32, z: f32) -> Matrix {
        let mut m = Self::IDENTITY;
        m.0[0] = x;
        m.0[5] = y;
        m.0[10] = z;
        m
    }

    /// Rotation around X.
    pub fn create_pitch_matrix(degrees: f32) -> Matrix {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Matrix([
            1.0, 0.0, 0.0, 0.0, //
            0.0, cos, -sin, 0.0, //
            0.0, sin, cos, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    /// Rotation around Y.
    pub fn create_yaw_matrix(degrees: f32) -> Matrix {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Matrix([
            cos, 0.0, sin, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            -sin, 0.0, cos, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    /// Rotation around Z.
    pub fn create_roll_matrix(degrees: f32) -> Matrix {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Matrix([
            cos, -sin, 0.0, 0.0, //
            sin, cos, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    /// Yaw, then pitch, then roll, as video game cameras usually do.
    pub fn create_euler_matrix(x: f32, y: f32, z: f32) -> Matrix {
        Self::create_yaw_matrix(y) * Self::create_pitch_matrix(x) * Self::create_roll_matrix(z)
    }

    pub fn create_transformation_matrix(
        position: Vector3,
        rotation: Vector3,
        scale: Vector3,
    ) -> Matrix {
        Self::create_scale_matrix(scale.x, scale.y, scale.z)
            * Self::create_euler_matrix(rotation.x, rotation.y, rotation.z)
            * Self::create_translation_matrix(position.x, position.y, position.z)
    }

    /// As in SGL, the camera position is **added** to every vertex.
    pub fn create_view_matrix(camera: &Camera) -> Matrix {
        let (p, o) = (camera.position, camera.orientation);
        Self::create_translation_matrix(p.x, p.y, p.z) * Self::create_euler_matrix(o.x, o.y, o.z)
    }

    /// SGL's projection: the camera looks toward +Z, `w` comes out as `-z`,
    /// and depth goes from 0 (near) to 1 (far) after dividing by `w`.
    pub fn create_projection_matrix(camera: &Camera, aspect_ratio: f32) -> Matrix {
        let cot = SGLMath::cot(camera.fov / 2.0);
        let (near, far) = (camera.near, camera.far);
        Matrix([
            cot / aspect_ratio,
            0.0,
            0.0,
            0.0, //
            0.0,
            cot,
            0.0,
            0.0, //
            0.0,
            0.0,
            -(far / (far - near)),
            -1.0, //
            0.0,
            0.0,
            (far * near) / (far - near),
            0.0,
        ])
    }
}

/// `v * M`, where `rows` are the rows of `M`.
///
/// Each output number is a column of `M` combined with `v`, so adding
/// `v.x * row0 + v.y * row1 + ...` computes all four at once.
#[inline]
pub(crate) fn transform(rows: &[f32x4; 4], v: [f32; 4]) -> [f32; 4] {
    let out = f32x4::splat(v[0]) * rows[0]
        + f32x4::splat(v[1]) * rows[1]
        + f32x4::splat(v[2]) * rows[2]
        + f32x4::splat(v[3]) * rows[3];
    out.to_array()
}

impl Mul for Matrix {
    type Output = Matrix;

    fn mul(self, rhs: Matrix) -> Matrix {
        let rows = rhs.rows();
        let mut out = [0.0; 16];
        for (i, row) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let a = &self.0[i * 4..i * 4 + 4];
            row.copy_from_slice(&transform(&rows, [a[0], a[1], a[2], a[3]]));
        }
        Matrix(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: [f32; 4], expected: [f32; 4]) {
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-4, "{actual:?} != {expected:?}");
        }
    }

    #[test]
    fn translation_moves_a_point() {
        let m = Matrix::create_translation_matrix(5.0, 6.0, 7.0);
        assert_close(
            m.multiply_matrix_with_vertex([1.0, 1.0, 1.0, 1.0]),
            [6.0, 7.0, 8.0, 1.0],
        );
    }

    #[test]
    fn transformation_scales_then_rotates_then_translates() {
        let m = Matrix::create_transformation_matrix(
            Vector3::new(10.0, 0.0, 0.0),
            Vector3::new(0.0, 90.0, 0.0),
            Vector3::new(2.0, 2.0, 2.0),
        );
        // Same numbers as sgl.js: (1,0,0) scales to (2,0,0), yaws to (0,0,2), then moves.
        assert_close(
            m.multiply_matrix_with_vertex([1.0, 0.0, 0.0, 1.0]),
            [10.0, 0.0, 2.0, 1.0],
        );
    }

    #[test]
    fn projection_maps_near_and_far_to_depth_zero_and_one() {
        let camera = Camera::new(0.5, 20.0, 90.0, Vector3::default(), Vector3::default());
        let p = Matrix::create_projection_matrix(&camera, 2.0);
        for (z, depth) in [(0.5, 0.0), (20.0, 1.0)] {
            let c = p.multiply_matrix_with_vertex([0.0, 0.0, z, 1.0]);
            assert!((c[3] + z).abs() < 1e-4);
            assert!((c[2] / c[3] - depth).abs() < 1e-4);
        }
    }

    #[test]
    fn aspect_ratio_only_changes_x() {
        let camera = Camera::new(0.1, 10.0, 90.0, Vector3::default(), Vector3::default());
        let p = Matrix::create_projection_matrix(&camera, 2.0);
        assert!((p.0[0] - 0.5).abs() < 1e-5);
        assert!((p.0[5] - 1.0).abs() < 1e-5);
    }
}
