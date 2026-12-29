use angry_core::{AngryGame, SLING_ANCHOR};
fn main() {
    for (dx, dy) in [(-52.0f32, 34.0f32), (-48.0, 40.0), (-56.0, 28.0), (-44.0, 42.0), (-60.0, 20.0)] {
        let mut g = AngryGame::new();
        g.primary_action();
        g.pointer_down(SLING_ANCHOR.0, SLING_ANCHOR.1);
        g.drag_to(SLING_ANCHOR.0 + dx, SLING_ANCHOR.1 + dy);
        g.pointer_up(g.bird.x, g.bird.y);
        for _ in 0..160 { g.update(16); }
        println!("drag ({dx},{dy}) -> phase={:?} score={} pigs_alive={} blocks_alive={} birds_left={}",
            g.phase, g.score, g.alive_pigs(), g.blocks.iter().filter(|b| b.alive).count(), g.birds_left);
    }
    // Full level attempt: try a fixed sequence of shots.
    let mut g = AngryGame::new();
    g.primary_action();
    for shot in 0..3 {
        if g.phase != angry_core::Phase::Aiming { break; }
        let (dx,dy) = [(-52.0f32, 34.0f32), (-50.0, 36.0), (-48.0, 38.0)][shot];
        g.pointer_down(SLING_ANCHOR.0, SLING_ANCHOR.1);
        g.drag_to(SLING_ANCHOR.0 + dx, SLING_ANCHOR.1 + dy);
        g.pointer_up(g.bird.x, g.bird.y);
        for _ in 0..160 { g.update(16); if g.phase != angry_core::Phase::Flying && g.phase != angry_core::Phase::Aiming { break; } }
        println!("after shot {} phase={:?} score={} pigs={}", shot+1, g.phase, g.score, g.alive_pigs());
    }
}
