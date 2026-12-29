//! Tiny software preview renderer for the launcher game cards (290x140 XRGB8888).

pub const PREVIEW_W: i32 = 290;
pub const PREVIEW_H: i32 = 140;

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

fn radial_glow(buf: &mut [u32], w: i32, h: i32, cx: f32, cy: f32, radius: f32, color: u32, strength: f32) {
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
                add_px(buf, w, h, x, y, color, (t * t * strength) as u8);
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

/// Neon Snake card preview: dark grid + glowing green snake + energy food.
pub fn draw_snake_preview(buf: &mut [u32]) {
    let w = PREVIEW_W;
    let h = PREVIEW_H;
    for y in 0..h {
        let t = y as f32 / (h - 1) as f32;
        let base = lerp_color(0x0A1628, 0x03060E, t);
        for x in 0..w {
            let mut c = base;
            if x % 20 == 0 || y % 20 == 0 {
                let a = if x % 20 == 0 && y % 20 == 0 { 26 } else { 14 };
                c = lerp_color(c, 0x2B8FA8, a as f32 / 255.0);
            }
            buf[(y * w + x) as usize] = c;
        }
    }
    // Subtle cyan glow top-left and magenta bottom-right.
    radial_glow(buf, w, h, 46.0, 30.0, 95.0, 0x2DD4FF, 34.0);
    radial_glow(buf, w, h, 250.0, 116.0, 95.0, 0xFF5DA2, 28.0);

    // Snake body segments with rounded gradient.
    let segs = [
        (62.0, 84.0, 0.25),
        (83.0, 84.0, 0.4),
        (104.0, 84.0, 0.55),
        (125.0, 74.0, 0.7),
        (146.0, 64.0, 0.85),
        (167.0, 64.0, 1.0),
    ];
    for &(sx, sy, depth) in &segs {
        let top = lerp_color(0x63FFB9, 0x1FA0A0, depth * 0.4);
        let bot = lerp_color(0x0C9188, 0x06434F, depth * 0.55);
        radial_glow(buf, w, h, sx, sy, 21.0, 0x28FFA3, 38.0);
        fill_round_rect(buf, w, h, sx - 11.0, sy - 11.0, 22.0, 22.0, 7.0, 0x042A2D, 0x02191E, 200);
        fill_round_rect(buf, w, h, sx - 10.0, sy - 10.0, 20.0, 20.0, 6.5, top, bot, 255);
        fill_round_rect(buf, w, h, sx - 7.0, sy - 8.0, 10.0, 3.4, 1.7, 0xFFFFFF, 0xFFFFFF, 115);
    }
    // Head eyes.
    let (hx, hy) = (167.0, 64.0);
    for s in [-1.0f32, 1.0] {
        fill_circle(buf, w, h, hx + 4.0, hy - 3.0 + s * 4.5, 3.0, 0xFFFFFF, 255);
        fill_circle(buf, w, h, hx + 5.5, hy - 3.0 + s * 4.5, 1.6, 0x06141C, 255);
    }
    // Energy food orb.
    radial_glow(buf, w, h, 226.0, 66.0, 30.0, 0xFF2D6F, 85.0);
    radial_glow(buf, w, h, 226.0, 66.0, 16.0, 0xFFB347, 100.0);
    fill_circle(buf, w, h, 226.0, 66.0, 8.0, 0xFF2E63, 255);
    fill_circle(buf, w, h, 225.5, 65.5, 6.0, 0xFF7A45, 255);
    fill_circle(buf, w, h, 225.0, 65.0, 3.6, 0xFFF2A8, 255);
    fill_circle(buf, w, h, 223.5, 63.5, 1.4, 0xFFFFFF, 245);
    // A couple of sparkles.
    for (sx, sy) in [(205.0, 100.0), (242.0, 96.0), (250.0, 44.0), (92.0, 34.0)] {
        fill_circle(buf, w, h, sx, sy, 1.6, 0x7DF9FF, 150);
    }
}

/// Angry Birds card preview: golden sky, slingshot bird, wood tower and green pig.
pub fn draw_birds_preview(buf: &mut [u32]) {
    let w = PREVIEW_W;
    let h = PREVIEW_H;
    let ground = 112.0;
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let fy = (y as f32 / ground).clamp(0.0, 1.0);
            let mut c = if (y as f32) < ground {
                let top = 0x245895;
                let mid = 0x6FA8D6;
                let horizon = 0xFFD39A;
                if fy < 0.55 {
                    lerp_color(top, mid, fy / 0.55)
                } else {
                    lerp_color(mid, horizon, (fy - 0.55) / 0.45)
                }
            } else {
                let t = ((y as f32 - ground) / (h as f32 - ground)).clamp(0.0, 1.0);
                if y as f32 == ground {
                    0x4CAF50
                } else if (y as f32) < ground + 4.0 {
                    lerp_color(0x4CAF50, 0x2E7D32, ((y as f32 - ground) / 4.0).clamp(0.0, 1.0))
                } else {
                    lerp_color(0x4B2D1B, 0x24140C, t)
                }
            };
            // sun
            let dx = (x as f32 - 236.0) / 70.0;
            let dy = (y as f32 - 30.0) / 70.0;
            let d2 = dx * dx + dy * dy;
            if (y as f32) < ground && d2 < 1.0 {
                let g = (1.0 - d2).powf(2.0);
                c = rgb(
                    (c_r(c) as f32 + g * 55.0).min(255.0) as u32,
                    (c_g(c) as f32 + g * 45.0).min(255.0) as u32,
                    (c_b(c) as f32 + g * 20.0).min(255.0) as u32,
                );
            }
            if (y as f32) < ground {
                let ridge = 78.0 + (fx * 6.0).sin() * 12.0 + (fx * 13.0).sin() * 5.0;
                if (y as f32) > ridge {
                    c = lerp_color(c, 0x4E7C8F, 0.65);
                }
            }
            buf[(y * w + x) as usize] = c;
        }
    }
    // Cloud.
    for &(cx, cy, r) in &[(58.0, 30.0, 13.0), (74.0, 24.0, 16.0), (91.0, 29.0, 12.0)] {
        fill_circle(buf, w, h, cx, cy, r, 0xFDF6E8, 180);
    }
    // Grass tufts.
    for i in 0..12 {
        let x = 8.0 + i as f32 * 24.0;
        draw_line_thick(buf, w, h, x, ground, x - 2.0, ground - 5.0, 1.6, 0x66C96A, 200);
    }
    // Slingshot.
    let (ax, ay) = (48.0f32, 84.0f32);
    draw_line_thick(buf, w, h, ax, ground, ax, ay + 12.0, 8.0, 0x5A3218, 255);
    draw_line_thick(buf, w, h, ax, ground, ax, ay + 12.0, 5.0, 0x8A4B23, 255);
    draw_line_thick(buf, w, h, ax, ay + 12.0, ax - 9.0, ay - 4.0, 5.0, 0x5A3218, 255);
    draw_line_thick(buf, w, h, ax, ay + 12.0, ax + 9.0, ay - 4.0, 5.0, 0x5A3218, 255);
    draw_line_thick(buf, w, h, ax - 9.0, ay - 4.0, ax - 3.0, ay, 2.4, 0x3A1D12, 230);
    draw_line_thick(buf, w, h, ax + 9.0, ay - 4.0, ax + 3.0, ay, 2.4, 0x3A1D12, 230);
    // Red bird.
    let bx = ax;
    let by = ay;
    fill_circle(buf, w, h, bx, by, 11.0, 0x3A0A12, 245);
    fill_circle(buf, w, h, bx, by, 9.5, 0xE63946, 255);
    fill_circle(buf, w, h, bx + 1.0, by + 3.0, 5.0, 0xFFE7C2, 220);
    fill_circle(buf, w, h, bx + 3.0, by - 3.0, 3.0, 0xFFFFFF, 255);
    fill_circle(buf, w, h, bx + 4.2, by - 3.0, 1.4, 0x121419, 255);
    draw_line_thick(buf, w, h, bx + 1.0, by - 6.0, bx + 6.0, by - 4.5, 1.5, 0x2A0B10, 240);
    draw_line_thick(buf, w, h, bx - 4.0, by, bx - 10.0, by - 2.5, 2.2, 0x2A0B10, 230);
    fill_circle(buf, w, h, bx + 9.0, by + 1.0, 3.0, 0xFFB703, 255);
    // Wood tower.
    let wood_dark = 0x4E2912;
    let wood = 0xA0522D;
    let wood_light = 0xC1783A;
    for cx in [178.0f32, 230.0] {
        fill_round_rect(buf, w, h, cx - 7.0, ground - 45.0, 14.0, 45.0, 2.5, wood_light, wood, 255);
        fill_round_rect(buf, w, h, cx - 7.0, ground - 45.0, 14.0, 45.0, 2.5, wood_dark, wood_dark, 60);
    }
    fill_round_rect(buf, w, h, 162.0, ground - 58.0, 84.0, 13.0, 2.5, 0xD28B45, wood, 255);
    fill_round_rect(buf, w, h, 165.0, ground - 57.0, 78.0, 2.0, 1.0, 0xFFFFFF, 0xFFFFFF, 80);
    // Green pig on top + pig on ground.
    for (px, py) in [(204.0, ground - 58.0 - 11.0), (204.0, ground - 12.0)] {
        fill_circle(buf, w, h, px, py, 12.0, 0x2D5E34, 230);
        fill_circle(buf, w, h, px, py, 10.5, 0x7CC576, 255);
        fill_circle(buf, w, h, px - 6.0, py - 10.0, 3.2, 0x5BBF62, 245);
        fill_circle(buf, w, h, px + 6.0, py - 10.0, 3.2, 0x5BBF62, 245);
        fill_round_rect(buf, w, h, px - 5.0, py - 0.5, 10.0, 6.5, 3.0, 0x9EE58D, 0x9EE58D, 255);
        fill_circle(buf, w, h, px - 2.0, py + 2.5, 1.1, 0x2E7D32, 255);
        fill_circle(buf, w, h, px + 2.0, py + 2.5, 1.1, 0x2E7D32, 255);
        for s in [-1.0f32, 1.0] {
            fill_circle(buf, w, h, px + s * 3.5, py - 3.5, 2.4, 0xFFFFFF, 255);
            fill_circle(buf, w, h, px + s * 3.5, py - 3.5, 1.1, 0x172019, 255);
        }
    }
    // Trajectory dotted arc.
    for i in 0..7 {
        let t = i as f32 / 6.0;
        let x = ax + 10.0 + t * 86.0;
        let y = 84.0 - (t * 52.0) + t * t * 30.0;
        fill_circle(buf, w, h, x, y, 1.8, 0xFFF3B0, (190.0 - t * 90.0) as u8);
    }
}
