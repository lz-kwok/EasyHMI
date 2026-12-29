# Stylization & Visual Cohesion

## Style formula (pin before coding)
Example: **"vivid illustrated backyard siege, warm golden-hour sky, deep forest green and wood-brown structures, bright crimson hero, soft hand-painted highlights, subtle depth shadows"**.

Checklist:
1. Backdrop has lower contrast than playfield; playfield lower than hero + targets.
2. Limit palette: 1 sky gradient family, 2–3 structure materials (wood/ice/stone), 1–2 signal hues (hero red/orange, pig green).
3. Use material-specific cues: wood grain/nails, ice translucency/shine/cracks, stone bevel/speckles, pig snout/ears/eyes.
4. Add a focal hero with layered shading: outline, body gradient, belly patch, eyes with pupils/glints, beak, crest/tail.
5. Soft vignette/ambient particles add richness without hurting readability.
6. HUD lives in a separate dark-glass sidebar; don't cover playfield; use clear hierarchy (score > birds/level > hint).
7. Render at 800x480, XRGB8888; keep 10px inset around 600x408 playfield and verify corner/perimeter entities via snapshot.

## Embedded constraints
- No WebGL/GPU shaders; use software primitive renderer (circles/rects/gradients/particles) or LVGL widgets.
- Pre-render static backgrounds once; copy per frame; limit dynamic pixels/draw calls.
- Avoid unbounded strings/fonts; built-in Montserrat fonts + ASCII/LVGL symbols; prefer icons/symbols over CJK unless font asset shipped.
- Keep per-frame allocations zero or near-zero; reuse buffers.
