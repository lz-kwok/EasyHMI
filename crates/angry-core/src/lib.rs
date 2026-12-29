//! Pure deterministic physics + level logic for ANGRY BIRDS: SLINGSHOT STRIKE.
//! No LVGL / hardware dependencies so it can be unit-tested on the host and reused by PC/embedded targets.

use std::f32::consts::PI;

pub const WORLD_W: f32 = 600.0;
pub const WORLD_H: f32 = 408.0;
pub const GROUND_Y: f32 = 356.0;
pub const SLING_ANCHOR: (f32, f32) = (92.0, 272.0);
pub const MAX_DRAG: f32 = 64.0;
pub const LAUNCH_POWER: f32 = 9.2;
pub const BIRD_RADIUS: f32 = 13.0;

const GRAVITY: f32 = 900.0;
const FIXED_DT: f32 = 1.0 / 120.0;
const RESTITUTION_BLOCK: f32 = 0.08;
const RESTITUTION_BIRD: f32 = 0.32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Wood,
    Ice,
    Stone,
}

impl Material {
    pub fn hp(self) -> f32 {
        match self {
            Self::Wood => 56.0,
            Self::Ice => 26.0,
            Self::Stone => 150.0,
        }
    }
    pub fn mass(self) -> f32 {
        match self {
            Self::Wood => 1.2,
            Self::Ice => 0.75,
            Self::Stone => 2.6,
        }
    }
    pub fn score(self) -> u32 {
        match self {
            Self::Wood => 500,
            Self::Ice => 800,
            Self::Stone => 1000,
        }
    }
    /// Damage multiplier applied to incoming impacts.
    pub fn fragility(self) -> f32 {
        match self {
            Self::Wood => 0.55,
            Self::Ice => 0.95,
            Self::Stone => 0.32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Intro,
    Aiming,
    Flying,
    LevelClear,
    LevelFailed,
}

#[derive(Clone, Copy, Debug)]
pub struct BlockDef {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub mat: Material,
}

impl BlockDef {
    pub fn grounded(cx: f32, bottom: f32, w: f32, h: f32, mat: Material) -> Self {
        Self {
            x: cx,
            y: bottom - h * 0.5,
            w,
            h,
            mat,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PigDef {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

#[derive(Clone, Debug)]
pub struct LevelDef {
    pub name: &'static str,
    pub subtitle: &'static str,
    pub birds: u32,
    pub blocks: Vec<BlockDef>,
    pub pigs: Vec<PigDef>,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub vx: f32,
    pub vy: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub mat: Material,
    pub alive: bool,
    pub spark: f32,
}

#[derive(Clone, Debug)]
pub struct Pig {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub vx: f32,
    pub vy: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub alive: bool,
    pub hurt_flash: f32,
}

#[derive(Clone, Debug)]
pub struct Bird {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub active: bool,
    pub launched: bool,
    pub flight_time: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GameEvent {
    BirdLaunched { x: f32, y: f32, vx: f32, vy: f32 },
    BlockDestroyed { x: f32, y: f32, mat: Material },
    PigDestroyed { x: f32, y: f32 },
    Impact { x: f32, y: f32, strength: f32 },
    LevelClear { score: u32, bonus: u32 },
    LevelFailed,
    NextBird,
    NextLevel,
}

pub fn levels() -> Vec<LevelDef> {
    vec![
        // -------- Level 1: Woodland Outpost --------
        LevelDef {
            name: "WOODLAND OUTPOST",
            subtitle: "LEVEL 1",
            birds: 3,
            blocks: vec![
                BlockDef::grounded(372.0, GROUND_Y, 16.0, 72.0, Material::Wood),
                BlockDef::grounded(476.0, GROUND_Y, 16.0, 72.0, Material::Wood),
                BlockDef::grounded(424.0, GROUND_Y - 72.0, 124.0, 16.0, Material::Wood),
                BlockDef::grounded(556.0, GROUND_Y, 20.0, 44.0, Material::Wood),
                BlockDef::grounded(556.0, GROUND_Y - 44.0, 42.0, 14.0, Material::Wood),
            ],
            pigs: vec![
                PigDef { x: 424.0, y: GROUND_Y - 16.0, r: 16.0 },
                PigDef { x: 424.0, y: GROUND_Y - 72.0 - 16.0 - 15.0, r: 15.0 },
                PigDef { x: 556.0, y: GROUND_Y - 44.0 - 14.0 - 14.0, r: 14.0 },
            ],
        },
        // -------- Level 2: Ice Fortress --------
        LevelDef {
            name: "ICE FORTRESS",
            subtitle: "LEVEL 2",
            birds: 4,
            blocks: vec![
                BlockDef::grounded(378.0, GROUND_Y, 16.0, 88.0, Material::Ice),
                BlockDef::grounded(472.0, GROUND_Y, 16.0, 88.0, Material::Ice),
                BlockDef::grounded(425.0, GROUND_Y - 88.0, 124.0, 14.0, Material::Ice),
                BlockDef::grounded(398.0, GROUND_Y - 88.0 - 14.0, 14.0, 56.0, Material::Wood),
                BlockDef::grounded(452.0, GROUND_Y - 88.0 - 14.0, 14.0, 56.0, Material::Wood),
                BlockDef::grounded(425.0, GROUND_Y - 88.0 - 14.0 - 56.0, 104.0, 14.0, Material::Wood),
                BlockDef::grounded(540.0, GROUND_Y, 18.0, 46.0, Material::Ice),
                BlockDef::grounded(540.0, GROUND_Y - 46.0, 44.0, 14.0, Material::Wood),
            ],
            pigs: vec![
                PigDef { x: 425.0, y: GROUND_Y - 16.0, r: 16.0 },
                PigDef { x: 425.0, y: GROUND_Y - 88.0 - 14.0 - 15.0, r: 15.0 },
                PigDef { x: 425.0, y: GROUND_Y - 88.0 - 14.0 - 56.0 - 14.0 - 13.0, r: 13.0 },
            ],
        },
        // -------- Level 3: Stone Citadel --------
        LevelDef {
            name: "STONE CITADEL",
            subtitle: "LEVEL 3",
            birds: 4,
            blocks: vec![
                BlockDef::grounded(368.0, GROUND_Y, 22.0, 70.0, Material::Stone),
                BlockDef::grounded(490.0, GROUND_Y, 22.0, 70.0, Material::Stone),
                BlockDef::grounded(429.0, GROUND_Y - 70.0, 144.0, 16.0, Material::Wood),
                BlockDef::grounded(394.0, GROUND_Y - 70.0 - 16.0, 18.0, 52.0, Material::Stone),
                BlockDef::grounded(464.0, GROUND_Y - 70.0 - 16.0, 18.0, 52.0, Material::Stone),
                BlockDef::grounded(429.0, GROUND_Y - 70.0 - 16.0 - 52.0, 108.0, 16.0, Material::Stone),
                BlockDef::grounded(550.0, GROUND_Y, 20.0, 52.0, Material::Wood),
                BlockDef::grounded(550.0, GROUND_Y - 52.0, 46.0, 14.0, Material::Ice),
            ],
            pigs: vec![
                PigDef { x: 429.0, y: GROUND_Y - 16.0, r: 16.0 },
                PigDef { x: 429.0, y: GROUND_Y - 70.0 - 16.0 - 15.0, r: 15.0 },
                PigDef { x: 429.0, y: GROUND_Y - 70.0 - 16.0 - 52.0 - 16.0 - 13.0, r: 13.0 },
                PigDef { x: 550.0, y: GROUND_Y - 52.0 - 14.0 - 14.0, r: 14.0 },
            ],
        },
    ]
}

pub struct AngryGame {
    all_levels: Vec<LevelDef>,
    pub level_index: usize,
    pub blocks: Vec<Block>,
    pub pigs: Vec<Pig>,
    pub bird: Bird,
    pub birds_left: u32,
    pub score: u32,
    level_start_score: u32,
    pub phase: Phase,
    pub drag_offset: (f32, f32),
    pub dragging: bool,
    pub trail: Vec<(f32, f32)>,
    events: Vec<GameEvent>,
    accum: f32,
    trail_timer: f32,
    next_bird_timer: f32,
    settle_timer: f32,
    pub last_launch_velocity: (f32, f32),
}

impl AngryGame {
    pub fn new() -> Self {
        let all_levels = levels();
        let mut g = Self {
            all_levels,
            level_index: 0,
            blocks: Vec::new(),
            pigs: Vec::new(),
            bird: Bird {
                x: 0.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
                r: BIRD_RADIUS,
                active: false,
                launched: false,
                flight_time: 0.0,
            },
            birds_left: 0,
            score: 0,
            level_start_score: 0,
            phase: Phase::Intro,
            drag_offset: (0.0, 0.0),
            dragging: false,
            trail: Vec::new(),
            events: Vec::new(),
            accum: 0.0,
            trail_timer: 0.0,
            next_bird_timer: 0.0,
            settle_timer: 0.0,
            last_launch_velocity: (0.0, 0.0),
        };
        g.load_level_internal(0, 0);
        g
    }

    pub fn level(&self) -> &LevelDef {
        &self.all_levels[self.level_index]
    }

    pub fn level_count(&self) -> usize {
        self.all_levels.len()
    }

    pub fn total_levels(&self) -> u32 {
        self.all_levels.len() as u32
    }

    fn load_level_internal(&mut self, idx: usize, score: u32) {
        self.level_index = idx;
        self.score = score;
        self.level_start_score = score;
        let def = self.all_levels[idx].clone();
        self.blocks = def
            .blocks
            .iter()
            .map(|b| Block {
                x: b.x,
                y: b.y,
                w: b.w,
                h: b.h,
                vx: 0.0,
                vy: 0.0,
                hp: b.mat.hp(),
                max_hp: b.mat.hp(),
                mat: b.mat,
                alive: true,
                spark: 0.0,
            })
            .collect();
        self.pigs = def
            .pigs
            .iter()
            .map(|p| Pig {
                x: p.x,
                y: p.y,
                r: p.r,
                vx: 0.0,
                vy: 0.0,
                hp: 22.0,
                max_hp: 22.0,
                alive: true,
                hurt_flash: 0.0,
            })
            .collect();
        self.birds_left = def.birds;
        self.phase = Phase::Intro;
        self.dragging = false;
        self.drag_offset = (0.0, 0.0);
        self.trail.clear();
        self.events.clear();
        self.accum = 0.0;
        self.trail_timer = 0.0;
        self.next_bird_timer = 0.0;
        self.settle_timer = 0.0;
        self.last_launch_velocity = (0.0, 0.0);
        self.reset_bird_on_sling();
    }

    pub fn restart_level(&mut self) {
        let idx = self.level_index;
        let score = self.level_start_score;
        self.load_level_internal(idx, score);
        self.phase = Phase::Aiming;
    }

    pub fn next_level(&mut self) {
        let next = self.level_index + 1;
        if next < self.all_levels.len() {
            let score = self.score;
            self.load_level_internal(next, score);
            self.phase = Phase::Aiming;
            self.push_event(GameEvent::NextLevel);
        } else {
            self.load_level_internal(0, 0);
            self.phase = Phase::Aiming;
            self.push_event(GameEvent::NextLevel);
        }
    }

    pub fn primary_action(&mut self) {
        match self.phase {
            Phase::Intro => {
                self.phase = Phase::Aiming;
                self.reset_bird_on_sling();
            }
            Phase::LevelClear => self.next_level(),
            Phase::LevelFailed => self.restart_level(),
            Phase::Aiming | Phase::Flying => {}
        }
    }

    fn reset_bird_on_sling(&mut self) {
        self.bird.x = SLING_ANCHOR.0;
        self.bird.y = SLING_ANCHOR.1;
        self.bird.vx = 0.0;
        self.bird.vy = 0.0;
        self.bird.active = false;
        self.bird.launched = false;
        self.bird.flight_time = 0.0;
        self.dragging = false;
        self.drag_offset = (0.0, 0.0);
        self.trail.clear();
        self.trail_timer = 0.0;
    }

    pub fn push_event(&mut self, ev: GameEvent) {
        self.events.push(ev);
    }

    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn alive_pigs(&self) -> usize {
        self.pigs.iter().filter(|p| p.alive).count()
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) -> bool {
        if self.phase != Phase::Aiming {
            return false;
        }
        let dx = x - self.bird.x;
        let dy = y - self.bird.y;
        // Generous hit zone around the bird (touch target >= 44 px, 5-inch screen).
        if dx * dx + dy * dy <= 95.0 * 95.0 || (x < 210.0 && self.dragging) {
            self.dragging = true;
            self.drag_to(x, y);
            true
        } else {
            false
        }
    }

    pub fn drag_to(&mut self, x: f32, y: f32) {
        if !self.dragging || self.phase != Phase::Aiming {
            return;
        }
        let mut ox = x - SLING_ANCHOR.0;
        let mut oy = y - SLING_ANCHOR.1;
        let len = (ox * ox + oy * oy).sqrt();
        if len > MAX_DRAG {
            let s = MAX_DRAG / len;
            ox *= s;
            oy *= s;
        }
        self.drag_offset = (ox, oy);
        self.bird.x = SLING_ANCHOR.0 + ox;
        self.bird.y = SLING_ANCHOR.1 + oy;
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.drag_to(x, y);
    }

    pub fn pointer_up(&mut self, x: f32, y: f32) {
        if !self.dragging || self.phase != Phase::Aiming {
            return;
        }
        self.drag_to(x, y);
        self.dragging = false;
        let len = (self.drag_offset.0.powi(2) + self.drag_offset.1.powi(2)).sqrt();
        if len >= 10.0 {
            let vx = -self.drag_offset.0 * LAUNCH_POWER;
            let vy = -self.drag_offset.1 * LAUNCH_POWER;
            self.bird.vx = vx;
            self.bird.vy = vy;
            self.bird.active = true;
            self.bird.launched = true;
            self.bird.flight_time = 0.0;
            self.last_launch_velocity = (vx, vy);
            self.dragging = false;
            self.phase = Phase::Flying;
            self.birds_left = self.birds_left.saturating_sub(1);
            self.next_bird_timer = 0.0;
            self.settle_timer = 0.0;
            self.trail.clear();
            self.trail_timer = 0.0;
            let (bx, by) = (self.bird.x, self.bird.y);
            self.push_event(GameEvent::BirdLaunched {
                x: bx,
                y: by,
                vx,
                vy,
            });
        } else {
            // Cancelled drag: snap back.
            self.reset_bird_on_sling();
        }
    }

    pub fn update(&mut self, dt_ms: u32) {
        if matches!(self.phase, Phase::Intro | Phase::LevelClear | Phase::LevelFailed) {
            // Still decay cosmetic timers on entities.
            self.decay_cosmetics(dt_ms as f32 / 1000.0);
            return;
        }
        let dt = (dt_ms.min(250) as f32) / 1000.0;
        self.accum += dt;
        let mut steps = 0;
        while self.accum >= FIXED_DT && steps < 12 {
            self.accum -= FIXED_DT;
            self.fixed_step(FIXED_DT);
            steps += 1;
            if matches!(self.phase, Phase::LevelClear | Phase::LevelFailed) {
                self.accum = 0.0;
                break;
            }
        }
        self.decay_cosmetics(dt);
    }

    fn decay_cosmetics(&mut self, dt: f32) {
        for b in &mut self.blocks {
            b.spark = (b.spark - dt * 4.0).max(0.0);
        }
        for p in &mut self.pigs {
            p.hurt_flash = (p.hurt_flash - dt * 4.0).max(0.0);
        }
    }

    fn fixed_step(&mut self, dt: f32) {
        if self.phase == Phase::Aiming {
            // Let structures settle under gravity (keeps them stable before launch).
            self.simulate_world(dt, false);
            return;
        }
        if self.phase != Phase::Flying {
            return;
        }
        self.bird.flight_time += dt;
        self.simulate_world(dt, true);

        // Trail sampling.
        if self.bird.active {
            self.trail_timer += dt;
            if self.trail_timer >= 0.045 {
                self.trail_timer = 0.0;
                self.trail.push((self.bird.x, self.bird.y));
                if self.trail.len() > 28 {
                    self.trail.remove(0);
                }
            }
        }

        if self.pigs.iter().all(|p| !p.alive) {
            self.finish_level_clear();
            return;
        }

        // Bird spent detection.
        if self.bird.active {
            let speed = (self.bird.vx * self.bird.vx + self.bird.vy * self.bird.vy).sqrt();
            let resting =
                (self.bird.y + self.bird.r >= GROUND_Y - 1.5) && speed < 32.0 && self.bird.flight_time > 0.8;
            let lost = self.bird.y > GROUND_Y + 60.0
                || self.bird.x < -60.0
                || self.bird.x > WORLD_W + 80.0
                || self.bird.flight_time > 8.0
                || resting;
            if lost {
                self.bird.active = false;
                if self.birds_left > 0 {
                    self.next_bird_timer = 0.5;
                } else {
                    self.settle_timer = 1.35;
                }
            }
        } else {
            if self.next_bird_timer > 0.0 {
                self.next_bird_timer -= dt;
                if self.next_bird_timer <= 0.0 {
                    self.reset_bird_on_sling();
                    self.phase = Phase::Aiming;
                    self.push_event(GameEvent::NextBird);
                }
            } else if self.settle_timer > 0.0 {
                self.settle_timer -= dt;
                if self.settle_timer <= 0.0 {
                    if self.pigs.iter().all(|p| !p.alive) {
                        self.finish_level_clear();
                    } else {
                        self.phase = Phase::LevelFailed;
                        self.push_event(GameEvent::LevelFailed);
                    }
                }
            }
        }
    }

    fn finish_level_clear(&mut self) {
        if self.phase == Phase::LevelClear {
            return;
        }
        let bonus = self.birds_left * 1000;
        self.score = self.score.saturating_add(bonus);
        self.phase = Phase::LevelClear;
        self.dragging = false;
        let score = self.score;
        self.push_event(GameEvent::LevelClear { score, bonus });
    }

    fn simulate_world(&mut self, dt: f32, bird_active: bool) {
        let g = GRAVITY * dt;
        let damping = 1.0 - 0.12 * dt;
        for b in &mut self.blocks {
            if !b.alive {
                continue;
            }
            b.vy += g;
            b.vx *= damping;
            b.vy *= damping;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        for p in &mut self.pigs {
            if !p.alive {
                continue;
            }
            p.vy += g;
            p.vx *= damping;
            p.vy *= damping;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        if bird_active && self.bird.active {
            self.bird.vy += g;
            self.bird.vx *= 1.0 - 0.02 * dt;
            self.bird.vy *= 1.0 - 0.02 * dt;
            self.bird.x += self.bird.vx * dt;
            self.bird.y += self.bird.vy * dt;
        }

        let mut impact_events: Vec<(f32, f32, f32)> = Vec::new();

        for _iter in 0..3 {
            // Ground & walls for blocks.
            for b in &mut self.blocks {
                if !b.alive {
                    continue;
                }
                let hw = b.w * 0.5;
                let hh = b.h * 0.5;
                if b.x - hw < 0.0 {
                    b.x = hw;
                    if b.vx < 0.0 {
                        b.vx = -b.vx * 0.15;
                    }
                }
                if b.x + hw > WORLD_W {
                    b.x = WORLD_W - hw;
                    if b.vx > 0.0 {
                        b.vx = -b.vx * 0.15;
                    }
                }
                if b.y + hh > GROUND_Y {
                    let impact = b.vy;
                    b.y = GROUND_Y - hh;
                    if b.vy > 0.0 {
                        if impact > 110.0 {
                            let dmg = (impact - 85.0) * 0.5 * b.mat.fragility();
                            self_damage_block(b, dmg);
                            impact_events.push((b.x, GROUND_Y - 4.0, impact * 0.15));
                        }
                        b.vy = if impact > 55.0 { -impact * 0.12 } else { 0.0 };
                    }
                    b.vx *= 0.82;
                    if b.vx.abs() < 2.0 {
                        b.vx = 0.0;
                    }
                }
            }

            // Ground & walls for pigs.
            for p in &mut self.pigs {
                if !p.alive {
                    continue;
                }
                if p.x - p.r < 0.0 {
                    p.x = p.r;
                    if p.vx < 0.0 {
                        p.vx = -p.vx * 0.2;
                    }
                }
                if p.x + p.r > WORLD_W {
                    p.x = WORLD_W - p.r;
                    if p.vx > 0.0 {
                        p.vx = -p.vx * 0.2;
                    }
                }
                if p.y + p.r > GROUND_Y {
                    let impact = p.vy;
                    p.y = GROUND_Y - p.r;
                    if p.vy > 0.0 {
                        if impact > 160.0 {
                            let dmg = (impact - 120.0) * 0.35;
                            self_damage_pig(p, dmg);
                        }
                        p.vy = if impact > 60.0 { -impact * 0.15 } else { 0.0 };
                    }
                    p.vx *= 0.84;
                    if p.vx.abs() < 2.0 {
                        p.vx = 0.0;
                    }
                }
            }

            // Bird ground / wall bounce.
            if bird_active && self.bird.active {
                if self.bird.x - self.bird.r < 0.0 {
                    self.bird.x = self.bird.r;
                    if self.bird.vx < 0.0 {
                        self.bird.vx = -self.bird.vx * 0.35;
                    }
                }
                if self.bird.x + self.bird.r > WORLD_W {
                    self.bird.x = WORLD_W - self.bird.r;
                    if self.bird.vx > 0.0 {
                        self.bird.vx = -self.bird.vx * 0.35;
                    }
                }
                if self.bird.y + self.bird.r > GROUND_Y {
                    let impact = self.bird.vy;
                    self.bird.y = GROUND_Y - self.bird.r;
                    if self.bird.vy > 0.0 {
                        self.bird.vy = if impact > 70.0 { -impact * 0.28 } else { 0.0 };
                    }
                    self.bird.vx *= 0.8;
                }
            }

            // Block-block collisions.
            let n = self.blocks.len();
            for i in 0..n {
                for j in (i + 1)..n {
                    if !self.blocks[i].alive || !self.blocks[j].alive {
                        continue;
                    }
                    let (left, right) = self.blocks.split_at_mut(j);
                    resolve_block_block(&mut left[i], &mut right[0], &mut impact_events);
                }
            }

            // Pig-block collisions.
            let bn = self.blocks.len();
            let pn = self.pigs.len();
            for pi in 0..pn {
                if !self.pigs[pi].alive {
                    continue;
                }
                for bi in 0..bn {
                    if !self.blocks[bi].alive {
                        continue;
                    }
                    resolve_pig_block(&mut self.pigs[pi], &mut self.blocks[bi], &mut impact_events);
                }
            }

            // Pig-pig collisions (separation only).
            for i in 0..pn {
                for j in (i + 1)..pn {
                    if !self.pigs[i].alive || !self.pigs[j].alive {
                        continue;
                    }
                    let dx = self.pigs[i].x - self.pigs[j].x;
                    let dy = self.pigs[i].y - self.pigs[j].y;
                    let dr = self.pigs[i].r + self.pigs[j].r;
                    let d2 = dx * dx + dy * dy;
                    if d2 < dr * dr && d2 > 1e-6 {
                        let d = d2.sqrt();
                        let nx = dx / d;
                        let ny = dy / d;
                        let pen = dr - d;
                        self.pigs[i].x += nx * pen * 0.5;
                        self.pigs[i].y += ny * pen * 0.5;
                        self.pigs[j].x -= nx * pen * 0.5;
                        self.pigs[j].y -= ny * pen * 0.5;
                    }
                }
            }

            // Bird collisions.
            if bird_active && self.bird.active {
                let bn = self.blocks.len();
                for bi in 0..bn {
                    if !self.blocks[bi].alive {
                        continue;
                    }
                    let mut bird = std::mem::replace(
                        &mut self.bird,
                        Bird {
                            x: 0.0,
                            y: 0.0,
                            vx: 0.0,
                            vy: 0.0,
                            r: BIRD_RADIUS,
                            active: false,
                            launched: false,
                            flight_time: 0.0,
                        },
                    );
                    let hit = resolve_bird_block(&mut bird, &mut self.blocks[bi], &mut impact_events);
                    self.bird = bird;
                    if hit {
                        // Wake / displace collision handled inside; subsequent iterations keep it stable.
                    }
                }
                let pn = self.pigs.len();
                for pi in 0..pn {
                    if !self.pigs[pi].alive {
                        continue;
                    }
                    let mut bird = std::mem::replace(
                        &mut self.bird,
                        Bird {
                            x: 0.0,
                            y: 0.0,
                            vx: 0.0,
                            vy: 0.0,
                            r: BIRD_RADIUS,
                            active: false,
                            launched: false,
                            flight_time: 0.0,
                        },
                    );
                    resolve_bird_pig(&mut bird, &mut self.pigs[pi], &mut impact_events);
                    self.bird = bird;
                }
            }
        }

        // Damp micro-jitter so stacks stay stable without a full sleep system.
        for b in &mut self.blocks {
            if !b.alive {
                continue;
            }
            if b.vx.abs() < 1.5 {
                b.vx = 0.0;
            }
            if b.vy.abs() < 1.5 {
                b.vy = 0.0;
            }
            if b.spark > 0.0 {
                b.spark = (b.spark - dt * 4.0).max(0.0);
            }
        }
        for p in &mut self.pigs {
            if !p.alive {
                continue;
            }
            if p.vx.abs() < 1.5 {
                p.vx = 0.0;
            }
            if p.vy.abs() < 1.5 {
                p.vy = 0.0;
            }
            if p.hurt_flash > 0.0 {
                p.hurt_flash = (p.hurt_flash - dt * 4.0).max(0.0);
            }
        }

        // Process destruction / scoring after collisions.
        let mut destroyed_blocks = Vec::new();
        let mut destroyed_pigs = Vec::new();
        for (i, b) in self.blocks.iter_mut().enumerate() {
            if b.alive && b.hp <= 0.0 {
                b.alive = false;
                destroyed_blocks.push((i, b.x, b.y, b.mat));
            }
        }
        for (i, p) in self.pigs.iter_mut().enumerate() {
            if p.alive && p.hp <= 0.0 {
                p.alive = false;
                destroyed_pigs.push((i, p.x, p.y));
            }
        }
        for (_, x, y, mat) in destroyed_blocks {
            self.score = self.score.saturating_add(mat.score());
            self.push_event(GameEvent::BlockDestroyed { x, y, mat });
        }
        for (_, x, y) in destroyed_pigs {
            self.score = self.score.saturating_add(5000);
            self.push_event(GameEvent::PigDestroyed { x, y });
        }
        for (x, y, strength) in impact_events {
            if strength > 8.0 {
                self.push_event(GameEvent::Impact { x, y, strength });
            }
        }
    }

    /// Predict ballistic trajectory for the current drag (for aiming dots).
    pub fn aim_preview(&self, count: usize) -> Vec<(f32, f32)> {
        let mut out = Vec::with_capacity(count);
        if self.phase != Phase::Aiming || !self.dragging {
            return out;
        }
        let len = (self.drag_offset.0.powi(2) + self.drag_offset.1.powi(2)).sqrt();
        if len < 10.0 {
            return out;
        }
        let vx = -self.drag_offset.0 * LAUNCH_POWER;
        let vy = -self.drag_offset.1 * LAUNCH_POWER;
        let x0 = self.bird.x;
        let y0 = self.bird.y;
        // Sample at constant time intervals (0.10s) to visualize the arc.
        for i in 1..=count {
            let t = i as f32 * 0.085;
            let x = x0 + vx * t;
            let y = y0 + vy * t + 0.5 * GRAVITY * t * t;
            if x < 0.0 || x > WORLD_W || y > WORLD_H {
                break;
            }
            out.push((x, y));
        }
        out
    }

    /// Helper used by tests / renderer to get drag launch velocity.
    pub fn launch_velocity_for_drag(&self, offset: (f32, f32)) -> (f32, f32) {
        let len = (offset.0 * offset.0 + offset.1 * offset.1).sqrt();
        let (ox, oy) = if len > MAX_DRAG {
            let s = MAX_DRAG / len;
            (offset.0 * s, offset.1 * s)
        } else {
            offset
        };
        (-ox * LAUNCH_POWER, -oy * LAUNCH_POWER)
    }
}

impl Default for AngryGame {
    fn default() -> Self {
        Self::new()
    }
}

fn self_damage_block(b: &mut Block, dmg: f32) {
    if dmg > 0.5 {
        b.hp -= dmg;
        b.spark = 1.0;
    }
}

fn self_damage_pig(p: &mut Pig, dmg: f32) {
    if dmg > 0.5 {
        p.hp -= dmg;
        p.hurt_flash = 1.0;
    }
}

fn resolve_block_block(a: &mut Block, b: &mut Block, events: &mut Vec<(f32, f32, f32)>) {
    let ahw = a.w * 0.5;
    let ahh = a.h * 0.5;
    let bhw = b.w * 0.5;
    let bhh = b.h * 0.5;
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let ox = ahw + bhw - dx.abs();
    let oy = ahh + bhh - dy.abs();
    if ox <= 0.0 || oy <= 0.0 {
        return;
    }
    let (nx, ny, pen) = if ox < oy {
        (if dx >= 0.0 { 1.0 } else { -1.0 }, 0.0, ox)
    } else {
        (0.0, if dy >= 0.0 { 1.0 } else { -1.0 }, oy)
    };
    let ma = a.mat.mass();
    let mb = b.mat.mass();
    let inv_a = 1.0 / ma;
    let inv_b = 1.0 / mb;
    let inv_sum = inv_a + inv_b;
    // Positional correction with slight slop to avoid jitter.
    let corr = (pen - 0.02).max(0.0) / inv_sum;
    a.x += nx * corr * inv_a;
    a.y += ny * corr * inv_a;
    b.x -= nx * corr * inv_b;
    b.y -= ny * corr * inv_b;

    let rvx = a.vx - b.vx;
    let rvy = a.vy - b.vy;
    let vn = rvx * nx + rvy * ny;
    if vn < 0.0 {
        let j = -(1.0 + RESTITUTION_BLOCK) * vn / inv_sum;
        a.vx += j * inv_a * nx;
        a.vy += j * inv_a * ny;
        b.vx -= j * inv_b * nx;
        b.vy -= j * inv_b * ny;

        // Tangential friction.
        let tx = -ny;
        let ty = nx;
        let vt = (a.vx - b.vx) * tx + (a.vy - b.vy) * ty;
        let jt = -vt * 0.25 / inv_sum;
        a.vx += jt * inv_a * tx;
        a.vy += jt * inv_a * ty;
        b.vx -= jt * inv_b * tx;
        b.vy -= jt * inv_b * ty;

        if -vn > 75.0 {
            let impact = -vn;
            let dmg_a = (impact - 60.0) * 0.32 * a.mat.fragility();
            let dmg_b = (impact - 60.0) * 0.32 * b.mat.fragility();
            self_damage_block(a, dmg_a);
            self_damage_block(b, dmg_b);
            events.push(((a.x + b.x) * 0.5, (a.y + b.y) * 0.5, impact * 0.07));
        }
    }
}

fn resolve_pig_block(p: &mut Pig, b: &mut Block, events: &mut Vec<(f32, f32, f32)>) {
    let hw = b.w * 0.5;
    let hh = b.h * 0.5;
    let closest_x = p.x.clamp(b.x - hw, b.x + hw);
    let closest_y = p.y.clamp(b.y - hh, b.y + hh);
    let dx = p.x - closest_x;
    let dy = p.y - closest_y;
    let d2 = dx * dx + dy * dy;
    if d2 > p.r * p.r {
        return;
    }
    let (nx, ny, pen) = if d2 > 1e-6 {
        let d = d2.sqrt();
        (dx / d, dy / d, p.r - d)
    } else {
        // Pig center inside rect: push out along nearest face.
        let left = p.x - (b.x - hw);
        let right = (b.x + hw) - p.x;
        let top = p.y - (b.y - hh);
        let bottom = (b.y + hh) - p.y;
        let m = left.min(right).min(top).min(bottom);
        if m == left {
            (-1.0, 0.0, p.r + left)
        } else if m == right {
            (1.0, 0.0, p.r + right)
        } else if m == top {
            (0.0, -1.0, p.r + top)
        } else {
            (0.0, 1.0, p.r + bottom)
        }
    };
    // Separate (blocks much heavier than pigs => pig moves mostly).
    let inv_p = 1.0;
    let inv_b = 1.0 / b.mat.mass();
    let inv_sum = inv_p + inv_b;
    let corr = pen.max(0.0) / inv_sum;
    p.x += nx * corr * inv_p;
    p.y += ny * corr * inv_p;
    b.x -= nx * corr * inv_b;
    b.y -= ny * corr * inv_b;

    let rvx = p.vx - b.vx;
    let rvy = p.vy - b.vy;
    let vn = rvx * nx + rvy * ny;
    if vn < 0.0 {
        let j = -(1.0 + 0.1) * vn / inv_sum;
        p.vx += j * inv_p * nx;
        p.vy += j * inv_p * ny;
        b.vx -= j * inv_b * nx;
        b.vy -= j * inv_b * ny;
        if -vn > 95.0 {
            let impact = -vn;
            let dmg_p = (impact - 70.0) * 0.45;
            let dmg_b = (impact - 90.0) * 0.18 * b.mat.fragility();
            self_damage_pig(p, dmg_p);
            self_damage_block(b, dmg_b);
            events.push((closest_x, closest_y, impact * 0.08));
        }
    }
}

fn resolve_bird_block(bird: &mut Bird, b: &mut Block, events: &mut Vec<(f32, f32, f32)>) -> bool {
    let hw = b.w * 0.5;
    let hh = b.h * 0.5;
    let closest_x = bird.x.clamp(b.x - hw, b.x + hw);
    let closest_y = bird.y.clamp(b.y - hh, b.y + hh);
    let dx = bird.x - closest_x;
    let dy = bird.y - closest_y;
    let d2 = dx * dx + dy * dy;
    if d2 > bird.r * bird.r {
        return false;
    }
    let (nx, ny, pen) = if d2 > 1e-6 {
        let d = d2.sqrt();
        (dx / d, dy / d, bird.r - d)
    } else {
        let left = bird.x - (b.x - hw);
        let right = (b.x + hw) - bird.x;
        let top = bird.y - (b.y - hh);
        let bottom = (b.y + hh) - bird.y;
        let m = left.min(right).min(top).min(bottom);
        if m == left {
            (-1.0, 0.0, bird.r + left)
        } else if m == right {
            (1.0, 0.0, bird.r + right)
        } else if m == top {
            (0.0, -1.0, bird.r + top)
        } else {
            (0.0, 1.0, bird.r + bottom)
        }
    };
    let inv_bird = 1.0;
    let inv_block = 1.0 / b.mat.mass();
    let inv_sum = inv_bird + inv_block;
    // Separate bird fully out; push block a little too.
    bird.x += nx * pen * 0.82;
    bird.y += ny * pen * 0.82;
    b.x -= nx * pen * 0.18 * inv_block * 2.0;
    b.y -= ny * pen * 0.18 * inv_block * 2.0;

    let rvx = bird.vx - b.vx;
    let rvy = bird.vy - b.vy;
    let vn = rvx * nx + rvy * ny;
    if vn < 0.0 {
        let j = -(1.0 + RESTITUTION_BIRD) * vn / inv_sum;
        bird.vx += j * inv_bird * nx;
        bird.vy += j * inv_bird * ny;
        b.vx -= j * inv_block * nx;
        b.vy -= j * inv_block * ny;
        let impact = -vn;
        if impact > 35.0 {
            let dmg = (impact - 20.0) * 0.42 * b.mat.fragility();
            self_damage_block(b, dmg);
            events.push((closest_x, closest_y, impact * 0.08));
        }
    }
    true
}

fn resolve_bird_pig(bird: &mut Bird, p: &mut Pig, events: &mut Vec<(f32, f32, f32)>) {
    let dx = bird.x - p.x;
    let dy = bird.y - p.y;
    let dr = bird.r + p.r;
    let d2 = dx * dx + dy * dy;
    if d2 >= dr * dr {
        return;
    }
    let d = d2.sqrt().max(0.001);
    let nx = dx / d;
    let ny = dy / d;
    let pen = dr - d;
    let inv_bird = 1.0;
    let inv_pig = 1.0;
    let inv_sum = inv_bird + inv_pig;
    bird.x += nx * pen * 0.5;
    bird.y += ny * pen * 0.5;
    p.x -= nx * pen * 0.5;
    p.y -= ny * pen * 0.5;
    let rvx = bird.vx - p.vx;
    let rvy = bird.vy - p.vy;
    let vn = rvx * nx + rvy * ny;
    if vn < 0.0 {
        let j = -(1.0 + 0.2) * vn / inv_sum;
        bird.vx += j * inv_bird * nx;
        bird.vy += j * inv_bird * ny;
        p.vx -= j * inv_pig * nx;
        p.vy -= j * inv_pig * ny;
        let impact = -vn;
        let dmg = (impact - 20.0) * 0.65;
        self_damage_pig(p, dmg);
        if impact > 30.0 {
            events.push((p.x, p.y, impact * 0.1));
        }
    }
}

/// Simple deterministic sanity check for a drag direction (used by tests and optionally UI hints).
pub fn preview_landing_x(vx: f32, vy: f32, y0: f32, ground: f32) -> Option<f32> {
    // Solve y0 + vy t + 0.5 g t^2 = ground.
    let a = 0.5 * GRAVITY;
    let b = vy;
    let c = y0 - ground;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let t = (-b + disc.sqrt()) / (2.0 * a);
    if t <= 0.0 {
        return None;
    }
    let x0 = SLING_ANCHOR.0;
    Some(x0 + vx * t)
}

// Silences unused import warning if constants shift later.
const _: f32 = PI;

#[cfg(test)]
mod tests {
    use super::*;

    fn aiming() -> AngryGame {
        let mut g = AngryGame::new();
        g.primary_action();
        assert_eq!(g.phase, Phase::Aiming);
        g
    }

    #[test]
    fn levels_load_with_expected_counts() {
        let g = AngryGame::new();
        assert_eq!(g.level_count(), 3);
        assert!(!g.blocks.is_empty());
        assert!(!g.pigs.is_empty());
        assert_eq!(g.phase, Phase::Intro);
        assert!(g.birds_left >= 3);
    }

    #[test]
    fn structures_are_stable_before_launch() {
        for idx in 0..3 {
            let mut g = AngryGame::new();
            while g.level_index < idx {
                g.next_level();
            }
            g.primary_action();
            let blocks0: Vec<(f32, f32)> = g.blocks.iter().map(|b| (b.x, b.y)).collect();
            let pigs0: Vec<(f32, f32)> = g.pigs.iter().map(|p| (p.x, p.y)).collect();
            for _ in 0..300 {
                g.update(16);
            }
            let max_block_shift = g
                .blocks
                .iter()
                .zip(&blocks0)
                .map(|(b, &(x, y))| (b.x - x).abs().max((b.y - y).abs()))
                .fold(0.0f32, f32::max);
            let max_pig_shift = g
                .pigs
                .iter()
                .zip(&pigs0)
                .map(|(p, &(x, y))| (p.x - x).abs().max((p.y - y).abs()))
                .fold(0.0f32, f32::max);
            assert!(
                max_block_shift < 3.0,
                "level {idx} block drift too large: {max_block_shift}"
            );
            assert!(
                max_pig_shift < 3.0,
                "level {idx} pig drift too large: {max_pig_shift}"
            );
            assert_eq!(g.alive_pigs(), g.pigs.len(), "level {idx} pigs died while idle");
        }
    }

    #[test]
    fn drag_is_clamped_and_launch_reverses_drag() {
        let mut g = aiming();
        assert!(g.pointer_down(SLING_ANCHOR.0, SLING_ANCHOR.1));
        g.drag_to(SLING_ANCHOR.0 - 200.0, SLING_ANCHOR.1 + 200.0);
        let len = (g.drag_offset.0.powi(2) + g.drag_offset.1.powi(2)).sqrt();
        assert!(len <= MAX_DRAG + 0.01);
        let orig_len = (200.0f32 * 200.0 + 200.0 * 200.0).sqrt();
        let scale = MAX_DRAG / orig_len;
        assert!((g.drag_offset.0 - (-200.0 * scale)).abs() < 0.1);
        let (expected_vx, expected_vy) = (-g.drag_offset.0 * LAUNCH_POWER, -g.drag_offset.1 * LAUNCH_POWER);
        g.pointer_up(g.bird.x, g.bird.y);
        assert_eq!(g.phase, Phase::Flying);
        assert!(g.bird.active);
        assert!((g.bird.vx - expected_vx).abs() < 0.01);
        assert!((g.bird.vy - expected_vy).abs() < 0.01);
        assert_eq!(g.birds_left, g.level().birds - 1);
    }

    #[test]
    fn tiny_drag_cancels_without_consuming_bird() {
        let mut g = aiming();
        let birds = g.birds_left;
        assert!(g.pointer_down(SLING_ANCHOR.0, SLING_ANCHOR.1));
        g.drag_to(SLING_ANCHOR.0 + 3.0, SLING_ANCHOR.1 + 2.0);
        g.pointer_up(g.bird.x, g.bird.y);
        assert_eq!(g.phase, Phase::Aiming);
        assert_eq!(g.birds_left, birds);
        assert!(!g.bird.launched);
    }

    #[test]
    fn bird_hitting_pig_destroys_it_and_clears_level() {
        let mut g = aiming();
        g.blocks.clear();
        g.pigs.truncate(1);
        let pig = &mut g.pigs[0];
        pig.x = 300.0;
        pig.y = 200.0;
        pig.r = 16.0;
        pig.vx = 0.0;
        pig.vy = 0.0;
        g.phase = Phase::Flying;
        g.birds_left = 1;
        g.bird.x = 270.0;
        g.bird.y = 200.0;
        g.bird.vx = 520.0;
        g.bird.vy = 0.0;
        g.bird.active = true;
        g.bird.launched = true;
        g.update(80);
        assert!(!g.pigs[0].alive, "pig should be destroyed by direct hit");
        assert_eq!(g.phase, Phase::LevelClear);
        assert!(g.score >= 5000);
    }

    #[test]
    fn bird_shatters_wood_block() {
        let mut g = aiming();
        g.pigs.truncate(1);
        g.pigs[0].x = 560.0;
        g.pigs[0].y = GROUND_Y - 16.0;
        g.blocks.clear();
        g.blocks.push(Block {
            x: 300.0,
            y: 200.0,
            w: 18.0,
            h: 50.0,
            vx: 0.0,
            vy: 0.0,
            hp: Material::Wood.hp(),
            max_hp: Material::Wood.hp(),
            mat: Material::Wood,
            alive: true,
            spark: 0.0,
        });
        g.phase = Phase::Flying;
        g.bird.x = 270.0;
        g.bird.y = 200.0;
        g.bird.vx = 520.0;
        g.bird.vy = 0.0;
        g.bird.active = true;
        g.bird.launched = true;
        g.update(80);
        assert!(!g.blocks[0].alive, "wood block should break on direct high-speed hit");
        assert!(g.score >= Material::Wood.score());
    }

    #[test]
    fn aim_preview_is_ballistic_and_hides_when_idle() {
        let mut g = aiming();
        assert!(g.aim_preview(10).is_empty());
        assert!(g.pointer_down(SLING_ANCHOR.0, SLING_ANCHOR.1));
        g.drag_to(SLING_ANCHOR.0 - 45.0, SLING_ANCHOR.1 + 20.0);
        let pts = g.aim_preview(8);
        assert!(!pts.is_empty());
        assert!(pts[0].0 > g.bird.x);
        assert!(pts.iter().all(|(x, y)| x.is_finite() && y.is_finite()));
    }

    #[test]
    fn level_progression_and_retry() {
        let mut g = aiming();
        g.score = 4321;
        g.pigs.iter_mut().for_each(|p| p.alive = false);
        g.phase = Phase::Flying;
        g.birds_left = 2;
        g.update(20);
        assert_eq!(g.phase, Phase::LevelClear);
        let clear_score = g.score;
        assert_eq!(clear_score, 4321 + 2000);
        g.primary_action();
        assert_eq!(g.level_index, 1);
        assert_eq!(g.phase, Phase::Aiming);
        assert_eq!(g.score, clear_score);
        // Fail and retry resets to level start score.
        g.score += 999;
        g.phase = Phase::LevelFailed;
        g.primary_action();
        assert_eq!(g.phase, Phase::Aiming);
        assert_eq!(g.score, clear_score);
        assert_eq!(g.level_index, 1);
    }

    #[test]
    fn last_level_wraps_to_first() {
        let mut g = AngryGame::new();
        g.level_index = 2;
        g.next_level();
        assert_eq!(g.level_index, 0);
        assert_eq!(g.score, 0);
        assert_eq!(g.phase, Phase::Aiming);
    }

    #[test]
    fn launch_reaches_level_one_structure() {
        // Max-ish drag up-right should produce a trajectory reaching the first tower area (~x 370..480).
        let (vx, vy) = (480.0, -340.0);
        let landing = preview_landing_x(vx, vy, SLING_ANCHOR.1, GROUND_Y - 16.0);
        assert!(landing.is_some());
        assert!(landing.unwrap() > 380.0, "landing={landing:?}");
    }
}
