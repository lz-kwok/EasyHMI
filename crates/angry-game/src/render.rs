//! Software pixel renderer for ANGRY BIRDS: SLINGSHOT STRIKE (XRGB8888 u32 buffer).

use angry_core::{AngryGame, Block, Material, Phase, Pig, SLING_ANCHOR, GROUND_Y, WORLD_H, WORLD_W};
use std::f32::consts::PI;

pub const BOARD_W: i32 = WORLD_W as i32;
pub const BOARD_H: i32 = WORLD_H as i32;

#[inline]
fn rgb(r: u32, g: u32, b: u32) -> u32 {
    ((r & 255) << 16) | ((g & 255) << 8) | (b & 255)
}
#[inline]
fn c_r(c: u32) -> u32 {
    (c >> 16) & 255
}
#[inline]
fn c_g(c: u32) -> u32 {
    (c >> 8) & 255
}
#[inline]
fn c_b(c: u32) -> u32 {
    c & 255
}
#[inline]
fn lerp_u8(a: u32, b: u32, t: f32) -> u32 {
    (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u32
}
#[inline]
fn lerp_color(a: u32, b: u32, t: f32) -> u32 {
    rgb(
        lerp_u8(c_r(a), c_r(b), t),
        lerp_u8(c_g(a), c_g(b), t),
        lerp_u8(c_b(a), c_b(b), t),
    )
}

#[inline]
fn blend_px(buf: &mut [u32], w: i32, h: i32, x: i32, y: i32, color: u32, alpha: u8) {
    if x < 0 || y < 0 || x >= w || y >= h || alpha == 0 {
        return;
    }
    let idx = (y * w + x) as usize;
    let dst = buf[idx];
    let sa = alpha as u32;
    let inv = 255 - sa;
    buf[idx] = rgb(
        (c_r(color) * sa + c_r(dst) * inv) / 255,
        (c_g(color) * sa + c_g(dst) * inv) / 255,
        (c_b(color) * sa + c_b(dst) * inv) / 255,
    );
}

#[inline]
fn add_px(buf: &mut [u32], w: i32, h: i32, x: i32, y: i32, color: u32, alpha: u8) {
    if x < 0 || y < 0 || x >= w || y >= h || alpha == 0 {
        return;
    }
    let idx = (y * w + x) as usize;
    let dst = buf[idx];
    let sa = alpha as u32;
    buf[idx] = rgb(
        (c_r(dst) + c_r(color) * sa / 255).min(255),
        (c_g(dst) + c_g(color) * sa / 255).min(255),
        (c_b(dst) + c_b(color) * sa / 255).min(255),
    );
}

#[inline]
fn in_round_rect(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, rad: f32) -> bool {
    let r = rad.min(w * 0.5).min(h * 0.5).max(0.0);
    let lo_x = x + r;
    let hi_x = lo_x + (w - 2.0 * r).max(0.0);
    let lo_y = y + r;
    let hi_y = lo_y + (h - 2.0 * r).max(0.0);
    let cx = px.clamp(lo_x, hi_x);
    let cy = py.clamp(lo_y, hi_y);
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy <= r * r
}

#[allow(clippy::too_many_arguments)]
fn fill_round_rect(
    buf: &mut [u32],
    w: i32,
    h: i32,
    x: f32,
    y: f32,
    rw: f32,
    rh: f32,
    rad: f32,
    top: u32,
    bottom: u32,
    alpha: u8,
) {
    let x0 = (x.floor() as i32 - 1).max(0);
    let y0 = (y.floor() as i32 - 1).max(0);
    let x1 = ((x + rw).ceil() as i32 + 1).min(w - 1);
    let y1 = ((y + rh).ceil() as i32 + 1).min(h - 1);
    for py in y0..=y1 {
        let fy = py as f32 + 0.5;
        let t = ((fy - y) / rh.max(1.0)).clamp(0.0, 1.0);
        let color = lerp_color(top, bottom, t);
        for px in x0..=x1 {
            let fx = px as f32 + 0.5;
            if in_round_rect(fx, fy, x, y, rw, rh, rad) {
                blend_px(buf, w, h, px, py, color, alpha);
            }
        }
    }
}

fn fill_circle(buf: &mut [u32], w: i32, h: i32, cx: f32, cy: f32, r: f32, color: u32, alpha: u8) {
    let x0 = (cx - r - 1.0).floor() as i32;
    let y0 = (cy - r - 1.0).floor() as i32;
    let x1 = (cx + r + 1.0).ceil() as i32;
    let y1 = (cy + r + 1.0).ceil() as i32;
    let r2 = r * r;
    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - cy;
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            if dx * dx + dy * dy <= r2 {
                blend_px(buf, w, h, x, y, color, alpha);
            }
        }
    }
}

