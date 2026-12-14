//! The objects you build a 3D world with.

use std::sync::Arc;

use crate::math::{Vector2, Vector3};
use crate::texture::Texture;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const RED: Color = Color::new(255, 0, 0);
    pub const GREEN: Color = Color::new(0, 255, 0);
    pub const BLUE: Color = Color::new(0, 0, 255);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Packed as `0x00RRGGBB`, the pixel format the window expects.
    pub const fn to_u32(self) -> u32 {
        (self.r as u32) << 16 | (self.g as u32) << 8 | self.b as u32
    }
}

/// A point of a mesh, in the mesh's local coordinates.
#[derive(Debug, Clone, Copy)]
pub struct Vertex {
    pub position: Vector3,
}

impl Vertex {
    pub const fn new(position: Vector3) -> Self {
        Self { position }
    }
}

/// Three vertices of the same mesh and one color.
///
/// SGL passes the vertex objects themselves. Here they are named by their index
/// in `Mesh::vertices`.
#[derive(Debug, Clone, Copy)]
pub struct Triangle {
    pub indices: [usize; 3],
    pub color: Color,
    /// Where each corner sits on the mesh's texture: `(0, 0)` is the image's
    /// top-left, `(1, 1)` its bottom-right, and values outside repeat it.
    /// Not part of SGL.
    pub uvs: Option<[Vector2; 3]>,
}

impl Triangle {
    pub const fn new(vertex1: usize, vertex2: usize, vertex3: usize, color: Color) -> Self {
        Self {
            indices: [vertex1, vertex2, vertex3],
            color,
            uvs: None,
        }
    }

    /// The same triangle, showing the mesh's texture instead of its color.
    ///
    /// UVs belong to the triangle's corners, not to the vertices, because faces
    /// that share a vertex usually need different ones there.
    pub const fn with_uvs(mut self, uvs: [Vector2; 3]) -> Self {
        self.uvs = Some(uvs);
        self
    }
}

type Act = Box<dyn FnMut(&mut Mesh, f32)>;

pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub triangles: Vec<Triangle>,
    pub position: Vector3,
    pub rotation: Vector3,
    pub scale: Vector3,
    /// Image shown by the triangles that have UVs. `Arc` lets many meshes share
    /// one image without copying it. Not part of SGL.
    pub texture: Option<Arc<Texture>>,
    act: Option<Act>,
}

impl Mesh {
    /// # Panics
    /// If a triangle names a vertex that does not exist.
    pub fn new(vertices: Vec<Vertex>, triangles: Vec<Triangle>, position: Vector3) -> Self {
        assert!(
            triangles
                .iter()
                .all(|t| t.indices.iter().all(|&i| i < vertices.len())),
            "a triangle refers to a vertex that does not exist"
        );
        Self {
            vertices,
            triangles,
            position,
            rotation: Vector3::new(0.0, 0.0, 0.0),
            scale: Vector3::new(1.0, 1.0, 1.0),
            texture: None,
            act: None,
        }
    }

    /// Per-frame behaviour, like SGL's `mesh.act = () => { ... }`.
    /// The closure receives the mesh and the frame time in seconds.
    pub fn set_act(&mut self, act: impl FnMut(&mut Mesh, f32) + 'static) {
        self.act = Some(Box::new(act));
    }

    /// Runs the behaviour set with [`Mesh::set_act`], if any.
    pub fn act(&mut self, delta_time: f32) {
        // Taken out while it runs, so the closure can borrow the mesh mutably.
        if let Some(mut act) = self.act.take() {
            act(self, delta_time);
            // Keep a replacement if the closure installed one.
            self.act.get_or_insert(act);
        }
    }
}

/// Template for a cube of side 2, the same as SGL's `Cube`.
pub struct Cube;

