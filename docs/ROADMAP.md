# Roadmap

## Done

- Library with SGL's objects and conventions, port of the demo.
- Pipeline: transform, cull, clip, fill with depth test.
- First optimizations: SIMD filling, threads, buffer reuse. See [ARCHITECTURE.md](ARCHITECTURE.md#performance).

## Next

| Step | Done when |
| --- | --- |
| Try the controls by hand and tune speed and sensitivity | Flying around feels like the SGL demo |
| Frame-rate limit (today the loop runs as fast as it can) | The demo does not keep a core busy for nothing |
| Color blending | Gradient triangle |
| Lighting | Shaded cube with one directional light |
| Textures | Textured cube without perspective distortion |

## Open questions

- Should a corrected coordinate system (+X right, +Y up) be offered as an option? SGL's is the default because it is the contract.
- Gamepad support, as in SGL's demo, needs a new dependency (`gilrs`). Wanted?