fn fill_circle_grad(
    buf: &mut [u32],
    w: i32,
    h: i32,
    cx: f32,
    cy: f32,
    r: f32,
    center_color: u32,
    edge_color: u32,
    alpha: u8,
) {
    let x0 = (cx - r - 1.0).floor() as i32;
    let y0 = (cy - r - 1.0).floor() as i32;
    let x1 = (cx + r + 1.0).ceil() as i32;
    let y1 = (cy + r + 1.0).ceil() as i32;
    let r2 = r * r;
    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - cy;
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            let d2 = dx * dx + dy * dy;
            if d2 <= r2 {
                let t = (d2 / r2).sqrt();
                // Light bias toward top-left.
                let light = ((dx + dy) / r * 0.25).clamp(-0.2, 0.2);
                let color = lerp_color(center_color, edge_color, (t + light).clamp(0.0, 1.0));
                blend_px(buf, w, h, x, y, color, alpha);
            }
        }
    }
}

fn circle_add(buf: &mut [u32], w: i32, h: i32, cx: f32, cy: f32, r: f32, color: u32, alpha: u8) {
    let x0 = (cx - r - 1.0).floor() as i32;
    let y0 = (cy - r - 1.0).floor() as i32;
    let x1 = (cx + r + 1.0).ceil() as i32;
    let y1 = (cy + r + 1.0).ceil() as i32;
    let r2 = r * r;
    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - cy;
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            if dx * dx + dy * dy <= r2 {
                add_px(buf, w, h, x, y, color, alpha);
            }
        }
    }
}

fn fill_ellipse(buf: &mut [u32], w: i32, h: i32, cx: f32, cy: f32, rx: f32, ry: f32, color: u32, alpha: u8) {
    let x0 = (cx - rx - 1.0).floor() as i32;
    let y0 = (cy - ry - 1.0).floor() as i32;
    let x1 = (cx + rx + 1.0).ceil() as i32;
    let y1 = (cy + ry + 1.0).ceil() as i32;
    for y in y0..=y1 {
        let dy = (y as f32 + 0.5 - cy) / ry;
        for x in x0..=x1 {
            let dx = (x as f32 + 0.5 - cx) / rx;
            if dx * dx + dy * dy <= 1.0 {
                blend_px(buf, w, h, x, y, color, alpha);
            }
        }
    }
}