impl Cube {
    #[allow(clippy::new_ret_no_self)] // Reads like SGL's `new Cube(position)`.
    pub fn new(position: Vector3) -> Mesh {
        let vertices = [
            (-1.0, 1.0, -1.0),
            (1.0, 1.0, -1.0),
            (1.0, -1.0, -1.0),
            (-1.0, -1.0, -1.0),
            (-1.0, 1.0, 1.0),
            (1.0, 1.0, 1.0),
            (1.0, -1.0, 1.0),
            (-1.0, -1.0, 1.0),
        ]
        .map(|(x, y, z)| Vertex::new(Vector3::new(x, y, z)))
        .to_vec();

        let (red, green, blue) = (Color::RED, Color::GREEN, Color::BLUE);
        let triangles = [
            (0, 1, 2, blue),
            (0, 2, 3, blue),
            (6, 5, 4, blue),
            (7, 6, 4, blue),
            (5, 1, 0, red),
            (4, 5, 0, red),
            (3, 2, 6, red),
            (3, 6, 7, red),
            (3, 4, 0, green),
            (4, 3, 7, green),
            (1, 5, 6, green),
            (6, 2, 1, green),
        ]
        .map(|(a, b, c, color)| Triangle::new(a, b, c, color))
        .to_vec();

        Mesh::new(vertices, triangles, position)
    }

    /// A [`Cube`] with the whole texture upright on each of its six faces.
    /// Not part of SGL.
    pub fn textured(position: Vector3, texture: Arc<Texture>) -> Mesh {
        let mut mesh = Cube::new(position);
        for triangle in &mut mesh.triangles {
            let corners = triangle.indices.map(|i| mesh.vertices[i].position);
            triangle.uvs = Some(face_uvs(corners));
        }
        mesh.texture = Some(texture);
        mesh
    }
}

/// UVs for a triangle lying on a face of [`Cube`], with the image upright when
/// seen from outside. In SGL's world +Y is down and +X shows on the left.
fn face_uvs(corners: [Vector3; 3]) -> [Vector2; 3] {
    let [a, b, c] = corners;
    // All corners of a face share one coordinate (-1 or 1), which names the face.
    corners.map(|p| {
        let (right, down) = if a.x == b.x && b.x == c.x {
            (-a.x * p.z, p.y)
        } else if a.y == b.y && b.y == c.y {
            (-p.x, a.y * p.z)
        } else {
            (a.z * p.x, p.y)
        };
        Vector2::new(0.5 + 0.5 * right, 0.5 + 0.5 * down)
    })
}

/// Light arriving from one direction everywhere, like sunlight. Not part of SGL.
///
/// Each triangle gets one brightness, from how directly it faces the light:
/// `ambient + diffuse * facing`, at most 1 (the triangle's own colors).
/// It casts no shadows.
#[derive(Debug, Clone, Copy)]
pub struct DirectionalLight {
    /// The way the light travels, in world coordinates. Any length above 0.
    /// Remember that +Y is down, so light from above has a positive `y`.
    pub direction: Vector3,
    /// Brightness of triangles the light does not reach, from 0 to 1.
    pub ambient: f32,
    /// Brightness added to a triangle that faces the light head on.
    pub diffuse: f32,
}

impl DirectionalLight {
    /// A light with a dim ambient part, so that no side is pitch black.
    pub const fn new(direction: Vector3) -> Self {
        Self {
            direction,
            ambient: 0.2,
            diffuse: 0.8,
        }
    }
}

/// Follows SGL's conventions: the camera looks toward +Z, +X shows on the left,
/// +Y points down, and `position` is added to the world (so it is the negated
/// location of the eye).
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    /// Closest visible distance. Must be above 0.
    pub near: f32,
    /// Farthest visible distance. Must be above `near`.
    pub far: f32,
    /// Vertical field of view in degrees.
    pub fov: f32,
    pub position: Vector3,
    pub orientation: Vector3,
}

impl Camera {
    pub const fn new(
        near: f32,
        far: f32,
        fov: f32,
        position: Vector3,
        orientation: Vector3,
    ) -> Self {
        Self {
            near,
            far,
            fov,
            position,
            orientation,
        }
    }
}

