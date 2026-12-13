# AGENTS.md

Guide for anyone (human or AI agent) working in this repository.

## What this is

RustSGL is a Rust port of [SGL](https://github.com/mrjacksonsapien/SGL), a small JavaScript 3D engine that renders entirely on the CPU. The port has two goals, in this order:

1. **Much better performance** (compiled language, SIMD, later multithreading).
2. **New features**: color blending, lighting, textures.

The public interface should stay as close to SGL's as Rust reasonably allows: you build objects from `Vertex` and `Triangle`, bundle them in a `Mesh`, add meshes to a `Scene`, and view it through a `Camera`.

## Hard rules

- **Software rasterizer only.** No GPU and no graphics or rendering library (no wgpu, OpenGL, Vulkan, DirectX, Skia and so on).
- **3D math is written from scratch.** No linear algebra crate (no `glam`, `nalgebra`, `cgmath`).
- **OOP-style public API.** Data-oriented layouts are welcome *inside* the renderer, not forced on the user of the library.
- Allowed dependencies, and why:
  - `winit`: opens the window and delivers input.
  - `softbuffer`: copies a finished `u32` pixel array to the window. It draws nothing itself.
  - `wide`: portable SIMD number types. It contains no 3D math.
  - `rand`: only used by the placeholder noise renderer.
- Ask before adding any other dependency (likely candidates later: `rayon` for threads, `gilrs` for gamepads).

## Working with the owner

- The owner wants to **understand** the project: explain what you are doing and why, including the Rust concepts involved.
- Current phase (2026-12-13): **planning and documentation**. Ask before writing engine code.

## Current state

Early skeleton. A window opens and shows random noise; nothing 3D is drawn yet. The matrix code exists but is not called, and has bugs. See [docs/KNOWN_ISSUES.md](docs/KNOWN_ISSUES.md). The project had not been built or run at the time of writing (no Rust toolchain was found on the machine used for the review).

## Map

| Path | Content |
| --- | --- |
| `src/main.rs` | Empty demo app |
| `src/sgl/types.rs` | `Color`, `Vector3`, `Transform`, `Vertex`, `Triangle`, `Mesh`, `Camera`, `Scene` |
| `src/sgl/math.rs` | Matrix construction and vertex transform |
| `src/sgl/sgl.rs` | Window, event loop, input events, `SGLApp` trait, placeholder `Renderer` |
| [docs/SGL_REFERENCE.md](docs/SGL_REFERENCE.md) | How the original works and where each part lives in Rust |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Proposed design and the reasoning behind it |
| [docs/ROADMAP.md](docs/ROADMAP.md) | Build order and open decisions |
| [docs/KNOWN_ISSUES.md](docs/KNOWN_ISSUES.md) | Bugs found in review |

## The reference

SGL is one file of interest, `sgl.js`, plus the demo `script.js`. The docs here describe commit `7b0786b`. To read it, clone it **outside** this repository:

```powershell
gh repo clone mrjacksonsapien/SGL "$env:TEMP\sgl-ref"
```

## Commands

```powershell
cargo run --release
```

```powershell
cargo test
```

```powershell
cargo clippy
```

There are no tests yet. Always judge performance in `--release`; debug builds are many times slower.