fn radial_glow_add(buf: &mut [u32], w: i32, h: i32, cx: f32, cy: f32, radius: f32, color: u32, strength: f32) {
    let x0 = (cx - radius).floor() as i32;
    let y0 = (cy - radius).floor() as i32;
    let x1 = (cx + radius).ceil() as i32;
    let y1 = (cy + radius).ceil() as i32;
    let r2 = radius * radius;
    for y in y0.max(0)..=y1.min(h - 1) {
        let dy = y as f32 + 0.5 - cy;
        for x in x0.max(0)..=x1.min(w - 1) {
            let dx = x as f32 + 0.5 - cx;
            let d2 = dx * dx + dy * dy;
            if d2 <= r2 {
                let t = 1.0 - d2 / r2;
                let a = (t * t * strength).clamp(0.0, 255.0) as u8;
                add_px(buf, w, h, x, y, color, a);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_line_thick(
    buf: &mut [u32],
    w: i32,
    h: i32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    thickness: f32,
    color: u32,
    alpha: u8,
) {
    let half = thickness * 0.5;
    let x0 = (x1.min(x2) - half - 1.0).floor() as i32;
    let y0 = (y1.min(y2) - half - 1.0).floor() as i32;
    let xx1 = (x1.max(x2) + half + 1.0).ceil() as i32;
    let yy1 = (y1.max(y2) + half + 1.0).ceil() as i32;
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len2 = dx * dx + dy * dy;
    for y in y0.max(0)..=yy1.min(h - 1) {
        for x in x0.max(0)..=xx1.min(w - 1) {
            let px = x as f32 + 0.5 - x1;
            let py = y as f32 + 0.5 - y1;
            let t = if len2 > 0.0001 {
                ((px * dx + py * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let cxp = px - dx * t;
            let cyp = py - dy * t;
            if cxp * cxp + cyp * cyp <= half * half {
                blend_px(buf, w, h, x, y, color, alpha);
            }
        }
    }
}

fn fill_triangle(
    buf: &mut [u32],
    w: i32,
    h: i32,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    color: u32,
    alpha: u8,
) {
    let minx = p0.0.min(p1.0).min(p2.0).floor() as i32;
    let maxx = p0.0.max(p1.0).max(p2.0).ceil() as i32;
    let miny = p0.1.min(p1.1).min(p2.1).floor() as i32;
    let maxy = p0.1.max(p1.1).max(p2.1).ceil() as i32;
    let sign = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        (a.0 - c.0) * (b.1 - c.1) - (b.0 - c.0) * (a.1 - c.1)
    };
    let d1 = sign(p0, p1, p2);
    for y in miny.max(0)..=maxy.min(h - 1) {
        let py = y as f32 + 0.5;
        for x in minx.max(0)..=maxx.min(w - 1) {
            let px = x as f32 + 0.5;
            let d2 = sign((px, py), p1, p2);
            let d3 = sign(p0, (px, py), p2);
            let inside = if d1 < 0.0 {
                d2 <= 0.0 && d3 <= 0.0 && sign(p0, p1, (px, py)) <= 0.0
            } else {
                d2 >= 0.0 && d3 >= 0.0 && sign(p0, p1, (px, py)) >= 0.0
            };
            if inside {
                blend_px(buf, w, h, x, y, color, alpha);
            }
        }
    }
}

fn ring_draw(
    buf: &mut [u32],
    w: i32,
    h: i32,
    cx: f32,
    cy: f32,
    radius: f32,
    thickness: f32,
    color: u32,
    alpha: u8,
) {
    if radius <= 0.0 {
        return;
    }
    let x0 = (cx - radius - thickness).floor() as i32;
    let y0 = (cy - radius - thickness).floor() as i32;
    let x1 = (cx + radius + thickness).ceil() as i32;
    let y1 = (cy + radius + thickness).ceil() as i32;
    let r_in = (radius - thickness).max(0.0);
    let ri2 = r_in * r_in;
    let ro2 = (radius + thickness) * (radius + thickness);
    for y in y0.max(0)..=y1.min(h - 1) {
        let dy = y as f32 + 0.5 - cy;
        for x in x0.max(0)..=x1.min(w - 1) {
            let dx = x as f32 + 0.5 - cx;
            let d2 = dx * dx + dy * dy;
            if d2 >= ri2 && d2 <= ro2 {
                add_px(buf, w, h, x, y, color, alpha);
            }
        }
    }
}

pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub gravity: f32,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub color: u32,
}

pub struct Ring {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub speed: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: u32,
}

pub struct Fx {
    pub particles: Vec<Particle>,
    pub rings: Vec<Ring>,
    pub flash: f32,
    rng: u64,
}

impl Fx {
    pub fn new(seed: u64) -> Self {
        Self {
            particles: Vec::new(),
            rings: Vec::new(),
            flash: 0.0,
            rng: seed.max(1),
        }
    }

    fn rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x & 0xFFFFFF) as f32 / 0xFFFFFF as f32
    }

    fn burst(&mut self, cx: f32, cy: f32, colors: &[u32], count: usize, speed_min: f32, speed_max: f32) {
        for _ in 0..count {
            let ang = self.rand() * PI * 2.0;
            let speed = speed_min + self.rand() * (speed_max - speed_min);
            let life = 0.35 + self.rand() * 0.55;
            let size = 1.6 + self.rand() * 2.8;
            let color = colors[(self.rand() * colors.len() as f32) as usize % colors.len()];
            self.particles.push(Particle {
                x: cx,
                y: cy,
                vx: ang.cos() * speed,
                vy: ang.sin() * speed - 30.0,
                gravity: 240.0,
                life,
                max_life: life,
                size,
                color,
            });
        }
    }

    pub fn spawn_block(&mut self, x: f32, y: f32, mat: Material) {
        match mat {
            Material::Wood => {
                self.burst(x, y, &[0xB5652F, 0xE08A3C, 0xFFD08A, 0x6B3A1B], 16, 40.0, 170.0);
                self.rings.push(Ring { x, y, radius: 5.0, speed: 100.0, life: 0.35, max_life: 0.35, color: 0xFFC06A });
            }
            Material::Ice => {
                self.burst(x, y, &[0xBFF6FF, 0x7FDBF5, 0xFFFFFF, 0x3AAED4], 20, 55.0, 210.0);
                self.rings.push(Ring { x, y, radius: 5.0, speed: 130.0, life: 0.4, max_life: 0.4, color: 0xBFF6FF });
            }
            Material::Stone => {
                self.burst(x, y, &[0xA7B2BF, 0x7D8A99, 0xD7DEE6, 0x515B66], 16, 40.0, 160.0);
                self.rings.push(Ring { x, y, radius: 5.0, speed: 95.0, life: 0.35, max_life: 0.35, color: 0xD7DEE6 });
            }
        }
    }

    pub fn spawn_pig(&mut self, x: f32, y: f32) {
        self.flash = 0.6;
        self.burst(x, y, &[0x8FE388, 0x5BBF62, 0xFFFFFF, 0xFFD166, 0xFF9BB5], 26, 55.0, 220.0);
        for k in 0..2 {
            self.rings.push(Ring {
                x,
                y,
                radius: 5.0 + k as f32 * 5.0,
                speed: 120.0 + k as f32 * 60.0,
                life: 0.5,
                max_life: 0.5,
                color: if k == 0 { 0x9BFF7A } else { 0xFFD166 },
            });
        }
    }

    pub fn spawn_impact(&mut self, x: f32, y: f32, strength: f32) {
        let n = ((strength / 30.0) as usize).clamp(2, 10);
        self.burst(x, y, &[0xFFFFFF, 0xFFE8B0, 0xFFD166], n, 25.0, 90.0 + strength * 0.4);
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.vy += p.gravity * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vx *= 0.985;
            p.vy *= 0.985;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        for r in &mut self.rings {
            r.radius += r.speed * dt;
            r.life -= dt;
        }
        self.rings.retain(|r| r.life > 0.0);
        self.flash = (self.flash - dt * 2.8).max(0.0);
    }
}

pub struct Renderer {
    bg: Vec<u32>,
}

impl Renderer {
    pub fn new() -> Self {
        let mut bg = vec![0u32; (BOARD_W * BOARD_H) as usize];
        build_background(&mut bg);
        Self { bg }
    }

    pub fn draw(&self, canvas: &mut [u32], game: &AngryGame, time: f32, fx: &Fx) {
        let w = BOARD_W;
        let h = BOARD_H;
        assert!(canvas.len() >= self.bg.len());
        canvas[..self.bg.len()].copy_from_slice(&self.bg);

        // Slingshot behind the bird.
        draw_slingshot(canvas, w, h, game, time, false);

        // Structures and targets.
        for b in &game.blocks {
            if b.alive {
                draw_block(canvas, w, h, b);
            }
        }
        for p in &game.pigs {
            if p.alive {
                draw_pig(canvas, w, h, p);
            }
        }

        // Aiming trajectory dots.
        for (i, &(x, y)) in game.aim_preview(16).iter().enumerate() {
            let alpha = (190u8).saturating_sub(i as u8 * 8);
            circle_add(canvas, w, h, x, y, 3.0 - i as f32 * 0.08, 0xFFF3B0, alpha);
            fill_circle(canvas, w, h, x, y, 1.6, 0xFFFFFF, 230);
        }

        // Flight trail.
        let trail_len = game.trail.len();
        for (i, &(x, y)) in game.trail.iter().enumerate() {
            let t = (i + 1) as f32 / trail_len.max(1) as f32;
            let alpha = (t * 130.0) as u8;
            fill_circle(canvas, w, h, x, y, 2.0 + t * 2.2, 0xFFF3B0, alpha);
        }

        // Bird.
        if !matches!(game.phase, Phase::LevelClear | Phase::LevelFailed) || game.bird.launched {
            draw_bird(canvas, w, h, game);
        }

        // Front rubber band overlay when aiming.
        if game.phase == Phase::Aiming || game.phase == Phase::Intro {
            draw_front_band(canvas, w, h, game);
        }

        // FX particles / rings.
        for p in &fx.particles {
            let t = (p.life / p.max_life).clamp(0.0, 1.0);
            let a = (t * 235.0) as u8;
            fill_circle(canvas, w, h, p.x, p.y, p.size * (0.45 + 0.7 * t), p.color, a);
        }
        for ring in &fx.rings {
            let t = (ring.life / ring.max_life).clamp(0.0, 1.0);
            ring_draw(canvas, w, h, ring.x, ring.y, ring.radius, 2.2, ring.color, (t * 190.0) as u8);
        }
        if fx.flash > 0.0 {
            let a = (fx.flash * 45.0) as u8;
            let sa = a as u32;
            let inv = 255 - sa;
            for px in canvas[..self.bg.len()].iter_mut() {
                let old = *px;
                *px = rgb(
                    (c_r(old) + 120 * sa / 255).min(255),
                    c_g(old) * inv / 255,
                    c_b(old) * inv / 255,
                );
            }
        }
    }
}

fn build_background(buf: &mut [u32]) {
    let w = BOARD_W;
    let h = BOARD_H;
    let ground = GROUND_Y as i32;
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let fy = y as f32 / ground.max(1) as f32;
            let mut c = if y < ground {
                // Sky gradient: deep blue above -> warm golden horizon.
                let t = fy.clamp(0.0, 1.0);
                let top = 0x245895;
                let mid = 0x6FA8D6;
                let horizon = 0xFFD39A;
                if t < 0.55 {
                    lerp_color(top, mid, t / 0.55)
                } else {
                    lerp_color(mid, horizon, (t - 0.55) / 0.45)
                }
            } else {
                // Soil gradient below grass line, drawn later with grass overlay.
                let t = (y - ground) as f32 / (h - ground) as f32;
                lerp_color(0x4B2D1B, 0x24140C, t)
            };

            // Warm sun glow top-right.
            let dx = (x as f32 - 515.0) / 115.0;
            let dy = (y as f32 - 76.0) / 115.0;
            let d2 = dx * dx + dy * dy;
            if y < ground && d2 < 1.0 {
                let glow = (1.0 - d2).powf(2.2);
                c = rgb(
                    (c_r(c) as f32 + glow * 55.0).min(255.0) as u32,
                    (c_g(c) as f32 + glow * 45.0).min(255.0) as u32,
                    (c_b(c) as f32 + glow * 20.0).min(255.0) as u32,
                );
            }
            // Far mountains (blue-green silhouettes) behind playfield.
            if y < ground {
                let ridge1 = 218.0 + (fx * 7.0).sin() * 20.0 + (fx * 17.0).sin() * 8.0;
                let ridge2 = 254.0 + (fx * 5.0 + 1.0).sin() * 18.0 + (fx * 13.0).sin() * 7.0;
                if (y as f32) > ridge1 {
                    c = lerp_color(c, 0x4E7C8F, 0.72);
                }
                if (y as f32) > ridge2 {
                    c = lerp_color(c, 0x3B6650, 0.78);
                }
            }

            // Ground grass band + darker edge.
            if y >= ground {
                let t = (y - ground) as f32 / (h - ground) as f32;
                if y < ground + 8 {
                    let gt = (y - ground) as f32 / 8.0;
                    c = lerp_color(0x4CAF50, 0x2E7D32, gt);
                } else if y == ground + 8 {
                    c = 0x1E4D24;
                } else {
                    c = lerp_color(0x4B2D1B, 0x24140C, t);
                    // soil speckles
                    let hash = ((x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663)) as u32;
                    if hash % 37 == 0 {
                        c = lerp_color(c, 0x6B4528, 0.55);
                    }
                }
            }

            // Soft vignette.
            let vx = (fx - 0.5).abs() * 2.0;
            let vy = ((y as f32 / h as f32) - 0.5).abs() * 2.0;
            let vig = ((vx * vx * vx * 0.35) + (vy * vy * vy * 0.25)).clamp(0.0, 1.0);
            c = rgb(
                (c_r(c) as f32 * (1.0 - vig * 0.45)) as u32,
                (c_g(c) as f32 * (1.0 - vig * 0.4)) as u32,
                (c_b(c) as f32 * (1.0 - vig * 0.32)) as u32,
            );
            buf[(y * w + x) as usize] = c;
        }
    }
    // Puffy clouds.
    let clouds = [(120.0, 96.0, 1.0), (310.0, 74.0, 0.8), (450.0, 132.0, 0.65)];
    for &(cx, cy, s) in &clouds {
        let base = 0xFDF6E8;
        for &(ox, oy, r) in &[
            (-26.0, 4.0, 15.0),
            (-8.0, -4.0, 19.0),
            (14.0, -2.0, 17.0),
            (32.0, 5.0, 13.0),
            (2.0, 8.0, 18.0),
        ] {
            fill_circle(buf, w, h, cx + ox * s, cy + oy * s, r * s, base, 185);
        }
    }
    // Grass tufts and small flowers on the ground line.
    for i in 0..26 {
        let x = 10.0 + i as f32 * 23.0 + ((i * 37) % 11) as f32;
        let blade = 0x66C96A;
        draw_line_thick(buf, w, h, x, GROUND_Y, x - 3.0, GROUND_Y - 8.0 - (i % 3) as f32 * 2.0, 2.0, blade, 210);
        draw_line_thick(buf, w, h, x + 1.0, GROUND_Y, x + 4.0, GROUND_Y - 6.0, 2.0, 0x3E9E4D, 200);
        if i % 5 == 0 {
            fill_circle(buf, w, h, x + 2.0, GROUND_Y - 7.0, 1.8, 0xFFE8A3, 220);
        }
    }
}

fn draw_slingshot(buf: &mut [u32], w: i32, h: i32, game: &AngryGame, _time: f32, front_only: bool) {
    let (ax, ay) = SLING_ANCHOR;
    if !front_only {
        // Post shadow + wooden trunk and fork.
        let wood_dark = 0x5A3218;
        let wood_mid = 0x8A4B23;
        let wood_light = 0xB56A35;
        draw_line_thick(buf, w, h, ax, GROUND_Y + 2.0, ax, ay + 26.0, 13.0, wood_dark, 255);
        draw_line_thick(buf, w, h, ax, GROUND_Y + 2.0, ax, ay + 26.0, 8.0, wood_mid, 255);
        draw_line_thick(buf, w, h, ax - 1.0, GROUND_Y - 2.0, ax - 1.0, ay + 28.0, 2.0, wood_light, 150);
        // Fork arms.
        let left_tip = (ax - 14.0, ay - 5.0);
        let right_tip = (ax + 14.0, ay - 5.0);
        for &(tx, ty) in &[left_tip, right_tip] {
            draw_line_thick(buf, w, h, ax, ay + 26.0, tx, ty, 10.0, wood_dark, 255);
            draw_line_thick(buf, w, h, ax, ay + 26.0, tx, ty, 6.0, wood_mid, 255);
            draw_line_thick(buf, w, h, ax - 0.5, ay + 24.0, tx - 0.5, ty, 1.8, wood_light, 160);
        }
        // Base grass shadow.
        fill_ellipse(buf, w, h, ax, GROUND_Y + 2.0, 24.0, 5.0, 0x1D3A20, 160);
    }
    // Rubber bands to bird position while aiming.
    let (bx, by) = if game.phase == Phase::Intro {
        (SLING_ANCHOR.0, SLING_ANCHOR.1)
    } else {
        (game.bird.x, game.bird.y)
    };
    if matches!(game.phase, Phase::Intro | Phase::Aiming) {
        let left_tip = (ax - 14.0, ay - 5.0);
        let right_tip = (ax + 14.0, ay - 5.0);
        let band = 0x3A1D12;
        draw_line_thick(buf, w, h, left_tip.0, left_tip.1, bx - 4.0, by - 2.0, 5.0, band, 250);
        draw_line_thick(buf, w, h, right_tip.0, right_tip.1, bx + 4.0, by - 2.0, 5.0, 0x4A2718, 230);
        // Leather pouch.
        fill_circle(buf, w, h, bx, by - 1.0, 7.0, 0x3A1D12, 190);
    }
}

fn draw_front_band(buf: &mut [u32], w: i32, h: i32, game: &AngryGame) {
    let (ax, ay) = SLING_ANCHOR;
    let left_tip = (ax - 14.0, ay - 5.0);
    let (bx, by) = (game.bird.x, game.bird.y);
    // Front strap segment over the bird for depth.
    draw_line_thick(buf, w, h, left_tip.0, left_tip.1, bx - 6.0, by - 1.0, 3.5, 0x2A140C, 220);
}

fn draw_block(buf: &mut [u32], w: i32, h: i32, b: &Block) {
    let x = b.x - b.w * 0.5;
    let y = b.y - b.h * 0.5;
    let rad = 3.0;
    // Soft drop shadow on the ground-side.
    if (b.y + b.h * 0.5) > GROUND_Y - 3.0 {
        fill_ellipse(buf, w, h, b.x + 2.0, GROUND_Y + 2.0, b.w * 0.6, 4.0, 0x142815, 120);
    }
    let (top, bottom, edge, detail) = match b.mat {
        Material::Wood => (0xC1783A, 0x7D4520, 0x4E2912, 0x5E3218),
        Material::Ice => (0xD9FCFF, 0x6CCBE8, 0xE8FDFF, 0x3A9FBF),
        Material::Stone => (0xC2CBD6, 0x6E7B89, 0x3F4954, 0x586472),
    };
    fill_round_rect(buf, w, h, x - 1.5, y - 1.5, b.w + 3.0, b.h + 3.0, rad + 1.0, edge, edge, 170);
    fill_round_rect(buf, w, h, x, y, b.w, b.h, rad, top, bottom, 255);
    // Bevel highlight strip.
    fill_round_rect(buf, w, h, x + 2.0, y + 1.8, (b.w - 4.0).max(2.0), 2.0, 1.0, 0xFFFFFF, 0xFFFFFF, 75);
    match b.mat {
        Material::Wood => {
            // Grain lines.
            let horizontal = b.w > b.h;
            if horizontal {
                for i in 1..3 {
                    let ly = y + b.h * (i as f32 / 3.0);
                    draw_line_thick(buf, w, h, x + 4.0, ly, x + b.w - 5.0, ly + 0.6, 1.0, detail, 110);
                }
            } else {
                for i in 1..3 {
                    let lx = x + b.w * (i as f32 / 3.0);
                    draw_line_thick(buf, w, h, lx, y + 4.0, lx + 0.5, y + b.h - 5.0, 1.0, detail, 110);
                }
            }
            // Nails.
            for (nx, ny) in [
                (x + 4.5, y + 4.5),
                (x + b.w - 4.5, y + 4.5),
                (x + 4.5, y + b.h - 4.5),
                (x + b.w - 4.5, y + b.h - 4.5),
            ] {
                fill_circle(buf, w, h, nx, ny, 1.3, 0x3C1F0D, 220);
                fill_circle(buf, w, h, nx - 0.4, ny - 0.4, 0.55, 0xF1C28A, 180);
            }
        }
        Material::Ice => {
            // Diagonal shine and inner fracture lines.
            draw_line_thick(
                buf,
                w,
                h,
                x + b.w * 0.25,
                y + b.h * 0.9,
                x + b.w * 0.65,
                y + b.h * 0.1,
                3.0,
                0xFFFFFF,
                95,
            );
            draw_line_thick(
                buf,
                w,
                h,
                x + b.w * 0.15,
                y + b.h * 0.65,
                x + b.w * 0.35,
                y + b.h * 0.15,
                1.5,
                0xFFFFFF,
                90,
            );
            draw_line_thick(
                buf,
                w,
                h,
                x + b.w * 0.68,
                y + b.h * 0.85,
                x + b.w * 0.86,
                y + b.h * 0.45,
                1.2,
                0xFFFFFF,
                120,
            );
        }
        Material::Stone => {
            // Speckles and bevel dots.
            let mut seed = ((b.x as u32) << 16) ^ (b.y as u32) ^ 0x9E3779B9;
            for _ in 0..10 {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let px = x + 3.0 + (seed % ((b.w - 6.0).max(4.0) as u32)) as f32;
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let py = y + 3.0 + (seed % ((b.h - 6.0).max(4.0) as u32)) as f32;
                fill_circle(buf, w, h, px, py, 1.1, 0x4B5560, 140);
            }
            fill_round_rect(buf, w, h, x + 2.0, y + b.h - 4.0, b.w - 4.0, 2.0, 1.0, 0x2E3640, 0x2E3640, 110);
        }
    }
    // Damage cracks.
    let ratio = (b.hp / b.max_hp).clamp(0.0, 1.0);
    let crack = 0x1B120E;
    if ratio < 0.72 {
        draw_line_thick(buf, w, h, x + b.w * 0.35, y + 2.0, x + b.w * 0.5, y + b.h * 0.45, 1.3, crack, 190);
        draw_line_thick(buf, w, h, x + b.w * 0.5, y + b.h * 0.45, x + b.w * 0.38, y + b.h * 0.7, 1.2, crack, 180);
    }
    if ratio < 0.38 {
        draw_line_thick(buf, w, h, x + b.w * 0.68, y + b.h * 0.25, x + b.w * 0.55, y + b.h * 0.6, 1.3, crack, 190);
        draw_line_thick(buf, w, h, x + b.w * 0.55, y + b.h * 0.6, x + b.w * 0.72, y + b.h * 0.85, 1.2, crack, 180);
    }
    if b.spark > 0.0 {
        fill_round_rect(
            buf,
            w,
            h,
            x,
            y,
            b.w,
            b.h,
            rad,
            0xFFFFFF,
            0xFFFFFF,
            (b.spark * 90.0) as u8,
        );
    }
}

fn draw_pig(buf: &mut [u32], w: i32, h: i32, p: &Pig) {
    let r = p.r;
    let cx = p.x;
    let cy = p.y;
    let hurt = (p.hurt_flash * 70.0) as u8;
    // Ears.
    fill_circle(buf, w, h, cx - r * 0.55, cy - r * 0.82, r * 0.3, 0x5BBF62, 240);
    fill_circle(buf, w, h, cx + r * 0.55, cy - r * 0.82, r * 0.3, 0x5BBF62, 240);
    fill_circle(buf, w, h, cx - r * 0.55, cy - r * 0.82, r * 0.14, 0x3E8E49, 220);
    fill_circle(buf, w, h, cx + r * 0.55, cy - r * 0.82, r * 0.14, 0x3E8E49, 220);
    // Body outline + gradient.
    fill_circle_grad(buf, w, h, cx, cy, r + 1.5, 0x2D5E34, 0x2D5E34, 220);
    fill_circle_grad(buf, w, h, cx, cy, r, 0xB9F5A8, 0x5BBF62, 255);
    // Belly highlight.
    fill_ellipse(buf, w, h, cx - r * 0.25, cy - r * 0.25, r * 0.45, r * 0.32, 0xE6FFD8, 105);
    // Snout.
    fill_ellipse(buf, w, h, cx, cy + r * 0.22, r * 0.48, r * 0.32, 0x9EE58D, 255);
    fill_circle(buf, w, h, cx - r * 0.16, cy + r * 0.22, r * 0.09, 0x2E7D32, 255);
    fill_circle(buf, w, h, cx + r * 0.16, cy + r * 0.22, r * 0.09, 0x2E7D32, 255);
    // Eyes.
    for s in [-1.0f32, 1.0] {
        let ex = cx + s * r * 0.32 - r * 0.03;
        let ey = cy - r * 0.28;
        fill_circle(buf, w, h, ex, ey, r * 0.21, 0xFFFFFF, 255);
        fill_circle(buf, w, h, ex + s * r * 0.04, ey + r * 0.03, r * 0.105, 0x172019, 255);
        fill_circle(buf, w, h, ex + s * r * 0.04 - 0.5, ey + r * 0.03 - 0.6, r * 0.04, 0xFFFFFF, 230);
    }
    // Angry brows.
    draw_line_thick(
        buf,
        w,
        h,
        cx - r * 0.55,
        cy - r * 0.55,
        cx - r * 0.15,
        cy - r * 0.46,
        1.6,
        0x1F4D2A,
        220,
    );
    draw_line_thick(
        buf,
        w,
        h,
        cx + r * 0.55,
        cy - r * 0.55,
        cx + r * 0.15,
        cy - r * 0.46,
        1.6,
        0x1F4D2A,
        220,
    );
    // Damage cracks / hurt tint.
    let ratio = (p.hp / p.max_hp).clamp(0.0, 1.0);
    if ratio < 0.65 {
        draw_line_thick(buf, w, h, cx - r * 0.6, cy - r * 0.1, cx - r * 0.15, cy + r * 0.15, 1.3, 0x1E4D27, 220);
    }
    if ratio < 0.35 {
        draw_line_thick(buf, w, h, cx + r * 0.2, cy - r * 0.5, cx + r * 0.55, cy + r * 0.05, 1.3, 0x1E4D27, 220);
    }
    if hurt > 0 {
        fill_circle(buf, w, h, cx, cy, r, 0xFF4D4D, hurt);
    }
}

fn draw_bird(buf: &mut [u32], w: i32, h: i32, game: &AngryGame) {
    let bx = game.bird.x;
    let by = game.bird.y;
    let r = game.bird.r;
    let aiming = game.dragging;
    let scale = if aiming { 1.04 } else { 1.0 };
    let r = r * scale;

    // Direction: look right normally, follow velocity when flying.
    let (dirx, diry) = if game.bird.launched && game.bird.active {
        let sp = (game.bird.vx * game.bird.vx + game.bird.vy * game.bird.vy).sqrt().max(0.01);
        (game.bird.vx / sp, game.bird.vy / sp)
    } else {
        (1.0, 0.0)
    };
    let perp = (-diry, dirx);

    // Body drop shadow/glow.
    radial_glow_add(buf, w, h, bx, by, r * 1.7, 0xFF7A45, 28.0);
    // Tail feathers (behind, opposite facing).
    for i in [-1.0f32, 0.0, 1.0] {
        let tx = bx - dirx * r * 1.05 + perp.0 * i * r * 0.35;
        let ty = by - diry * r * 1.05 + perp.1 * i * r * 0.45;
        draw_line_thick(
            buf,
            w,
            h,
            bx - dirx * r * 0.65,
            by - diry * r * 0.65,
            tx - dirx * r * 0.45,
            ty - diry * r * 0.45,
            4.0,
            0x2A0B10,
            245,
        );
    }
    // Body with dark outline + crimson gradient.
    fill_circle(buf, w, h, bx, by, r + 1.6, 0x3A0A12, 245);
    fill_circle_grad(buf, w, h, bx, by, r, 0xFF6B5E, 0xB80F2A, 255);
    // Belly patch.
    fill_circle(buf, w, h, bx + dirx * r * 0.15, by + diry * r * 0.15 + r * 0.34, r * 0.48, 0xFFE7C2, 220);
    // Head crest tuft.
    fill_triangle(
        buf,
        w,
        h,
        (bx - dirx * r * 0.15, by - r * 0.85),
        (bx - dirx * r * 0.55, by - r * 1.28),
        (bx + dirx * r * 0.12, by - r * 1.0),
        0x3A0A12,
        245,
    );
    fill_triangle(
        buf,
        w,
        h,
        (bx - dirx * r * 0.08, by - r * 0.95),
        (bx - dirx * r * 0.42, by - r * 1.18),
        (bx + dirx * r * 0.05, by - r * 1.0),
        0xD81B30,
        255,
    );
    // Eyes.
    for s in [-1.0f32, 1.0] {
        let ex = bx + dirx * r * 0.32 + perp.0 * s * r * 0.3;
        let ey = by + diry * r * 0.32 + perp.1 * s * r * 0.3 - r * 0.28;
        fill_circle(buf, w, h, ex, ey, r * 0.29, 0xFFFFFF, 255);
        fill_circle(
            buf,
            w,
            h,
            ex + dirx * r * 0.08,
            ey + diry * r * 0.05,
            r * 0.14,
            0x121419,
            255,
        );
        fill_circle(buf, w, h, ex + dirx * r * 0.05 - 0.5, ey - 0.8, r * 0.055, 0xFFFFFF, 240);
        // Angry eyebrow.
        let bx1 = ex - r * 0.27;
        let bx2 = ex + r * 0.27;
        let brow_y = ey - r * 0.27;
        draw_line_thick(
            buf,
            w,
            h,
            bx1,
            brow_y + if s > 0.0 { -1.5 } else { 1.5 },
            bx2,
            brow_y + if s > 0.0 { 1.5 } else { -1.5 },
            2.2,
            0x2A0B10,
            245,
        );
    }
    // Beak (orange triangle pointing in direction of travel).
    let beak_base_x = bx + dirx * r * 0.55;
    let beak_base_y = by + diry * r * 0.55 + r * 0.05;
    let p0 = (
        beak_base_x + perp.0 * r * 0.32,
        beak_base_y + perp.1 * r * 0.32,
    );
    let p1 = (
        beak_base_x - perp.0 * r * 0.32,
        beak_base_y - perp.1 * r * 0.32,
    );
    let p2 = (beak_base_x + dirx * r * 0.68, beak_base_y + diry * r * 0.68);
    fill_triangle(buf, w, h, p0, p1, p2, 0x2A1206, 255);
    let inner0 = (lerp(p0.0, p2.0, 0.15), lerp(p0.1, p2.1, 0.15));
    let inner1 = (lerp(p1.0, p2.0, 0.15), lerp(p1.1, p2.1, 0.15));
    let inner2 = (lerp(beak_base_x, p2.0, 0.82), lerp(beak_base_y, p2.1, 0.82));
    fill_triangle(buf, w, h, inner0, inner1, inner2, 0xFFB703, 255);
    fill_triangle(
        buf,
        w,
        h,
        inner0,
        inner1,
        (beak_base_x, beak_base_y + 0.5),
        0xFFD166,
        255,
    );
    // Glossy highlight.
    fill_ellipse(
        buf,
        w,
        h,
        bx - r * 0.32,
        by - r * 0.42,
        r * 0.28,
        r * 0.16,
        0xFFFFFF,
        160,
    );
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
