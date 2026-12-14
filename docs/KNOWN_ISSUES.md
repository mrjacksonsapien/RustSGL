# Known issues

- **Keyboard and mouse control are untested.** The window, drawing, minimize, restore and close were checked on Windows; input was not.
- **No frame-rate limit.** The loop redraws as fast as it can, so it uses CPU even when nothing changes.
- **No gamepad.** The controller events exist but are never sent.
- **Only Windows has been run.** macOS and Linux are untested.
- **Threads are started every frame.** A pool that stays alive would cost less.
- **A shared edge may be drawn by both triangles.** Harmless with solid colors, but it will matter for transparency.
- **A stray pixel can show through where two triangles meet**, very rarely, because the filler works in floating point. Fixed-point edge functions would cure it.
- **Textures are unfiltered.** Up close they look blocky, far away they shimmer.
- **Lighting is flat**, one brightness per triangle, and nothing casts a shadow.
- **Textured triangles fill about 4 to 5 times slower than solid ones**, mostly the per-pixel division and image lookup.
