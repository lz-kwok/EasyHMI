# Game Feel & Juice (Embedded Budget)

Game feel is mostly **feedback latency, anticipation, and impact confirmation**, not visual complexity.

## High-value, low-cost techniques
- **Immediate response:** update aim preview/drag position on every pointer event; never wait for release.
- **Anticipation:** trajectory dots while dragging; pulse/glow on active target or hero; pre-launch tension.
- **Impact confirmation:**
  - particle burst colored by material (wood splinters, ice shards, stone grit, green pig pop)
  - expanding shockwave ring / short additive flash
  - brief screen-side flash or subtle camera shake (keep HUD stable)
  - score increments visibly; level-clear bonus callout
- **Timing/cadence:** fixed physics step (e.g. 1/120s) with frame-rate independent update; render at ~30fps to protect CPU on Cortex-A7.
- **Pacing:** first actionable moment within 1–2s; first win/loss within a short attempt; speed/level ramp explicit.
- **Failure clarity:** show GAME OVER/LEVEL FAILED with reason hint and single-tap retry.

## Budget guardrails
- Particle pool bounded (< ~150 particles); avoid full-screen blur/expensive shadows in per-frame software rendering.
- No audio required for first embedded pass unless audio device/route is verified; reserve audio hooks for later.
- Use deterministic core events (`BlockDestroyed`, `PigDestroyed`, `Impact`, `LevelClear`) to drive FX rather than random visual hacks.
