# Roadmap

## Done

- Library with SGL's objects and conventions, port of the demo.
- Pipeline: transform, cull, clip, fill with depth test.
- First optimizations: SIMD filling, threads, buffer reuse. See [ARCHITECTURE.md](ARCHITECTURE.md#performance).
- Lighting: one directional light, flat shading.
- Textures: perspective-correct, nearest pixel, BMP loading.
- Pebblefield, a small block sandbox (`cargo run --release --example pebblefield`).

## Next

| Step | Done when |
| --- | --- |
| Try the controls by hand and tune speed and sensitivity | Flying around feels like the SGL demo |
| Frame-rate limit (today the loop runs as fast as it can) | The demo does not keep a core busy for nothing |
| Color blending | Gradient triangle |
| Smooth lighting | A sphere without visible facets (normals per corner) |
| Smoother textures | Bilinear filtering and mipmaps: no blocks up close, no shimmer far away |

## Open questions

- Should a corrected coordinate system (+X right, +Y up) be offered as an option? SGL's is the default because it is the contract.
- Gamepad support, as in SGL's demo, needs a new dependency (`gilrs`). Wanted?