/// Ticket for a mesh that belongs to a [`Scene`]. It stays valid when other
/// meshes are removed, and stops working once its own mesh is removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshId {
    slot: usize,
    generation: u32,
}

struct Slot {
    generation: u32,
    mesh: Option<Mesh>,
}

pub struct Scene {
    pub current_camera: Camera,
    /// `None`, the default, shows every color as it is, like SGL.
    pub light: Option<DirectionalLight>,
    /// Color where no triangle is drawn. Black by default, like SGL.
    pub background: Color,
    slots: Vec<Slot>,
}

impl Scene {
    pub fn new(camera: Camera) -> Self {
        Self {
            current_camera: camera,
            light: None,
            background: Color::new(0, 0, 0),
            slots: Vec::new(),
        }
    }

    /// Moves the mesh into the scene and returns its ticket.
    pub fn add(&mut self, mesh: Mesh) -> MeshId {
        let slot = match self.slots.iter().position(|s| s.mesh.is_none()) {
            Some(free) => free,
            None => {
                self.slots.push(Slot {
                    generation: 0,
                    mesh: None,
                });
                self.slots.len() - 1
            }
        };
        self.slots[slot].mesh = Some(mesh);
        MeshId {
            slot,
            generation: self.slots[slot].generation,
        }
    }

    /// Takes the mesh back out of the scene.
    pub fn remove(&mut self, id: MeshId) -> Option<Mesh> {
        let slot = self.slots.get_mut(id.slot)?;
        if slot.generation != id.generation {
            return None;
        }
        let mesh = slot.mesh.take()?;
        slot.generation += 1;
        Some(mesh)
    }

    pub fn mesh(&self, id: MeshId) -> Option<&Mesh> {
        let slot = self.slots.get(id.slot)?;
        slot.mesh
            .as_ref()
            .filter(|_| slot.generation == id.generation)
    }

    pub fn mesh_mut(&mut self, id: MeshId) -> Option<&mut Mesh> {
        let slot = self.slots.get_mut(id.slot)?;
        slot.mesh
            .as_mut()
            .filter(|_| slot.generation == id.generation)
    }

    pub fn meshes(&self) -> impl Iterator<Item = &Mesh> {
        self.slots.iter().filter_map(|s| s.mesh.as_ref())
    }

    /// Runs every mesh's behaviour. [`SGLContext`](crate::SGLContext) calls this each frame.
    pub fn act(&mut self, delta_time: f32) {
        for mesh in self.slots.iter_mut().filter_map(|s| s.mesh.as_mut()) {
            mesh.act(delta_time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        let zero = Vector3::default();
        Scene::new(Camera::new(0.1, 10.0, 90.0, zero, zero))
    }

    #[test]
    fn ids_survive_removal_of_other_meshes_and_stale_ids_fail() {
        let mut scene = scene();
        let a = scene.add(Cube::new(Vector3::new(1.0, 0.0, 0.0)));
        let b = scene.add(Cube::new(Vector3::new(2.0, 0.0, 0.0)));

        assert!(scene.remove(a).is_some());
        assert_eq!(scene.mesh(b).unwrap().position.x, 2.0);

        let c = scene.add(Cube::new(Vector3::new(3.0, 0.0, 0.0)));
        assert!(scene.mesh(a).is_none());
        assert!(scene.remove(a).is_none());
        assert_eq!(scene.mesh(c).unwrap().position.x, 3.0);
    }

    #[test]
    fn act_runs_every_frame() {
        let mut scene = scene();
        let mut cube = Cube::new(Vector3::default());
        cube.set_act(|mesh, dt| mesh.rotation.x += 100.0 * dt);
        let id = scene.add(cube);

        scene.act(0.5);
        scene.act(0.5);
        assert_eq!(scene.mesh(id).unwrap().rotation.x, 100.0);
    }
}
