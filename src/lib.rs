//! RustSGL: a software rasterizer with the interface of the original
//! [SGL](https://github.com/mrjacksonsapien/SGL).
//!
//! Objects (`Scene`, `Mesh`, `Vertex`, `Triangle`, `Camera`) are what you work with.
//! The [`Renderer`] copies them into flat lists every frame and does the fast work there.

pub mod app;
pub mod math;
pub mod render;
pub mod scene;
pub mod texture;

pub use app::{InputEvent, KeyCode, MouseButton, SGLApp, SGLContext};
pub use math::{Matrix, SGLMath, Vector2, Vector3};
pub use render::Renderer;
pub use scene::{Camera, Color, Cube, DirectionalLight, Mesh, MeshId, Scene, Triangle, Vertex};
pub use texture::{Texture, TextureError};
