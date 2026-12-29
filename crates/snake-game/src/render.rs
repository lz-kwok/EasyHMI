//! Software pixel renderer for the Neon Snake playfield (ARGB/XRGB8888 u32 buffer).

use snake_core::{Game, COLS, ROWS};
use std::f32::consts::PI;

pub const CELL: i32 = 24;
pub const BOARD_W: i32 = COLS * CELL; // 600
pub const BOARD_H: i32 = ROWS * CELL; // 408
// 画布本身已有 10px 面板留白；这里不额外裁切边缘格，避免边角障碍物/食物缺失。
const CLIP_MARGIN: i32 = 0;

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
    if x < CLIP_MARGIN
        || y < CLIP_MARGIN
        || x >= w - CLIP_MARGIN
        || y >= h - CLIP_MARGIN
        || alpha == 0
    {
        return;
    }
    let idx = (y * w + x) as usize;
    let dst = buf[idx];
    let sa = alpha as u32;
    let inv = 255 - sa;
    let r = (c_r(color) * sa + c_r(dst) * inv) / 255;
    let g = (c_g(color) * sa + c_g(dst) * inv) / 255;
    let b = (c_b(color) * sa + c_b(dst) * inv) / 255;
    buf[idx] = rgb(r, g, b);
}

#[inline]
fn add_px(buf: &mut [u32], w: i32, h: i32, x: i32, y: i32, color: u32, alpha: u8) {
    if x < CLIP_MARGIN
        || y < CLIP_MARGIN
        || x >= w - CLIP_MARGIN
        || y >= h - CLIP_MARGIN
        || alpha == 0
    {
        return;
    }
    let idx = (y * w + x) as usize;
    let dst = buf[idx];
    let sa = alpha as u32;
    let r = (c_r(dst) + c_r(color) * sa / 255).min(255);
    let g = (c_g(dst) + c_g(color) * sa / 255).min(255);
    let b = (c_b(dst) + c_b(color) * sa / 255).min(255);
    buf[idx] = rgb(r, g, b);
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

#[allow(clippy::too_many_arguments)]
fn fill_round_rect_add(
    buf: &mut [u32],
    w: i32,
    h: i32,
    x: f32,
    y: f32,
    rw: f32,
    rh: f32,
    rad: f32,
    color: u32,
    alpha: u8,
) {
    let x0 = (x.floor() as i32 - 1).max(0);
    let y0 = (y.floor() as i32 - 1).max(0);
    let x1 = ((x + rw).ceil() as i32 + 1).min(w - 1);
    let y1 = ((y + rh).ceil() as i32 + 1).min(h - 1);
    for py in y0..=y1 {
        let fy = py as f32 + 0.5;
        for px in x0..=x1 {
            let fx = px as f32 + 0.5;
            if in_round_rect(fx, fy, x, y, rw, rh, rad) {
                add_px(buf, w, h, px, py, color, alpha);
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

fn radial_glow_add(
    buf: &mut [u32],
    w: i32,
    h: i32,
    cx: f32,
    cy: f32,
    radius: f32,
    color: u32,
    strength: f32,
) {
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
    let r_out = radius + thickness;
    let ri2 = r_in * r_in;
    let ro2 = r_out * r_out;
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

    pub fn spawn_eat(&mut self, cx: f32, cy: f32) {
        const COLORS: [u32; 5] = [0xFFD166, 0x7DF9FF, 0xFFFFFF, 0xFF5DA2, 0x9BFF7A];
        self.rings.push(Ring {
            x: cx,
            y: cy,
            radius: 4.0,
            speed: 90.0,
            life: 0.45,
            max_life: 0.45,
            color: 0xFFD166,
        });
        for i in 0..18 {
            let ang = i as f32 / 18.0 * PI * 2.0 + self.rand() * 0.3;
            let speed = 45.0 + self.rand() * 85.0;
            let life = 0.35 + self.rand() * 0.35;
            let size = 1.4 + self.rand() * 2.0;
            let color = COLORS[(self.rand() * COLORS.len() as f32) as usize % COLORS.len()];
            self.particles.push(Particle {
                x: cx,
                y: cy,
                vx: ang.cos() * speed,
                vy: ang.sin() * speed,
                life,
                max_life: life,
                size,
                color,
            });
        }
    }

    pub fn spawn_crash(&mut self, cx: f32, cy: f32) {
        const COLORS: [u32; 4] = [0xFF4D4D, 0xFF8A3D, 0xFFD166, 0xFFFFFF];
        self.flash = 1.0;
        for k in 0..2 {
            self.rings.push(Ring {
                x: cx,
                y: cy,
                radius: 4.0 + k as f32 * 6.0,
                speed: 120.0 + k as f32 * 60.0,
                life: 0.55,
                max_life: 0.55,
                color: if k == 0 { 0xFF5A3D } else { 0xFFD166 },
            });
        }
        for _ in 0..30 {
            let ang = self.rand() * PI * 2.0;
            let speed = 35.0 + self.rand() * 130.0;
            let life = 0.4 + self.rand() * 0.5;
            let size = 1.6 + self.rand() * 2.6;
            let color = COLORS[(self.rand() * COLORS.len() as f32) as usize % COLORS.len()];
            self.particles.push(Particle {
                x: cx,
                y: cy,
                vx: ang.cos() * speed,
                vy: ang.sin() * speed,
                life,
                max_life: life,
                size,
                color,
            });
        }
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vx *= 0.94_f32.powf(dt * 60.0);
            p.vy *= 0.94_f32.powf(dt * 60.0);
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

    pub fn draw(&self, canvas: &mut [u32], game: &Game, time: f32, fx: &Fx) {
        let w = BOARD_W;
        let h = BOARD_H;
        assert!(canvas.len() >= (w * h) as usize);
        canvas[..self.bg.len()].copy_from_slice(&self.bg);

        draw_ambient(canvas, w, h, time);
        for &(c, r) in &game.obstacles {
            draw_obstacle(canvas, w, h, c, r, time);
        }
        draw_food(canvas, w, h, game.food, time);
        draw_snake(canvas, w, h, game);

        for p in &fx.particles {
            let t = (p.life / p.max_life).clamp(0.0, 1.0);
            let a = (t * 220.0) as u8;
            circle_add(canvas, w, h, p.x, p.y, p.size * (0.5 + 0.8 * t), p.color, a);
            circle_add(canvas, w, h, p.x, p.y, p.size * 0.5, 0xFFFFFF, a / 2);
        }
        for ring in &fx.rings {
            let t = (ring.life / ring.max_life).clamp(0.0, 1.0);
            ring_draw(
                canvas,
                w,
                h,
                ring.x,
                ring.y,
                ring.radius,
                2.0,
                ring.color,
                (t * 190.0) as u8,
            );
        }
        if fx.flash > 0.0 {
            let a = (fx.flash * 55.0) as u8;
            let sa = a as u32;
            let inv = 255 - sa;
            for y in CLIP_MARGIN..(h - CLIP_MARGIN) {
                for x in CLIP_MARGIN..(w - CLIP_MARGIN) {
                    let idx = (y * w + x) as usize;
                    let old = canvas[idx];
                    canvas[idx] = rgb(
                        (c_r(old) + 120 * sa / 255).min(255),
                        c_g(old) * inv / 255,
                        c_b(old) * inv / 255,
                    );
                }
            }
        }
    }
}

fn build_background(buf: &mut [u32]) {
    let w = BOARD_W;
    let h = BOARD_H;
    for y in 0..h {
        let fy = y as f32 / (h - 1) as f32;
        for x in 0..w {
            let fx = x as f32 / (w - 1) as f32;
            let mut c = lerp_color(0x081628, 0x03060E, fy);
            // Soft cyan light from top-left and magenta from bottom-right.
            let dl = ((fx * fx) + (fy * fy)).sqrt();
            let g1 = (1.0 - dl * 0.95).clamp(0.0, 1.0).powf(2.0);
            let dr = (((1.0 - fx) * (1.0 - fx)) + ((1.0 - fy) * (1.0 - fy))).sqrt();
            let g2 = (1.0 - dr * 0.95).clamp(0.0, 1.0).powf(2.5);
            c = rgb(
                (c_r(c) + (g1 * 8.0) as u32 + (g2 * 18.0) as u32).min(255),
                (c_g(c) + (g1 * 28.0) as u32 + (g2 * 4.0) as u32).min(255),
                (c_b(c) + (g1 * 38.0) as u32 + (g2 * 28.0) as u32).min(255),
            );
            // subtle checker tiles
            let tile = ((x / CELL) + (y / CELL)) & 1;
            if tile == 1 {
                c = rgb(
                    (c_r(c) + 2).min(255),
                    (c_g(c) + 4).min(255),
                    (c_b(c) + 7).min(255),
                );
            }
            // neon grid
            if x % CELL == 0 || y % CELL == 0 {
                let line = if x % CELL == 0 && y % CELL == 0 {
                    0x2B6F88
                } else {
                    0x14384A
                };
                let a = if x % CELL == 0 && y % CELL == 0 { 130 } else { 80 };
                c = mix_raw(c, line, a);
            }
            // corner vignette
            let vx = (fx - 0.5).abs() * 2.0;
            let vy = (fy - 0.5).abs() * 2.0;
            let vig = (vx * vx * vx * 0.5 + vy * vy * vy * 0.35).clamp(0.0, 1.0);
            c = rgb(
                (c_r(c) as f32 * (1.0 - vig * 0.55)) as u32,
                (c_g(c) as f32 * (1.0 - vig * 0.55)) as u32,
                (c_b(c) as f32 * (1.0 - vig * 0.45)) as u32,
            );
            buf[(y * w + x) as usize] = c;
        }
    }
    // deterministic faint stars
    let mut seed = 0x9E37_79B9u64;
    for _ in 0..70 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let x = (seed % w as u64) as i32;
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let y = (seed % h as u64) as i32;
        let a = 35 + (seed % 55) as u8;
        blend_px(buf, w, h, x, y, 0xA8ECFF, a);
    }
}

#[inline]
fn mix_raw(dst: u32, src: u32, alpha: u8) -> u32 {
    let sa = alpha as u32;
    let inv = 255 - sa;
    rgb(
        (c_r(src) * sa + c_r(dst) * inv) / 255,
        (c_g(src) * sa + c_g(dst) * inv) / 255,
        (c_b(src) * sa + c_b(dst) * inv) / 255,
    )
}

fn draw_ambient(buf: &mut [u32], w: i32, h: i32, time: f32) {
    // Slow floating energy dust and a scanline accent.
    for i in 0..18 {
        let fi = i as f32;
        let x = (fi * 97.0 + time * (10.0 + (i % 5) as f32 * 3.0)) % w as f32;
        let y = (fi * 53.0 + (time * 0.8).sin() * 14.0 + (fi * 31.0) % h as f32) % h as f32;
        let tw = 0.5 + 0.5 * (time * (1.5 + (i % 3) as f32 * 0.6) + fi).sin();
        let a = (25.0 + tw * 45.0) as u8;
        let color = if i % 3 == 0 {
            0xFF7AD9
        } else if i % 3 == 1 {
            0x7DF9FF
        } else {
            0xFFD166
        };
        circle_add(buf, w, h, x, y, 1.0 + tw * 0.8, color, a);
    }
    let sy = ((time * 38.0) % h as f32) as i32;
    for x in 0..w {
        add_px(buf, w, h, x, sy, 0x2DD4FF, 16);
    }
}

fn draw_obstacle(buf: &mut [u32], w: i32, h: i32, c: i32, r: i32, time: f32) {
    let x0 = (c * CELL) as f32 + 1.5;
    let y0 = (r * CELL) as f32 + 1.5;
    let size = CELL as f32 - 3.0;
    let rad = 5.0;
    // outer danger glow + steel body
    fill_round_rect_add(buf, w, h, x0 - 2.0, y0 - 2.0, size + 4.0, size + 4.0, 7.0, 0xFF6A2B, 28);
    fill_round_rect(buf, w, h, x0, y0, size, size, rad, 0xFF9A3D, 0x8A3D18, 255);
    fill_round_rect(
        buf,
        w,
        h,
        x0 + 2.0,
        y0 + 2.0,
        size - 4.0,
        size - 4.0,
        rad - 2.0,
        0x3B2A22,
        0x120D0D,
        255,
    );
    // hazard diagonal stripes clipped inside the inner rounded box
    let ix = x0 + 4.0;
    let iy = y0 + 4.0;
    let iw = size - 8.0;
    let ih = size - 8.0;
    let pulse = 0.75 + 0.25 * (time * 2.2 + (c + r) as f32 * 0.7).sin();
    let stripe_color = lerp_color(0xE06A1A, 0xFFC247, pulse);
    for py in (iy.floor() as i32)..=(iy + ih).ceil() as i32 {
        for px in (ix.floor() as i32)..=(ix + iw).ceil() as i32 {
            if !in_round_rect(px as f32 + 0.5, py as f32 + 0.5, ix, iy, iw, ih, 3.0) {
                continue;
            }
            let stripe = ((px + py) / 4).rem_euclid(2) == 0;
            if stripe {
                blend_px(buf, w, h, px, py, stripe_color, 215);
            } else {
                blend_px(buf, w, h, px, py, 0x0B0908, 120);
            }
        }
    }
    // glossy top highlight + corner bolts
    fill_round_rect(buf, w, h, x0 + 5.0, y0 + 4.0, size - 10.0, 1.6, 0.8, 0xFFFFFF, 0xFFFFFF, 58);
    for (bx, by) in [
        (x0 + 4.5, y0 + 4.5),
        (x0 + size - 4.5, y0 + 4.5),
        (x0 + 4.5, y0 + size - 4.5),
        (x0 + size - 4.5, y0 + size - 4.5),
    ] {
        fill_circle(buf, w, h, bx, by, 1.4, 0xFFE2A8, 235);
        fill_circle(buf, w, h, bx, by, 0.65, 0x2A160A, 220);
    }
}

fn draw_food(buf: &mut [u32], w: i32, h: i32, food: (i32, i32), time: f32) {
    let cx = food.0 as f32 * CELL as f32 + CELL as f32 * 0.5;
    let cy = food.1 as f32 * CELL as f32 + CELL as f32 * 0.5;
    let pulse = 1.0 + 0.12 * (time * 6.0).sin();
    radial_glow_add(buf, w, h, cx, cy, 30.0 * pulse, 0xFF2D6F, 95.0);
    radial_glow_add(buf, w, h, cx, cy, 17.0 * pulse, 0xFFB347, 120.0);
    // glossy energy orb
    let r = 8.4 * pulse;
    fill_circle(buf, w, h, cx, cy, r, 0xFF2E63, 255);
    fill_circle(buf, w, h, cx - 0.5, cy - 0.5, r * 0.78, 0xFF7A45, 255);
    fill_circle(buf, w, h, cx - 1.0, cy - 1.2, r * 0.48, 0xFFF2A8, 255);
    fill_circle(buf, w, h, cx - r * 0.28, cy - r * 0.34, r * 0.18, 0xFFFFFF, 245);
    // orbiting sparkles
    for k in 0..4 {
        let a = time * 2.8 + k as f32 * PI * 0.5;
        let sx = cx + a.cos() * (13.0 + 1.5 * (time * 3.0 + k as f32).sin());
        let sy = cy + a.sin() * (13.0 + 1.5 * (time * 3.0 + k as f32).sin());
        circle_add(buf, w, h, sx, sy, 1.8, 0xFFE8A3, 190);
    }
}

fn draw_snake(buf: &mut [u32], w: i32, h: i32, game: &Game) {
    let len = game.snake.len();
    if len == 0 {
        return;
    }
    let p = game.progress();
    let dir = game.direction;
    let (dx, dy) = dir.delta();

    for i in (0..len).rev() {
        let cur = game.snake[i];
        let prev = if i < game.prev_snake.len() {
            game.prev_snake[i]
        } else {
            cur
        };
        let fx = prev.0 as f32 + (cur.0 - prev.0) as f32 * p;
        let fy = prev.1 as f32 + (cur.1 - prev.1) as f32 * p;
        let cx = fx * CELL as f32 + CELL as f32 * 0.5;
        let cy = fy * CELL as f32 + CELL as f32 * 0.5;
        let depth = i as f32 / len.max(1) as f32;
        let is_head = i == 0;
        let size = if is_head {
            22.4
        } else {
            21.2 - depth * 2.4
        };
        let rad = size * 0.34;
        let x = cx - size * 0.5;
        let y = cy - size * 0.5;

        // Outer glow (stronger on head).
        fill_round_rect_add(
            buf,
            w,
            h,
            x - 3.0,
            y - 3.0,
            size + 6.0,
            size + 6.0,
            rad + 3.0,
            0x28FFA3,
            if is_head { 58 } else { 34 },
        );

        let (top, bottom) = if is_head {
            (0xF8FF92, 0x16D892)
        } else {
            (
                lerp_color(0x66FFBA, 0x239E96, depth * 0.55),
                lerp_color(0x0C9188, 0x06434F, depth * 0.72),
            )
        };
        // dark rim for depth
        fill_round_rect(buf, w, h, x - 0.8, y - 0.8, size + 1.6, size + 1.6, rad + 0.8, 0x042A2D, 0x02191E, 190);
        fill_round_rect(buf, w, h, x, y, size, size, rad, top, bottom, 255);
        // glossy highlight
        fill_round_rect(
            buf,
            w,
            h,
            x + size * 0.16,
            y + size * 0.12,
            size * 0.52,
            size * 0.18,
            size * 0.09,
            0xFFFFFF,
            0xFFFFFF,
            if is_head { 135 } else { 95 },
        );
        fill_round_rect(
            buf,
            w,
            h,
            x + size * 0.66,
            y + size * 0.2,
            size * 0.12,
            size * 0.46,
            size * 0.06,
            0xFFFFFF,
            0xFFFFFF,
            48,
        );
        // subtle bottom shade
        fill_round_rect(
            buf,
            w,
            h,
            x + size * 0.18,
            y + size * 0.74,
            size * 0.64,
            size * 0.14,
            size * 0.07,
            0x001A20,
            0x001A20,
            90,
        );

        if is_head {
            // eyes oriented along movement direction
            let fwd = 3.2;
            let side = 5.0;
            let ex = cx + dx as f32 * fwd;
            let ey = cy + dy as f32 * fwd;
            let pxv = (-dy) as f32;
            let pyv = dx as f32;
            for s in [-1.0f32, 1.0] {
                let x_eye = ex + pxv * side * s;
                let y_eye = ey + pyv * side * s;
                fill_circle(buf, w, h, x_eye, y_eye, 3.5, 0xFFFFFF, 255);
                fill_circle(
                    buf,
                    w,
                    h,
                    x_eye + dx as f32 * 1.2,
                    y_eye + dy as f32 * 1.2,
                    1.9,
                    0x06141C,
                    255,
                );
                fill_circle(
                    buf,
                    w,
                    h,
                    x_eye + dx as f32 * 1.6 - 0.7,
                    y_eye + dy as f32 * 1.6 - 0.7,
                    0.8,
                    0xFFFFFF,
                    230,
                );
            }
        }
    }
}
