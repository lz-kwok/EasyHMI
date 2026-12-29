# 3C: Character, Camera, Control (Embedded Touch)

## Character
- Focal hero must read against backdrop at a glance: high-contrast silhouette, bright rim/highlight, expressive face (eyes/beak), strong primary hue.
- Give limited states: idle/aiming, flying/action, destroyed/celebrate. Telegraph next action with small anticipation (squash, glow, trajectory dots).

## Camera
- Fixed 2D camera for embedded MVP; no camera drift that hides targets.
- Use safe frame: playfield 600x408 inside 620x428 panel; keep 10px canvas inset so edge cells are never clipped by rounded borders.
- Optional subtle shake/flash for impact; never shake HUD text/buttons.

## Control (RK3506 5-inch touch)
- Touch input via LVGL evdev (`/dev/input/event0`), calibrated 0..799 x 0..479.
- Slingshot pattern: pointer down near hero/launcher area (generous hit radius ≥ 44px, e.g. 95px); drag clamps to max pull radius; show aim trajectory dots; release launches with velocity opposite drag.
- Swipe pattern: detect during PRESSING once movement exceeds ~26px; do not wait for release; latch one direction per gesture.
- Buttons: min 44x44px touch target, visible pressed state, clear labels/icons; avoid tiny hit zones.
- Poll evdev read timer at 8ms; avoid expensive work in input callback; queue UI events and consume in main loop.
- Cancel/fail gracefully: tiny drag cancels and resets hero; restart always available; no lost touches on overlay close.
