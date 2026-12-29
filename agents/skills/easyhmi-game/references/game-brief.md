# Game Brief & Acceptance Template

Use a short structured brief before coding. Keep it in chat or in `scenes/<game>.json`.

## Brief fields

- **Title / one-line fantasy:** what the player feels in one sentence.
- **Genre / style / setting:** e.g. arcade-physics / vivid illustrated / backyard siege.
- **Target device:** `targets/rk3506/device-capability.json`.
- **Orientation & viewport:** default landscape 800x480; playfield 600x408 with 10px panel inset.
- **Core loop:** 10–30 second repeating action with clear feedback.
- **Controls:** touch first; state press/drag/release behavior and touch hit area.
- **Goals / failure:** what completes a level and what ends a run.
- **Progression:** levels, score, stars/bonus, retry/next behavior.
- **Onboarding:** first-second clarity; overlay copy; restart path.
- **Non-goals:** features explicitly out of MVP (e.g. multiplayer, accounts, networking, 3D).
- **Acceptance criteria:** deterministic unit tests, build, launch, visual check, input check, memory budget.

## Example acceptance checklist

- [ ] Scene JSON validates against the schema.
- [ ] Core crate unit tests pass (physics/rules/scoring/restart).
- [ ] ARM release build succeeds and binary is stripped.
- [ ] App launches with clean log on RK3506; VmRSS stays within budget.
- [ ] Title/overlay, play, pause/restart, win, fail and next level states work.
- [ ] Touch input (drag/swipe/button) responds visibly within ~30ms.
- [ ] Perimeter/corner objects are not clipped by borders.
