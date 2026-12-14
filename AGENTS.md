# AGENTS.md

Guide for anyone (human or AI agent) working in this repository.

## What this is

RustSGL is a Rust port of [SGL](https://github.com/mrjacksonsapien/SGL), a small JavaScript 3D engine that renders entirely on the CPU. The goals, in order:

1. **Much better performance** than SGL.
2. **The same interface and behaviour**: `Vertex` and `Triangle` make a `Mesh`, meshes go in a `Scene`, a `Camera` looks at it. A scene ported from SGL draws the same picture.
3. **New features**: lighting and textures (done), color blending (next). The project is a work in progress.

## Hard rules

- **Software rasterizer only.** No GPU and no graphics or rendering library (no wgpu, OpenGL, Vulkan, DirectX, Skia and so on).
- **3D math is written from scratch.** No linear algebra crate (no `glam`, `nalgebra`, `cgmath`).
- **SGL is the contract.** Keep its names, argument order and conventions (including [the odd ones](docs/SGL_REFERENCE.md#conventions-kept-from-sgl)). Fix plain bugs, and optimize freely inside.
- **OOP-style public API.** Data-oriented layouts belong inside the renderer.
- Allowed dependencies: `winit` (window and input), `softbuffer` (copies a finished pixel array to the window), `wide` (SIMD number types). Ask before adding any other.

## Working with the owner

The owner wants to **understand** the project: explain what you are doing and why, including the Rust concepts involved.

## Map

| Path | Content |
| --- | --- |
| `src/scene.rs` | `Color`, `Vertex`, `Triangle`, `Mesh`, `Cube`, `Camera`, `Scene`, `MeshId`, `DirectionalLight` |
| `src/texture.rs` | `Texture`, BMP loading, color shading |
| `src/math.rs` | `Vector2`, `Vector3`, `Matrix`, `SGLMath` |
| `src/render/mod.rs` | `Renderer`: transform, cull, project, thread split |
| `src/render/clip.rs` | Clipping |
| `src/render/raster.rs` | Triangle filling (SIMD) |
| `src/app.rs` | `SGLContext`, `SGLApp`, input events |
| `src/main.rs` | Port of SGL's demo |
| `examples/benchmark.rs` | Frame times without a window |
| `examples/lighting.rs` | Lit and textured cubes |
| `examples/pebblefield/` | A small block sandbox game built on the engine |
| [docs/SGL_REFERENCE.md](docs/SGL_REFERENCE.md) | How SGL maps to this code |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Design, reasons, measurements |
| [docs/ROADMAP.md](docs/ROADMAP.md) | What is next |
| [docs/KNOWN_ISSUES.md](docs/KNOWN_ISSUES.md) | Known gaps |

## Commands

```powershell
cargo run --release
```

```powershell
cargo test --release
```

```powershell
cargo clippy --all-targets
```

```powershell
cargo run --release --example benchmark
```

Judge performance in `--release` only, and measure before and after any optimization. Several "obvious" ones made things slower here (see [ARCHITECTURE.md](docs/ARCHITECTURE.md#performance)).

## Setup on Windows without Visual Studio

The GNU toolchain plus MinGW-w64 (which supplies the assembler that `dlltool` needs):

```powershell
winget install --id Rustlang.Rustup --exact --override "-y --default-host x86_64-pc-windows-gnu"
```

```powershell
winget install --id BrechtSanders.WinLibs.POSIX.UCRT --exact
```

Then open a new terminal.

## The reference

SGL's engine is `sgl.js`, its demo `script.js`. The docs describe commit `7b0786b`. Clone it **outside** this repository:

```powershell
gh repo clone mrjacksonsapien/SGL "$env:TEMP\sgl-ref"
```
