//! Software pixel renderer for the simulated Android home screen (800x480 XRGB8888).

pub const SCREEN_W: i32 = 800;
pub const SCREEN_H: i32 = 480;

pub const GRID_X: i32 = 20;
pub const GRID_Y: i32 = 86;
pub const GRID_CELL_W: i32 = 152;
pub const GRID_CELL_H: i32 = 82;
pub const GRID_ICON: i32 = 60;

pub const DOCK_X: i32 = 28;
pub const DOCK_Y: i32 = 354;
pub const DOCK_W: i32 = 744;
pub const DOCK_H: i32 = 82;
pub const DOCK_ICON: i32 = 56;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppKind {
    // Project desktop apps
    PumpHmi,
    Studio,
    Simulator,
    Mcp,
    QuickBoot,
    Scenarios,
    DeviceModel,
    LogicIr,
    Fieldbus,
    Monitor,
    Docs,
    About,
    Templates,
    Projects,
    Tests,
    Deploy,
    BootLog,
    Schemas,
    Diagnostics,
    // Real launch apps
    Snake,
    Birds,
    Video,
    // Legacy/debug mini apps retained for EASYHMI_VIEW snapshot compatibility
    Clock,
    Calendar,
    Weather,
    Calculator,
    Music,
    Settings,
    Files,
    Maps,
    PlayStore,
    Email,
    Notes,
    Recorder,
    Contacts,
    Phone,
    Messages,
    Chrome,
    Camera,
    Gallery,
    Browser,
    Wallet,
    Translate,
    Radio,
    Compass,
    Fitness,
}

#[derive(Clone, Copy, Debug)]
pub struct AppDef {
    pub name: &'static str,
    pub kind: AppKind,
}

pub const GRID_APPS: [AppDef; 15] = [
    AppDef { name: "PUMP HMI", kind: AppKind::PumpHmi },
    AppDef { name: "STUDIO", kind: AppKind::Studio },
    AppDef { name: "SIM LAB", kind: AppKind::Simulator },
    AppDef { name: "AI MCP", kind: AppKind::Mcp },
    AppDef { name: "NEON SNAKE", kind: AppKind::Snake },
    AppDef { name: "ANGRY BIRDS", kind: AppKind::Birds },
    AppDef { name: "VIDEO", kind: AppKind::Video },
    AppDef { name: "QUICK BOOT", kind: AppKind::QuickBoot },
    AppDef { name: "SCENARIOS", kind: AppKind::Scenarios },
    AppDef { name: "DEVICE MODEL", kind: AppKind::DeviceModel },
    AppDef { name: "LOGIC IR", kind: AppKind::LogicIr },
    AppDef { name: "FIELDBUS", kind: AppKind::Fieldbus },
    AppDef { name: "SYSTEM", kind: AppKind::Monitor },
    AppDef { name: "DOCS", kind: AppKind::Docs },
    AppDef { name: "ABOUT", kind: AppKind::About },
];

pub const DOCK_APPS: [AppDef; 5] = [
    AppDef { name: "Pump HMI", kind: AppKind::PumpHmi },
    AppDef { name: "Studio", kind: AppKind::Studio },
    AppDef { name: "Sim Lab", kind: AppKind::Simulator },
    AppDef { name: "Video", kind: AppKind::Video },
    AppDef { name: "Docs", kind: AppKind::Docs },
];

pub const CAL_WIDGET_RECT: (i32, i32, i32, i32) = (20, 86, 304, 164);
pub const WEATHER_WIDGET_RECT: (i32, i32, i32, i32) = (324, 86, 304, 164);

/// Apps shown on the second home page ("Platform & tools").
/// Templates/Schemas occupy column 4 rows 0-1; the other five fill row 2.
pub const TOOLS_APPS: [AppDef; 7] = [
    AppDef { name: "TEMPLATES", kind: AppKind::Templates },
    AppDef { name: "SCHEMAS", kind: AppKind::Schemas },
    AppDef { name: "PROJECTS", kind: AppKind::Projects },
    AppDef { name: "TESTS", kind: AppKind::Tests },
    AppDef { name: "DEPLOY", kind: AppKind::Deploy },
    AppDef { name: "BOOT LOG", kind: AppKind::BootLog },
    AppDef { name: "DIAGNOSTICS", kind: AppKind::Diagnostics },
];

pub fn cell_center(col: i32, row: i32) -> (i32, i32) {
    (
        GRID_X + col * GRID_CELL_W + GRID_CELL_W / 2,
        GRID_Y + row * GRID_CELL_H + 34,
    )
}

pub fn grid_icon_center(idx: usize) -> (i32, i32) {
    cell_center((idx % 5) as i32, (idx / 5) as i32)
}

pub fn tools_cell_xy(idx: usize) -> (i32, i32) {
    match idx {
        0 => (4, 0),
        1 => (4, 1),
        2 => (0, 2),
        3 => (1, 2),
        4 => (2, 2),
        5 => (3, 2),
        _ => (4, 2),
    }
}

pub fn tools_icon_center(idx: usize) -> (i32, i32) {
    let (col, row) = tools_cell_xy(idx);
    cell_center(col, row)
}

pub fn tools_cell_rect(idx: usize) -> (i32, i32, i32, i32) {
    let (col, row) = tools_cell_xy(idx);
    (
        GRID_X + col * GRID_CELL_W,
        GRID_Y + row * GRID_CELL_H,
        GRID_CELL_W,
        GRID_CELL_H,
    )
}

pub fn dock_icon_center(idx: usize) -> (i32, i32) {
    // Spread the five dock icons evenly with 32px side margins inside the glass panel.
    const SIDE_INSET: i32 = 60;
    let step = (DOCK_W - 2 * SIDE_INSET) / (DOCK_APPS.len() as i32 - 1);
    (DOCK_X + SIDE_INSET + idx as i32 * step, DOCK_Y + DOCK_H / 2)
}

pub fn grid_cell_rect(idx: usize) -> (i32, i32, i32, i32) {
    let col = (idx % 5) as i32;
    let row = (idx / 5) as i32;
    (
        GRID_X + col * GRID_CELL_W,
        GRID_Y + row * GRID_CELL_H,
        GRID_CELL_W,
        GRID_CELL_H,
    )
}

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
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u32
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
    if rw <= 0.0 || rh <= 0.0 {
        return;
    }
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
    if r <= 0.0 {
        return;
    }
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

fn fill_ring(
    buf: &mut [u32],
    w: i32,
    h: i32,
    cx: f32,
    cy: f32,
    r_out: f32,
    r_in: f32,
    color: u32,
    alpha: u8,
) {
    let x0 = (cx - r_out - 1.0).floor() as i32;
    let y0 = (cy - r_out - 1.0).floor() as i32;
    let x1 = (cx + r_out + 1.0).ceil() as i32;
    let y1 = (cy + r_out + 1.0).ceil() as i32;
    let ro2 = r_out * r_out;
    let ri2 = r_in * r_in;
    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - cy;
        for x in x0..=x1 {
            let dx = x as f32 + 0.5 - cx;
            let d2 = dx * dx + dy * dy;
            if d2 <= ro2 && d2 >= ri2 {
                blend_px(buf, w, h, x, y, color, alpha);
            }
        }
    }
}

fn fill_ellipse(
    buf: &mut [u32],
    w: i32,
    h: i32,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    color: u32,
    alpha: u8,
) {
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

#[allow(clippy::too_many_arguments)]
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

#[allow(clippy::too_many_arguments)]
fn fill_arc(
    buf: &mut [u32],
    w: i32,
    h: i32,
    cx: f32,
    cy: f32,
    r_out: f32,
    r_in: f32,
    start_deg: f32,
    end_deg: f32,
    color: u32,
    alpha: u8,
) {
    let x0 = (cx - r_out - 1.0).floor() as i32;
    let y0 = (cy - r_out - 1.0).floor() as i32;
    let x1 = (cx + r_out + 1.0).ceil() as i32;
    let y1 = (cy + r_out + 1.0).ceil() as i32;
    let ro2 = r_out * r_out;
    let ri2 = r_in * r_in;
    for y in y0.max(0)..=y1.min(h - 1) {
        let dy = y as f32 + 0.5 - cy;
        for x in x0.max(0)..=x1.min(w - 1) {
            let dx = x as f32 + 0.5 - cx;
            let d2 = dx * dx + dy * dy;
            if d2 <= ro2 && d2 >= ri2 {
                let mut ang = dx.atan2(-dy).to_degrees();
                if ang < 0.0 {
                    ang += 360.0;
                }
                let s = start_deg.rem_euclid(360.0);
                let e = end_deg.rem_euclid(360.0);
                let inside = if s <= e {
                    ang >= s && ang <= e
                } else {
                    ang >= s || ang <= e
                };
                if inside {
                    blend_px(buf, w, h, x, y, color, alpha);
                }
            }
        }
    }
}

fn draw_digit7(
    buf: &mut [u32],
    w: i32,
    h: i32,
    x: f32,
    y: f32,
    s: f32,
    color: u32,
    digit: u8,
    alpha: u8,
) {
    let segs: [bool; 7] = match digit {
        0 => [true, true, true, true, true, true, false],
        1 => [false, true, true, false, false, false, false],
        2 => [true, true, false, true, true, false, true],
        3 => [true, true, true, true, false, false, true],
        4 => [false, true, true, false, false, true, true],
        5 => [true, false, true, true, false, true, true],
        6 => [true, false, true, true, true, true, true],
        7 => [true, true, true, false, false, false, false],
        8 => [true, true, true, true, true, true, true],
        9 => [true, true, true, true, false, true, true],
        _ => [false; 7],
    };
    let th = (s * 0.95).max(1.0);
    let pts: [((f32, f32), (f32, f32)); 7] = [
        ((x + s, y), (x + 3.2 * s, y)),
        ((x + 4.2 * s, y + s * 0.8), (x + 4.2 * s, y + 3.0 * s)),
        ((x + 4.2 * s, y + 3.9 * s), (x + 4.2 * s, y + 6.1 * s)),
        ((x + s, y + 6.9 * s), (x + 3.2 * s, y + 6.9 * s)),
        ((x, y + 3.9 * s), (x, y + 6.1 * s)),
        ((x, y + s * 0.8), (x, y + 3.0 * s)),
        ((x + s, y + 3.45 * s), (x + 3.2 * s, y + 3.45 * s)),
    ];
    for i in 0..7 {
        if segs[i] {
            draw_line_thick(
                buf, w, h, pts[i].0.0, pts[i].0.1, pts[i].1.0, pts[i].1.1, th, color, alpha,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Wallpaper + home screen
// ---------------------------------------------------------------------------

fn draw_wallpaper(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    // Deep twilight Material-You style wallpaper.
    for y in 0..h {
        let v = y as f32 / h as f32;
        let base = if v < 0.52 {
            lerp_color(0x0E2A50, 0x3C3476, v / 0.52)
        } else {
            lerp_color(0x3C3476, 0x7C436B, (v - 0.52) / 0.48)
        };
        for x in 0..w {
            let u = x as f32 / w as f32;
            let mut c = base;
            // Luminous blobs.
            let blobs = [
                (0.10f32, 0.08f32, 0.32f32, 0x1FB6D4u32, 0.55f32),
                (0.86f32, 0.20f32, 0.32f32, 0x9D4EDD, 0.42f32),
                (0.68f32, 0.94f32, 0.36f32, 0xFF7B54, 0.34f32),
                (0.30f32, 0.72f32, 0.30f32, 0x2A7FFF, 0.25f32),
            ];
            for &(bx, by, br, col, strength) in &blobs {
                let dx = (u - bx) / br;
                let dy = (v - by) / br;
                let d = (dx * dx + dy * dy).sqrt();
                if d < 1.0 {
                    let a = (1.0 - d).powf(2.0) * strength;
                    c = rgb(
                        (c_r(c) as f32 * (1.0 - a) + c_r(col) as f32 * a) as u32,
                        (c_g(c) as f32 * (1.0 - a) + c_g(col) as f32 * a) as u32,
                        (c_b(c) as f32 * (1.0 - a) + c_b(col) as f32 * a) as u32,
                    );
                }
            }
            // Flowing silk ribbons.
            let wave1 = 300.0 + (x as f32 * 0.010).sin() * 62.0 + (x as f32 * 0.028).sin() * 18.0;
            let d1 = (y as f32 - wave1).abs();
            if d1 < 56.0 {
                let a = (1.0 - d1 / 56.0).powf(2.2) * 0.20;
                let rc = if x > 400 { 0x63D7FF } else { 0x7B8CFF };
                c = rgb(
                    (c_r(c) as f32 * (1.0 - a) + c_r(rc) as f32 * a) as u32,
                    (c_g(c) as f32 * (1.0 - a) + c_g(rc) as f32 * a) as u32,
                    (c_b(c) as f32 * (1.0 - a) + c_b(rc) as f32 * a) as u32,
                );
            }
            let wave2 =
                372.0 + (x as f32 * 0.013 + 1.7).sin() * 40.0 + (x as f32 * 0.021).sin() * 16.0;
            let d2 = (y as f32 - wave2).abs();
            if d2 < 42.0 {
                let a = (1.0 - d2 / 42.0).powf(2.0) * 0.16;
                let rc = 0xFF9BB8;
                c = rgb(
                    (c_r(c) as f32 * (1.0 - a) + c_r(rc) as f32 * a) as u32,
                    (c_g(c) as f32 * (1.0 - a) + c_g(rc) as f32 * a) as u32,
                    (c_b(c) as f32 * (1.0 - a) + c_b(rc) as f32 * a) as u32,
                );
            }
            // Subtle vignette top/bottom.
            let vig = ((v - 0.5).abs() * 2.0).powf(2.5) * 0.22;
            c = rgb(
                (c_r(c) as f32 * (1.0 - vig)) as u32,
                (c_g(c) as f32 * (1.0 - vig)) as u32,
                (c_b(c) as f32 * (1.0 - vig)) as u32,
            );
            buf[(y * w + x) as usize] = c;
        }
    }
    // Sparse soft stars.
    let mut seed = 0x51A7_C3E9u64;
    for _ in 0..46 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let x = (seed % w as u64) as i32;
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let y = (seed % 300) as i32;
        add_px(buf, w, h, x, y, 0xDDF4FF, 65 + (seed % 60) as u8);
    }
}

fn draw_home_status(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    fill_round_rect(
        buf, w, h, 0.0, 0.0, w as f32, 28.0, 0.0, 0x061522, 0x061522, 150,
    );
    draw_status_icons_themed(buf, w, h, 0xF2F8FD, 0x13283B, true);
}

fn draw_search_pill(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    fill_round_rect(
        buf, w, h, 27.0, 34.0, 480.0, 40.0, 20.0, 0x000000, 0x000000, 70,
    );
    fill_round_rect(
        buf, w, h, 26.0, 31.0, 480.0, 40.0, 20.0, 0xF9FBFC, 0xE8EEF2, 238,
    );
    draw_ring_icon(buf, w, h, 55.0, 50.0, 7.0, 2.4, 0x53636E, 240);
    draw_line_thick(buf, w, h, 60.0, 55.0, 66.0, 61.0, 3.0, 0x53636E, 240);
}

fn draw_page_dots(buf: &mut [u32], active: usize, total: usize) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    for i in 0..total {
        let x = 400.0 + (i as f32 - (total as f32 - 1.0) * 0.5) * 16.0;
        let on = i == active;
        fill_circle(
            buf,
            w,
            h,
            x,
            343.0,
            if on { 3.4 } else { 2.6 },
            0xFFFFFF,
            if on { 235 } else { 110 },
        );
    }
}

fn draw_dock(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    fill_round_rect(
        buf,
        w,
        h,
        DOCK_X as f32,
        DOCK_Y as f32,
        DOCK_W as f32,
        DOCK_H as f32,
        26.0,
        0x0B1A2C,
        0x0B1A2C,
        95,
    );
    fill_round_rect(
        buf,
        w,
        h,
        DOCK_X as f32,
        DOCK_Y as f32,
        DOCK_W as f32,
        DOCK_H as f32,
        26.0,
        0xFFFFFF,
        0xFFFFFF,
        26,
    );
    for (i, app) in DOCK_APPS.iter().enumerate() {
        let (cx, cy) = dock_icon_center(i);
        draw_icon(buf, w, h, cx, cy, DOCK_ICON, app.kind);
    }
}

fn draw_nav_icons(buf: &mut [u32], nav_col: u32, cutout: u32, alpha: u8) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    // Back triangle.
    fill_triangle(
        buf,
        w,
        h,
        (111.0, 451.0),
        (111.0, 471.0),
        (127.0, 461.0),
        nav_col,
        alpha,
    );
    // Home ring.
    fill_ring(buf, w, h, 400.0, 461.0, 9.0, 6.4, nav_col, alpha);
    // Overview rounded square outline.
    fill_round_rect(
        buf, w, h, 672.0, 453.0, 16.0, 16.0, 3.0, nav_col, nav_col, alpha,
    );
    fill_round_rect(buf, w, h, 675.2, 456.2, 9.6, 9.6, 1.0, cutout, cutout, 200);
}

fn draw_home_nav(buf: &mut [u32]) {
    fill_round_rect(
        buf,
        SCREEN_W,
        SCREEN_H,
        0.0,
        442.0,
        SCREEN_W as f32,
        38.0,
        0.0,
        0x06131F,
        0x06131F,
        160,
    );
    draw_nav_icons(buf, 0xEAF2FA, 0x0B1A2C, 230);
}

fn draw_calendar_widget_bg(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    let (x, y, rw, rh) = CAL_WIDGET_RECT;
    fill_round_rect(
        buf,
        w,
        h,
        x as f32 + 2.0,
        y as f32 + 6.0,
        rw as f32,
        rh as f32,
        26.0,
        0x000000,
        0x000000,
        55,
    );
    fill_round_rect(
        buf, w, h, x as f32, y as f32, rw as f32, rh as f32, 26.0, 0x122A46, 0x1B315C, 200,
    );
    fill_round_rect(
        buf,
        w,
        h,
        x as f32 + 1.0,
        y as f32 + 1.0,
        rw as f32 - 2.0,
        rh as f32 - 2.0,
        25.0,
        0xFFFFFF,
        0xFFFFFF,
        16,
    );
    // Divider between the big date and the agenda column.
    fill_round_rect(
        buf,
        w,
        h,
        x as f32 + 132.0,
        y as f32 + 26.0,
        1.2,
        rh as f32 - 52.0,
        0.6,
        0xFFFFFF,
        0xFFFFFF,
        60,
    );
    // Colored agenda bullets.
    let bx = x as f32 + 152.0;
    fill_circle(buf, w, h, bx, y as f32 + 64.0, 3.6, 0x4FC3F7, 255);
    fill_circle(buf, w, h, bx, y as f32 + 90.0, 3.6, 0xFFC857, 255);
    fill_circle(buf, w, h, bx, y as f32 + 116.0, 3.6, 0xFF7E9C, 255);
}

fn draw_weather_widget_bg(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    let (x, y, rw, rh) = WEATHER_WIDGET_RECT;
    fill_round_rect(
        buf,
        w,
        h,
        x as f32 + 2.0,
        y as f32 + 6.0,
        rw as f32,
        rh as f32,
        26.0,
        0x000000,
        0x000000,
        55,
    );
    fill_round_rect(
        buf, w, h, x as f32, y as f32, rw as f32, rh as f32, 26.0, 0x1E3A70, 0x28518F, 205,
    );
    fill_round_rect(
        buf,
        w,
        h,
        x as f32 + 1.0,
        y as f32 + 1.0,
        rw as f32 - 2.0,
        rh as f32 - 2.0,
        25.0,
        0xFFFFFF,
        0xFFFFFF,
        16,
    );
    draw_chip_glyph(buf, w, h, x as f32 + 58.0, y as f32 + 80.0, 29.0);
}

fn draw_chip_glyph(buf: &mut [u32], w: i32, h: i32, cx: f32, cy: f32, size: f32) {
    let half = size * 0.5;
    let body = size * 0.68;
    let white = 0xEAF7FFu32;
    for i in 0..4 {
        let off = -half * 0.62 + i as f32 * half * 0.42;
        let pin = size * 0.17;
        draw_line_thick(buf, w, h, cx + off, cy - half, cx + off, cy - half - pin, size * 0.075, white, 235);
        draw_line_thick(buf, w, h, cx + off, cy + half, cx + off, cy + half + pin, size * 0.075, white, 235);
        draw_line_thick(buf, w, h, cx - half, cy + off, cx - half - pin, cy + off, size * 0.075, white, 235);
        draw_line_thick(buf, w, h, cx + half, cy + off, cx + half + pin, cy + off, size * 0.075, white, 235);
    }
    fill_round_rect(buf, w, h, cx - body * 0.5, cy - body * 0.5, body, body, size * 0.13, 0xF7FCFF, 0xD9EEFF, 250);
    fill_round_rect(
        buf, w, h,
        cx - body * 0.24, cy - body * 0.24,
        body * 0.48, body * 0.48,
        size * 0.07,
        0x1E88E5, 0x1565C0, 255,
    );
    fill_round_rect(
        buf, w, h,
        cx - body * 0.12, cy - body * 0.12,
        body * 0.24, body * 0.24,
        size * 0.035,
        0x9BE7FF, 0x38BDF8, 255,
    );
}

static HOME_PAGE0_ZLIB: &[u8] = include_bytes!("home_page0.z");

unsafe extern "C" {
    fn uncompress(
        dest: *mut u8,
        dest_len: *mut std::os::raw::c_ulong,
        source: *const u8,
        source_len: std::os::raw::c_ulong,
    ) -> i32;
}

/// Load the pre-rendered page-0 pixel buffer instead of re-rasterizing it at boot.
pub fn load_prebuilt_home_page0(buf: &mut [u32]) -> bool {
    let expected = (SCREEN_W * SCREEN_H) as usize * std::mem::size_of::<u32>();
    if buf.len() * std::mem::size_of::<u32>() < expected {
        return false;
    }
    let mut dest_len = expected as std::os::raw::c_ulong;
    let rc = unsafe {
        uncompress(
            buf.as_mut_ptr() as *mut u8,
            &mut dest_len,
            HOME_PAGE0_ZLIB.as_ptr(),
            HOME_PAGE0_ZLIB.len() as std::os::raw::c_ulong,
        )
    };
    rc == 0 && dest_len as usize == expected
}

pub fn render_home_page(buf: &mut [u32], page: usize) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    draw_wallpaper(buf);
    draw_home_status(buf);

    if page == 0 {
        draw_search_pill(buf);
        // Compact SoC/device badge (text is painted by LVGL).
        draw_chip_glyph(buf, w, h, 559.0, 49.0, 16.0);
        for (i, app) in GRID_APPS.iter().enumerate() {
            let (cx, cy) = grid_icon_center(i);
            draw_icon(buf, w, h, cx, cy, GRID_ICON, app.kind);
        }
    } else {
        // Page header pill: four-square "apps" glyph + "Tools & widgets" text.
        fill_round_rect(
            buf, w, h, 27.0, 34.0, 480.0, 40.0, 20.0, 0x000000, 0x000000, 70,
        );
        fill_round_rect(
            buf, w, h, 26.0, 31.0, 480.0, 40.0, 20.0, 0xF9FBFC, 0xE8EEF2, 238,
        );
        let glyph = [
            (48.0, 42.0, 0x0E8FA8u32),
            (59.0, 42.0, 0x3B82F6),
            (48.0, 53.0, 0xF59E0B),
            (59.0, 53.0, 0xEF4444),
        ];
        for (gx, gy, gc) in glyph {
            fill_round_rect(buf, w, h, gx, gy, 8.0, 8.0, 2.4, gc, gc, 245);
        }
        draw_calendar_widget_bg(buf);
        draw_weather_widget_bg(buf);
        for (i, app) in TOOLS_APPS.iter().enumerate() {
            let (cx, cy) = tools_icon_center(i);
            draw_icon(buf, w, h, cx, cy, GRID_ICON, app.kind);
        }
    }

    draw_page_dots(buf, page.min(1), 2);
    draw_dock(buf);
    draw_home_nav(buf);
}

fn draw_ring_icon(
    buf: &mut [u32],
    w: i32,
    h: i32,
    cx: f32,
    cy: f32,
    r_out: f32,
    thickness: f32,
    color: u32,
    alpha: u8,
) {
    fill_ring(
        buf,
        w,
        h,
        cx,
        cy,
        r_out,
        (r_out - thickness).max(0.0),
        color,
        alpha,
    );
}

fn draw_status_icons_themed(
    buf: &mut [u32],
    w: i32,
    h: i32,
    fg: u32,
    battery_cutout: u32,
    notifications: bool,
) {
    // Notification dots (only on the wallpaper home pages).
    if notifications {
        fill_circle(buf, w, h, 72.0, 14.0, 3.2, 0xFFB703, 220);
        fill_circle(buf, w, h, 84.0, 14.0, 3.2, 0x63E6BE, 220);
    }

    // Signal bars (4).
    for i in 0..4 {
        let bh = 4.0 + i as f32 * 2.4;
        fill_round_rect(
            buf,
            w,
            h,
            684.0 + i as f32 * 5.0,
            20.0 - bh,
            3.2,
            bh,
            1.0,
            fg,
            fg,
            225,
        );
    }
    // Wi-Fi arcs + dot.
    let wx = 720.0;
    let wy = 20.0;
    fill_circle(buf, w, h, wx, wy - 2.0, 2.0, fg, 235);
    fill_arc(buf, w, h, wx, wy, 8.0, 6.2, -130.0, -50.0, fg, 225);
    fill_arc(buf, w, h, wx, wy, 13.0, 11.2, -130.0, -50.0, fg, 210);
    // Battery outline + fill + nub.
    let bx = 762.0;
    let by = 8.0;
    fill_round_rect(buf, w, h, bx, by, 23.0, 12.0, 3.0, fg, fg, 220);
    fill_round_rect(
        buf,
        w,
        h,
        bx + 1.5,
        by + 1.5,
        20.0,
        9.0,
        1.8,
        battery_cutout,
        battery_cutout,
        255,
    );
    fill_round_rect(
        buf,
        w,
        h,
        bx + 2.5,
        by + 2.5,
        14.6,
        7.0,
        1.0,
        0x4CD07D,
        0x4CD07D,
        250,
    );
    fill_round_rect(buf, w, h, bx + 23.5, by + 3.5, 2.0, 5.0, 1.0, fg, fg, 220);
}

fn draw_sun(buf: &mut [u32], w: i32, h: i32, cx: f32, cy: f32, r: f32) {
    let col = 0xFFD166;
    for k in 0..8 {
        let ang = k as f32 * std::f32::consts::PI / 4.0;
        let (s, c) = ang.sin_cos();
        draw_line_thick(
            buf,
            w,
            h,
            cx + c * (r + 3.0),
            cy + s * (r + 3.0),
            cx + c * (r + 7.0),
            cy + s * (r + 7.0),
            2.2,
            col,
            235,
        );
    }
    fill_circle(buf, w, h, cx, cy, r, col, 250);
    fill_circle(
        buf,
        w,
        h,
        cx - r * 0.25,
        cy - r * 0.25,
        r * 0.45,
        0xFFF3C4,
        200,
    );
}

fn draw_cloud(buf: &mut [u32], w: i32, h: i32, cx: f32, cy: f32, size: f32) {
    let c = 0xF4FAFF;
    fill_circle(
        buf,
        w,
        h,
        cx - size * 0.55,
        cy + size * 0.15,
        size * 0.48,
        c,
        240,
    );
    fill_circle(buf, w, h, cx, cy - size * 0.18, size * 0.62, c, 245);
    fill_circle(
        buf,
        w,
        h,
        cx + size * 0.55,
        cy + size * 0.1,
        size * 0.46,
        c,
        240,
    );
    fill_round_rect(
        buf,
        w,
        h,
        cx - size * 0.95,
        cy + size * 0.05,
        size * 1.9,
        size * 0.52,
        size * 0.25,
        c,
        c,
        245,
    );
}

// ---------------------------------------------------------------------------
// Icon renderer
// ---------------------------------------------------------------------------

fn draw_icon(buf: &mut [u32], w: i32, h: i32, cx: i32, cy: i32, size: i32, kind: AppKind) {
    let s = size as f32;
    let x = cx as f32 - s * 0.5;
    let y = cy as f32 - s * 0.5;
    let rad = s * 0.24;
    // Soft drop shadow.
    fill_round_rect(
        buf,
        w,
        h,
        x + 1.0,
        y + s * 0.06,
        s,
        s,
        rad,
        0x000000,
        0x000000,
        75,
    );
    // Tile gradient.
    let (top, bottom) = match kind {
        AppKind::PumpHmi => (0x2E9BF0, 0x0B4FA8),
        AppKind::Studio => (0x9B7BF7, 0x4F46E5),
        AppKind::Simulator => (0x34D8C0, 0x0F766E),
        AppKind::Mcp => (0xC084FC, 0x7C3AED),
        AppKind::QuickBoot => (0xFCD34D, 0xD97706),
        AppKind::Scenarios => (0x5CCBF5, 0x0369A1),
        AppKind::DeviceModel => (0x7FB2FF, 0x1E40AF),
        AppKind::LogicIr => (0x4ADE9D, 0x047857),
        AppKind::Fieldbus => (0xFDAA5A, 0xC2410C),
        AppKind::Monitor => (0x7C8EA6, 0x1E293B),
        AppKind::Docs => (0x7CC0FF, 0x1D4ED8),
        AppKind::About => (0x8BD9FA, 0x0284C7),
        AppKind::Templates => (0x4CDBF2, 0x0E7490),
        AppKind::Projects => (0xF8B74A, 0xB45309),
        AppKind::Tests => (0x6FE898, 0x15803D),
        AppKind::Deploy => (0xF99090, 0xB91C1C),
        AppKind::BootLog => (0x64748B, 0x0F172A),
        AppKind::Schemas => (0xD0A2FF, 0x7E22CE),
        AppKind::Diagnostics => (0xFD8FA2, 0xBE123C),
        AppKind::Phone => (0x53E07A, 0x1BA94C),
        AppKind::Messages => (0x6BB8FF, 0x1976D2),
        AppKind::Chrome => (0xFFFFFF, 0xE8EEF2),
        AppKind::Camera => (0x58616D, 0x242A32),
        AppKind::Gallery => (0xFFFFFF, 0xEEF2F5),
        AppKind::Clock => (0xFFFFFF, 0xDCE7F0),
        AppKind::Calendar => (0xFFFFFF, 0xE9EEF2),
        AppKind::Weather => (0x67D4FF, 0x2585D6),
        AppKind::Calculator => (0x4A5059, 0x23282E),
        AppKind::Music => (0xFF88A6, 0xC52C64),
        AppKind::Settings => (0xA4B6C7, 0x536B80),
        AppKind::Files => (0x7FD0FF, 0x1976D2),
        AppKind::Maps => (0xEAF3E6, 0xC9DFC4),
        AppKind::PlayStore => (0xFFFFFF, 0xEDF1F4),
        AppKind::Email => (0x6AA9F2, 0x2363B0),
        AppKind::Notes => (0xFFE48A, 0xF4B400),
        AppKind::Recorder => (0xFF9A8C, 0xD84234),
        AppKind::Contacts => (0x6DB4FF, 0x1565C0),
        AppKind::Snake => (0x123C52, 0x061420),
        AppKind::Birds => (0x5BB7E8, 0xF6C98F),
        AppKind::Browser => (0x4FB7F5, 0x1565C0),
        AppKind::Wallet => (0x49D6A4, 0x0E8A64),
        AppKind::Translate => (0x6FB5FF, 0x1D5FC4),
        AppKind::Video => (0xFF7373, 0xB71C1C),
        AppKind::Radio => (0xFFB36B, 0xD9571C),
        AppKind::Compass => (0xFF8A7A, 0xC6342B),
        AppKind::Fitness => (0x6EE7A8, 0x0F9D6A),
    };
    fill_round_rect(buf, w, h, x, y, s, s, rad, top, bottom, 255);
    // Top glossy edge.
    fill_round_rect(
        buf,
        w,
        h,
        x + s * 0.08,
        y + s * 0.045,
        s * 0.84,
        s * 0.12,
        s * 0.06,
        0xFFFFFF,
        0xFFFFFF,
        if matches!(
            kind,
            AppKind::Chrome
                | AppKind::Gallery
                | AppKind::PlayStore
                | AppKind::Clock
                | AppKind::Calendar
                | AppKind::Maps
        ) {
            0
        } else {
            34
        },
    );
    draw_symbol(buf, w, h, cx as f32, cy as f32, s, kind);
}

fn draw_symbol(buf: &mut [u32], w: i32, h: i32, cx: f32, cy: f32, s: f32, kind: AppKind) {
    let u = s / 64.0;
    let white = 0xF7FCFFu32;
    match kind {
        AppKind::PumpHmi => {
            fill_ring(buf, w, h, cx - 1.0 * u, cy + 1.0 * u, 18.0 * u, 12.5 * u, white, 255);
            fill_circle(buf, w, h, cx - 1.0 * u, cy + 1.0 * u, 4.5 * u, white, 255);
            for k in 0..3 {
                let ang = k as f32 * std::f32::consts::TAU / 3.0;
                let (sx, sy) = ang.sin_cos();
                draw_line_thick(
                    buf, w, h,
                    cx - 1.0 * u + sx * 4.5 * u,
                    cy + 1.0 * u + sy * 4.5 * u,
                    cx - 1.0 * u + sx * 15.5 * u,
                    cy + 1.0 * u + sy * 15.5 * u,
                    3.0 * u, white, 255,
                );
            }
            draw_line_thick(buf, w, h, cx + 17.0 * u, cy + 1.0 * u, cx + 25.0 * u, cy + 1.0 * u, 5.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx + 22.0 * u, cy - 5.0 * u, cx + 22.0 * u, cy - 13.0 * u, 4.0 * u, white, 255);
        }
        AppKind::Studio => {
            fill_round_rect(buf, w, h, cx - 20.0 * u, cy - 17.0 * u, 40.0 * u, 34.0 * u, 6.0 * u, white, white, 255);
            let panes = [
                (cx - 15.0 * u, cy - 12.0 * u, 0x7C5CE6),
                (cx + 1.0 * u, cy - 12.0 * u, 0x38BDF8),
                (cx - 15.0 * u, cy + 1.0 * u, 0x22D3EE),
                (cx + 1.0 * u, cy + 1.0 * u, 0xF59E0B),
            ];
            for (px, py, c) in panes {
                fill_round_rect(buf, w, h, px, py, 14.0 * u, 11.0 * u, 2.5 * u, c, c, 255);
            }
        }
        AppKind::Simulator => {
            fill_round_rect(buf, w, h, cx - 21.0 * u, cy - 17.0 * u, 42.0 * u, 34.0 * u, 6.0 * u, white, white, 255);
            fill_triangle(
                buf, w, h,
                (cx - 7.0 * u, cy - 9.0 * u),
                (cx - 7.0 * u, cy + 9.0 * u),
                (cx + 10.0 * u, cy),
                0x0F766E, 255,
            );
        }
        AppKind::Mcp => {
            let nodes = [(cx - 14.0 * u, cy + 12.0 * u), (cx + 14.0 * u, cy + 12.0 * u), (cx, cy - 14.0 * u)];
            for i in 0..3 {
                let (x1, y1) = nodes[i];
                let (x2, y2) = nodes[(i + 1) % 3];
                draw_line_thick(buf, w, h, x1, y1, x2, y2, 3.0 * u, white, 220);
            }
            for (x, y) in nodes {
                fill_circle(buf, w, h, x, y, 6.5 * u, white, 255);
            }
            fill_circle(buf, w, h, cx, cy, 3.0 * u, 0x7C3AED, 255);
        }
        AppKind::QuickBoot => {
            fill_triangle(
                buf, w, h,
                (cx + 4.0 * u, cy - 23.0 * u),
                (cx - 14.0 * u, cy + 3.0 * u),
                (cx - 1.0 * u, cy + 3.0 * u),
                white, 255,
            );
            fill_triangle(
                buf, w, h,
                (cx - 4.0 * u, cy + 23.0 * u),
                (cx + 14.0 * u, cy - 3.0 * u),
                (cx + 1.0 * u, cy - 3.0 * u),
                white, 255,
            );
        }
        AppKind::Scenarios => {
            for i in 0..3 {
                let y = cy - 15.0 * u + i as f32 * 13.0 * u;
                fill_circle(buf, w, h, cx - 16.0 * u, y + 2.0 * u, 3.2 * u, white, 255);
                fill_round_rect(buf, w, h, cx - 8.0 * u, y, 24.0 * u - i as f32 * 3.0 * u, 4.2 * u, 2.1 * u, white, white, 235);
            }
            draw_line_thick(buf, w, h, cx - 18.0 * u, cy - 21.0 * u, cx - 18.0 * u, cy + 20.0 * u, 2.0 * u, white, 160);
        }
        AppKind::DeviceModel => {
            for i in 0..4 {
                let off = -12.0 * u + i as f32 * 8.0 * u;
                draw_line_thick(buf, w, h, cx + off, cy - 21.0 * u, cx + off, cy - 16.0 * u, 2.6 * u, white, 255);
                draw_line_thick(buf, w, h, cx + off, cy + 16.0 * u, cx + off, cy + 21.0 * u, 2.6 * u, white, 255);
                draw_line_thick(buf, w, h, cx - 21.0 * u, cy + off, cx - 16.0 * u, cy + off, 2.6 * u, white, 255);
                draw_line_thick(buf, w, h, cx + 16.0 * u, cy + off, cx + 21.0 * u, cy + off, 2.6 * u, white, 255);
            }
            fill_round_rect(buf, w, h, cx - 15.0 * u, cy - 15.0 * u, 30.0 * u, 30.0 * u, 5.0 * u, white, white, 255);
            fill_round_rect(buf, w, h, cx - 8.0 * u, cy - 8.0 * u, 16.0 * u, 16.0 * u, 3.0 * u, 0x1E40AF, 0x1E40AF, 255);
        }
        AppKind::LogicIr => {
            fill_round_rect(buf, w, h, cx - 23.0 * u, cy - 14.0 * u, 22.0 * u, 16.0 * u, 4.0 * u, white, white, 255);
            fill_round_rect(buf, w, h, cx + 1.0 * u, cy - 2.0 * u, 22.0 * u, 16.0 * u, 4.0 * u, white, white, 255);
            draw_line_thick(buf, w, h, cx - 1.0 * u, cy - 6.0 * u, cx + 10.0 * u, cy - 6.0 * u, 2.8 * u, white, 255);
            draw_line_thick(buf, w, h, cx + 10.0 * u, cy - 6.0 * u, cx + 4.0 * u, cy + 6.0 * u, 2.8 * u, white, 255);
            draw_line_thick(buf, w, h, cx - 15.0 * u, cy - 6.0 * u, cx - 7.0 * u, cy - 6.0 * u, 2.4 * u, 0x047857, 255);
        }
        AppKind::Fieldbus => {
            draw_line_thick(buf, w, h, cx - 22.0 * u, cy + 9.0 * u, cx - 12.0 * u, cy - 9.0 * u, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx - 12.0 * u, cy - 9.0 * u, cx - 2.0 * u, cy + 9.0 * u, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx - 2.0 * u, cy + 9.0 * u, cx + 8.0 * u, cy - 9.0 * u, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx + 8.0 * u, cy - 9.0 * u, cx + 18.0 * u, cy + 9.0 * u, 4.0 * u, white, 255);
            fill_circle(buf, w, h, cx - 22.0 * u, cy + 9.0 * u, 3.8 * u, white, 255);
            fill_circle(buf, w, h, cx + 18.0 * u, cy + 9.0 * u, 3.8 * u, white, 255);
        }
        AppKind::Monitor => {
            let bars = [(cx - 16.0 * u, 12.0 * u), (cx - 5.0 * u, 24.0 * u), (cx + 6.0 * u, 17.0 * u), (cx + 17.0 * u, 29.0 * u)];
            for (bx, bh) in bars {
                fill_round_rect(buf, w, h, bx - 3.0 * u, cy + 15.0 * u - bh, 6.0 * u, bh, 2.0 * u, white, white, 255);
            }
            draw_line_thick(buf, w, h, cx - 22.0 * u, cy + 17.0 * u, cx + 22.0 * u, cy + 17.0 * u, 2.4 * u, white, 200);
        }
        AppKind::Docs => {
            fill_round_rect(buf, w, h, cx - 16.0 * u, cy - 22.0 * u, 32.0 * u, 44.0 * u, 4.0 * u, white, white, 255);
            for i in 0..4 {
                let wlen = if i == 3 { 14.0 } else { 20.0 };
                fill_round_rect(buf, w, h, cx - 10.0 * u, cy - 13.0 * u + i as f32 * 8.0 * u, wlen * u, 2.8 * u, 1.4 * u, 0x1D4ED8, 0x1D4ED8, 230);
            }
        }
        AppKind::About => {
            fill_ring(buf, w, h, cx, cy, 21.0 * u, 16.0 * u, white, 255);
            fill_circle(buf, w, h, cx, cy - 10.0 * u, 3.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx, cy - 3.0 * u, cx, cy + 11.0 * u, 4.5 * u, white, 255);
        }
        AppKind::Templates => {
            fill_round_rect(buf, w, h, cx - 13.0 * u, cy - 20.0 * u, 32.0 * u, 38.0 * u, 4.0 * u, white, white, 160);
            fill_round_rect(buf, w, h, cx - 19.0 * u, cy - 14.0 * u, 32.0 * u, 38.0 * u, 4.0 * u, white, white, 255);
            for i in 0..3 {
                fill_round_rect(buf, w, h, cx - 14.0 * u, cy - 7.0 * u + i as f32 * 7.0 * u, 18.0 * u, 2.6 * u, 1.3 * u, 0x0E7490, 0x0E7490, 220);
            }
        }
        AppKind::Projects => {
            fill_round_rect(buf, w, h, cx - 22.0 * u, cy - 11.0 * u, 16.0 * u, 8.0 * u, 2.5 * u, white, white, 255);
            fill_round_rect(buf, w, h, cx - 22.0 * u, cy - 8.0 * u, 44.0 * u, 27.0 * u, 4.0 * u, white, white, 255);
            fill_round_rect(buf, w, h, cx - 18.0 * u, cy - 4.0 * u, 36.0 * u, 3.0 * u, 1.5 * u, 0xF59E0B, 0xF59E0B, 230);
        }
        AppKind::Tests => {
            draw_line_thick(buf, w, h, cx - 19.0 * u, cy + 1.0 * u, cx - 6.0 * u, cy + 14.0 * u, 6.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx - 6.0 * u, cy + 14.0 * u, cx + 21.0 * u, cy - 16.0 * u, 6.0 * u, white, 255);
        }
        AppKind::Deploy => {
            draw_line_thick(buf, w, h, cx, cy + 20.0 * u, cx, cy - 15.0 * u, 5.0 * u, white, 255);
            fill_triangle(
                buf, w, h,
                (cx, cy - 23.0 * u),
                (cx - 15.0 * u, cy - 6.0 * u),
                (cx + 15.0 * u, cy - 6.0 * u),
                white, 255,
            );
            draw_line_thick(buf, w, h, cx - 21.0 * u, cy + 22.0 * u, cx + 21.0 * u, cy + 22.0 * u, 4.0 * u, white, 220);
        }
        AppKind::BootLog => {
            fill_round_rect(buf, w, h, cx - 22.0 * u, cy - 17.0 * u, 44.0 * u, 34.0 * u, 5.0 * u, white, white, 255);
            for i in 0..3 {
                let y = cy - 9.0 * u + i as f32 * 9.0 * u;
                fill_circle(buf, w, h, cx - 14.0 * u, y, 2.0 * u, 0x0F172A, 230);
                fill_round_rect(buf, w, h, cx - 8.0 * u, y - 1.3 * u, 20.0 * u, 2.6 * u, 1.3 * u, 0x0F172A, 0x0F172A, 200);
            }
        }
        AppKind::Schemas => {
            draw_line_thick(buf, w, h, cx - 11.0 * u, cy - 21.0 * u, cx - 22.0 * u, cy - 13.0 * u, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx - 22.0 * u, cy - 13.0 * u, cx - 22.0 * u, cy + 13.0 * u, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx - 22.0 * u, cy + 13.0 * u, cx - 11.0 * u, cy + 21.0 * u, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx + 11.0 * u, cy - 21.0 * u, cx + 22.0 * u, cy - 13.0 * u, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx + 22.0 * u, cy - 13.0 * u, cx + 22.0 * u, cy + 13.0 * u, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx + 22.0 * u, cy + 13.0 * u, cx + 11.0 * u, cy + 21.0 * u, 4.0 * u, white, 255);
            fill_circle(buf, w, h, cx, cy, 4.0 * u, white, 255);
        }
        AppKind::Diagnostics => {
            draw_line_thick(buf, w, h, cx - 23.0 * u, cy, cx - 11.0 * u, cy, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx - 11.0 * u, cy, cx - 4.0 * u, cy - 15.0 * u, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx - 4.0 * u, cy - 15.0 * u, cx + 5.0 * u, cy + 14.0 * u, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx + 5.0 * u, cy + 14.0 * u, cx + 12.0 * u, cy, 4.0 * u, white, 255);
            draw_line_thick(buf, w, h, cx + 12.0 * u, cy, cx + 23.0 * u, cy, 4.0 * u, white, 255);
        }
        AppKind::Phone => {
            // Handset diagonal silhouette with ear/mouth pieces.
            let white = 0xF7FCF8;
            draw_line_thick(
                buf,
                w,
                h,
                cx - 15.0 * u,
                cy + 10.0 * u,
                cx - 7.0 * u,
                cy + 15.0 * u,
                7.0 * u,
                white,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 7.0 * u,
                cy + 15.0 * u,
                cx + 3.0 * u,
                cy + 11.0 * u,
                7.0 * u,
                white,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx + 3.0 * u,
                cy + 11.0 * u,
                cx + 12.0 * u,
                cy - 1.0 * u,
                7.0 * u,
                white,
                255,
            );
            fill_circle(buf, w, h, cx - 15.0 * u, cy + 10.0 * u, 5.4 * u, white, 255);
            fill_circle(buf, w, h, cx + 13.0 * u, cy - 3.0 * u, 5.4 * u, white, 255);
        }
        AppKind::Messages => {
            fill_round_rect(
                buf,
                w,
                h,
                cx - 17.0 * u,
                cy - 15.0 * u,
                34.0 * u,
                25.0 * u,
                8.0 * u,
                0xF8FCFF,
                0xF8FCFF,
                255,
            );
            fill_triangle(
                buf,
                w,
                h,
                (cx - 8.0 * u, cy + 8.0 * u),
                (cx + 2.0 * u, cy + 8.0 * u),
                (cx - 12.0 * u, cy + 19.0 * u),
                0xF8FCFF,
                255,
            );
            for i in -1..=1 {
                fill_circle(
                    buf,
                    w,
                    h,
                    cx + i as f32 * 7.0 * u,
                    cy - 2.5 * u,
                    2.1 * u,
                    0x2B86DB,
                    240,
                );
            }
        }
        AppKind::Chrome => {
            let r = 21.0 * u;
            let x0 = (cx - r - 1.0).floor() as i32;
            let y0 = (cy - r - 1.0).floor() as i32;
            let x1 = (cx + r + 1.0).ceil() as i32;
            let y1 = (cy + r + 1.0).ceil() as i32;
            for y in y0.max(0)..=y1.min(h - 1) {
                let dy = (y as f32 + 0.5 - cy) / r;
                for x in x0.max(0)..=x1.min(w - 1) {
                    let dx = (x as f32 + 0.5 - cx) / r;
                    let d2 = dx * dx + dy * dy;
                    if d2 <= 1.0 {
                        let ang = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
                        let col = if (ang >= 0.0 && ang < 120.0) || ang >= 300.0 {
                            0xEA4335
                        } else if ang < 240.0 {
                            0xFBBC05
                        } else {
                            0x34A853
                        };
                        blend_px(buf, w, h, x, y, col, 255);
                    }
                }
            }
            fill_circle(buf, w, h, cx, cy, 10.5 * u, 0xFFFFFF, 255);
            fill_circle(buf, w, h, cx, cy, 8.2 * u, 0x4285F4, 255);
        }
        AppKind::Camera => {
            fill_round_rect(
                buf,
                w,
                h,
                cx - 21.0 * u,
                cy - 12.0 * u,
                42.0 * u,
                31.0 * u,
                7.0 * u,
                0x454D57,
                0x2A3037,
                255,
            );
            fill_round_rect(
                buf,
                w,
                h,
                cx - 10.0 * u,
                cy - 18.0 * u,
                19.0 * u,
                9.0 * u,
                3.0 * u,
                0x454D57,
                0x333941,
                255,
            );
            fill_circle(buf, w, h, cx, cy + 3.0 * u, 12.5 * u, 0xDCE3EA, 255);
            fill_circle(buf, w, h, cx, cy + 3.0 * u, 9.8 * u, 0x0E1B26, 255);
            fill_circle(buf, w, h, cx, cy + 3.0 * u, 6.2 * u, 0x1B3A52, 255);
            fill_circle(buf, w, h, cx - 3.0 * u, cy, 2.4 * u, 0x8AD8FF, 180);
            fill_circle(
                buf,
                w,
                h,
                cx + 14.0 * u,
                cy - 11.0 * u,
                2.2 * u,
                0xF05A4B,
                245,
            );
        }
        AppKind::Gallery => {
            // Google Photos-style pinwheel.
            let cols = [0xEA4335u32, 0xFBBC05, 0x34A853, 0x4285F4];
            for i in 0..4 {
                let ang = i as f32 * std::f32::consts::FRAC_PI_2;
                let px = cx + ang.cos() * 9.0 * u;
                let py = cy + ang.sin() * 9.0 * u;
                fill_circle(buf, w, h, px, py, 8.6 * u, cols[i], 245);
                fill_circle(buf, w, h, px + 2.0 * u, py - 2.0 * u, 3.8 * u, 0xFFFFFF, 80);
            }
            fill_circle(buf, w, h, cx, cy, 4.2 * u, 0xFFFFFF, 245);
        }
        AppKind::Clock => {
            fill_circle(buf, w, h, cx, cy, 22.5 * u, 0xFFFFFF, 255);
            fill_ring(buf, w, h, cx, cy, 22.5 * u, 20.5 * u, 0xCBD7E1, 255);
            for i in 0..12 {
                let ang = i as f32 * std::f32::consts::PI / 6.0;
                let (sx, sy) = ang.sin_cos();
                let r1 = 17.5 * u;
                let r2 = if i % 3 == 0 { 14.0 * u } else { 15.5 * u };
                draw_line_thick(
                    buf,
                    w,
                    h,
                    cx + sx * r1,
                    cy - sy * r1,
                    cx + sx * r2,
                    cy - sy * r2,
                    1.4 * u,
                    0x4B6373,
                    220,
                );
            }
            // Hour ~10, minute ~2.
            draw_line_thick(
                buf,
                w,
                h,
                cx,
                cy,
                cx - 7.0 * u,
                cy - 5.5 * u,
                3.0 * u,
                0x163D52,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx,
                cy,
                cx + 11.0 * u,
                cy - 9.0 * u,
                2.2 * u,
                0x163D52,
                255,
            );
            fill_circle(buf, w, h, cx, cy, 2.4 * u, 0xE14B3D, 255);
        }
        AppKind::Calendar => {
            // Page.
            fill_round_rect(
                buf,
                w,
                h,
                cx - 18.0 * u,
                cy - 19.0 * u,
                36.0 * u,
                39.0 * u,
                6.0 * u,
                0xFFFFFF,
                0xF3F6F8,
                255,
            );
            // Red header clipped top.
            fill_round_rect(
                buf,
                w,
                h,
                cx - 18.0 * u,
                cy - 19.0 * u,
                36.0 * u,
                12.0 * u,
                5.0 * u,
                0xE53935,
                0xE53935,
                255,
            );
            fill_round_rect(
                buf,
                w,
                h,
                cx - 18.0 * u,
                cy - 12.0 * u,
                36.0 * u,
                4.0 * u,
                0.0,
                0xE53935,
                0xE53935,
                255,
            );
            // Binder rings.
            for sx in [-9.0f32, 9.0] {
                fill_round_rect(
                    buf,
                    w,
                    h,
                    cx + sx * u - 2.2 * u,
                    cy - 23.0 * u,
                    4.4 * u,
                    8.0 * u,
                    2.2 * u,
                    0xD7DEE4,
                    0xD7DEE4,
                    255,
                );
            }
            draw_digit7(
                buf,
                w,
                h,
                cx - 14.0 * u,
                cy - 3.0 * u,
                2.6 * u,
                0x263845,
                2,
                255,
            );
            draw_digit7(
                buf,
                w,
                h,
                cx + 2.0 * u,
                cy - 3.0 * u,
                2.6 * u,
                0x263845,
                9,
                255,
            );
        }
        AppKind::Weather => {
            draw_sun(buf, w, h, cx - 10.0 * u, cy - 12.0 * u, 8.5 * u);
            draw_cloud(buf, w, h, cx + 3.0 * u, cy + 9.0 * u, 15.0 * u);
        }
        AppKind::Calculator => {
            fill_round_rect(
                buf,
                w,
                h,
                cx - 17.0 * u,
                cy - 22.0 * u,
                34.0 * u,
                12.0 * u,
                3.0 * u,
                0x11161B,
                0x11161B,
                255,
            );
            draw_digit7(
                buf,
                w,
                h,
                cx + 1.0 * u,
                cy - 19.5 * u,
                1.3 * u,
                0x7CF0B0,
                4,
                240,
            );
            draw_digit7(
                buf,
                w,
                h,
                cx + 9.0 * u,
                cy - 19.5 * u,
                1.3 * u,
                0x7CF0B0,
                2,
                240,
            );
            for r in 0..3 {
                for c in 0..3 {
                    let bx = cx - 17.0 * u + c as f32 * 12.0 * u;
                    let by = cy - 7.0 * u + r as f32 * 9.5 * u;
                    let col = if c == 2 {
                        0xF39C12
                    } else if r == 2 && c == 0 {
                        0x9AA4AE
                    } else {
                        0x6B747D
                    };
                    fill_round_rect(buf, w, h, bx, by, 9.5 * u, 7.8 * u, 2.2 * u, col, col, 245);
                }
            }
        }
        AppKind::Music => {
            let white = 0xFFF7FB;
            draw_line_thick(
                buf,
                w,
                h,
                cx + 10.0 * u,
                cy - 17.0 * u,
                cx + 10.0 * u,
                cy + 9.0 * u,
                4.0 * u,
                white,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 11.0 * u,
                cy - 8.0 * u,
                cx - 11.0 * u,
                cy + 15.0 * u,
                4.0 * u,
                white,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 11.0 * u,
                cy - 8.0 * u,
                cx + 10.0 * u,
                cy - 13.0 * u,
                5.0 * u,
                white,
                255,
            );
            fill_ellipse(
                buf,
                w,
                h,
                cx - 15.0 * u,
                cy + 16.0 * u,
                7.0 * u,
                5.2 * u,
                white,
                255,
            );
            fill_ellipse(
                buf,
                w,
                h,
                cx + 6.0 * u,
                cy + 9.0 * u,
                7.0 * u,
                5.2 * u,
                white,
                255,
            );
        }
        AppKind::Settings => {
            let light = 0xF7FAFC;
            for k in 0..8 {
                let ang = k as f32 * std::f32::consts::PI / 4.0;
                let (sx, sy) = ang.sin_cos();
                draw_line_thick(
                    buf,
                    w,
                    h,
                    cx + sx * 13.5 * u,
                    cy - sy * 13.5 * u,
                    cx + sx * 19.5 * u,
                    cy - sy * 19.5 * u,
                    4.4 * u,
                    light,
                    245,
                );
            }
            fill_circle(buf, w, h, cx, cy, 14.5 * u, light, 250);
            fill_circle(buf, w, h, cx, cy, 6.0 * u, 0x5B7489, 255);
        }
        AppKind::Files => {
            // Folder tab + body.
            fill_round_rect(
                buf,
                w,
                h,
                cx - 20.0 * u,
                cy - 16.0 * u,
                20.0 * u,
                10.0 * u,
                3.0 * u,
                0xBDE7FF,
                0xBDE7FF,
                255,
            );
            fill_round_rect(
                buf,
                w,
                h,
                cx - 20.0 * u,
                cy - 10.0 * u,
                40.0 * u,
                28.0 * u,
                6.0 * u,
                0xF2FAFF,
                0xD5EEFF,
                255,
            );
            fill_round_rect(
                buf,
                w,
                h,
                cx - 14.0 * u,
                cy - 3.0 * u,
                28.0 * u,
                3.0 * u,
                1.5 * u,
                0x7CC4F2,
                0x7CC4F2,
                190,
            );
            fill_round_rect(
                buf,
                w,
                h,
                cx - 14.0 * u,
                cy + 4.0 * u,
                18.0 * u,
                3.0 * u,
                1.5 * u,
                0x7CC4F2,
                0x7CC4F2,
                160,
            );
        }
        AppKind::Maps => {
            // Map features.
            fill_round_rect(
                buf,
                w,
                h,
                cx - 22.0 * u,
                cy - 22.0 * u,
                44.0 * u,
                44.0 * u,
                22.0 * u,
                0xEFF5EA,
                0xD6E8D1,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 22.0 * u,
                cy + 6.0 * u,
                cx + 22.0 * u,
                cy - 5.0 * u,
                4.0 * u,
                0xFFFFFF,
                235,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 8.0 * u,
                cy - 22.0 * u,
                cx - 1.0 * u,
                cy + 22.0 * u,
                3.0 * u,
                0xFFFFFF,
                220,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx + 8.0 * u,
                cy - 20.0 * u,
                cx + 13.0 * u,
                cy + 22.0 * u,
                2.6 * u,
                0xB9D6F4,
                235,
            );
            // Red pin.
            fill_circle(
                buf,
                w,
                h,
                cx - 2.0 * u,
                cy - 7.0 * u,
                9.0 * u,
                0xE53935,
                255,
            );
            fill_triangle(
                buf,
                w,
                h,
                (cx - 7.5 * u, cy - 1.0 * u),
                (cx + 3.5 * u, cy - 1.0 * u),
                (cx - 2.0 * u, cy + 13.0 * u),
                0xE53935,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx - 2.0 * u,
                cy - 7.0 * u,
                3.4 * u,
                0xFFFFFF,
                250,
            );
        }
        AppKind::PlayStore => {
            let a = (cx - 16.0 * u, cy - 18.0 * u);
            let b = (cx - 16.0 * u, cy + 18.0 * u);
            let c = (cx + 18.0 * u, cy);
            let m = (cx - 4.0 * u, cy);
            fill_triangle(buf, w, h, a, (cx - 4.0 * u, cy - 7.0 * u), m, 0x00C3FF, 255);
            fill_triangle(
                buf,
                w,
                h,
                a,
                (cx - 4.0 * u, cy - 7.0 * u),
                (cx - 9.0 * u, cy),
                0x00E676,
                255,
            );
            fill_triangle(buf, w, h, b, (cx - 4.0 * u, cy + 7.0 * u), m, 0xFFC400, 255);
            fill_triangle(
                buf,
                w,
                h,
                b,
                (cx - 4.0 * u, cy + 7.0 * u),
                (cx - 9.0 * u, cy),
                0xFF5252,
                255,
            );
            fill_triangle(
                buf,
                w,
                h,
                (cx - 4.0 * u, cy - 7.0 * u),
                (cx - 4.0 * u, cy + 7.0 * u),
                c,
                0x4285F4,
                255,
            );
            fill_triangle(buf, w, h, a, b, (cx - 9.0 * u, cy), 0x00B0FF, 255);
        }
        AppKind::Email => {
            let white = 0xF8FCFF;
            fill_round_rect(
                buf,
                w,
                h,
                cx - 19.0 * u,
                cy - 13.0 * u,
                38.0 * u,
                27.0 * u,
                4.0 * u,
                white,
                white,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 17.0 * u,
                cy - 11.0 * u,
                cx,
                cy + 2.0 * u,
                2.8 * u,
                0x8FB8E8,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx + 17.0 * u,
                cy - 11.0 * u,
                cx,
                cy + 2.0 * u,
                2.8 * u,
                0x8FB8E8,
                255,
            );
            fill_triangle(
                buf,
                w,
                h,
                (cx - 18.0 * u, cy + 13.0 * u),
                (cx - 2.0 * u, cy + 1.0 * u),
                (cx - 18.0 * u, cy - 1.0 * u),
                0xD9E8F8,
                200,
            );
            fill_triangle(
                buf,
                w,
                h,
                (cx + 18.0 * u, cy + 13.0 * u),
                (cx + 2.0 * u, cy + 1.0 * u),
                (cx + 18.0 * u, cy - 1.0 * u),
                0xD9E8F8,
                200,
            );
        }
        AppKind::Notes => {
            fill_round_rect(
                buf,
                w,
                h,
                cx - 17.0 * u,
                cy - 20.0 * u,
                34.0 * u,
                40.0 * u,
                5.0 * u,
                0xFFFDF6,
                0xF5F1E5,
                255,
            );
            fill_round_rect(
                buf,
                w,
                h,
                cx - 17.0 * u,
                cy - 20.0 * u,
                34.0 * u,
                9.0 * u,
                5.0 * u,
                0xF9B208,
                0xF9B208,
                255,
            );
            fill_round_rect(
                buf,
                w,
                h,
                cx - 17.0 * u,
                cy - 14.0 * u,
                34.0 * u,
                4.0 * u,
                0.0,
                0xF9B208,
                0xF9B208,
                255,
            );
            for i in 0..3 {
                let ly = cy - 1.0 * u + i as f32 * 7.0 * u;
                draw_line_thick(
                    buf,
                    w,
                    h,
                    cx - 12.0 * u,
                    ly,
                    cx + (12.0 - i as f32 * 3.0) * u,
                    ly,
                    1.8 * u,
                    0xB9B09B,
                    220,
                );
            }
        }
        AppKind::Recorder => {
            let white = 0xFFF7F5;
            fill_round_rect(
                buf,
                w,
                h,
                cx - 6.5 * u,
                cy - 19.0 * u,
                13.0 * u,
                23.0 * u,
                6.5 * u,
                white,
                white,
                255,
            );
            fill_arc(
                buf,
                w,
                h,
                cx,
                cy + 2.0 * u,
                14.0 * u,
                11.8 * u,
                20.0,
                160.0,
                white,
                245,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx,
                cy + 16.0 * u,
                cx,
                cy + 23.0 * u,
                2.6 * u,
                white,
                250,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 8.0 * u,
                cy + 23.0 * u,
                cx + 8.0 * u,
                cy + 23.0 * u,
                2.6 * u,
                white,
                250,
            );
        }
        AppKind::Contacts => {
            let white = 0xF7FBFF;
            fill_circle(buf, w, h, cx, cy - 9.0 * u, 8.0 * u, white, 255);
            fill_circle(buf, w, h, cx, cy + 17.0 * u, 16.5 * u, white, 255);
            fill_round_rect(
                buf,
                w,
                h,
                cx - 17.0 * u,
                cy + 15.0 * u,
                34.0 * u,
                13.0 * u,
                4.0 * u,
                white,
                white,
                255,
            );
        }
        AppKind::Snake => {
            // Neon snake preview icon.
            fill_round_rect(
                buf,
                w,
                h,
                cx - 18.0 * u,
                cy - 18.0 * u,
                36.0 * u,
                36.0 * u,
                5.0 * u,
                0x0A1E2E,
                0x040C15,
                255,
            );
            for k in 0..5 {
                draw_line_thick(
                    buf,
                    w,
                    h,
                    cx - 15.0 * u + k as f32 * 7.5 * u,
                    cy - 16.0 * u,
                    cx - 15.0 * u + k as f32 * 7.5 * u,
                    cy + 16.0 * u,
                    0.6,
                    0x1E5B70,
                    130,
                );
            }
            for k in 0..5 {
                draw_line_thick(
                    buf,
                    w,
                    h,
                    cx - 16.0 * u,
                    cy - 14.0 * u + k as f32 * 7.0 * u,
                    cx + 16.0 * u,
                    cy - 14.0 * u + k as f32 * 7.0 * u,
                    0.6,
                    0x1E5B70,
                    130,
                );
            }
            let segs = [
                (-13.0f32, 4.0f32),
                (-6.0, 4.0),
                (1.0, 4.0),
                (7.0, 0.0),
                (11.0, -4.0),
            ];
            for (i, &(sx, sy)) in segs.iter().enumerate() {
                let r = if i == 4 { 5.0 } else { 4.3 };
                fill_round_rect(
                    buf,
                    w,
                    h,
                    cx + sx * u - r * u,
                    cy + sy * u - r * u,
                    r * 2.0 * u,
                    r * 2.0 * u,
                    r * 0.45 * u,
                    0x70FFB8,
                    0x0A8E80,
                    255,
                );
            }
            fill_circle(
                buf,
                w,
                h,
                cx + 12.0 * u,
                cy - 6.0 * u,
                1.0 * u,
                0x06242B,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx + 12.0 * u,
                cy - 2.5 * u,
                1.0 * u,
                0x06242B,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx + 10.0 * u,
                cy - 10.0 * u,
                1.3 * u,
                0xFF3D6E,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx + 13.0 * u,
                cy + 9.0 * u,
                1.4 * u,
                0xFFD166,
                230,
            );
        }
        AppKind::Birds => {
            // Sky/ground mini scene + red bird.
            fill_round_rect(
                buf,
                w,
                h,
                cx - 20.0 * u,
                cy - 20.0 * u,
                40.0 * u,
                40.0 * u,
                6.0 * u,
                0x4A9FD8,
                0xF5C88E,
                255,
            );
            fill_round_rect(
                buf,
                w,
                h,
                cx - 20.0 * u,
                cy + 7.0 * u,
                40.0 * u,
                13.0 * u,
                3.0 * u,
                0x4FA95A,
                0x2B6F3B,
                255,
            );
            // Slingshot post.
            draw_line_thick(
                buf,
                w,
                h,
                cx - 10.0 * u,
                cy + 8.0 * u,
                cx - 10.0 * u,
                cy - 3.0 * u,
                2.6 * u,
                0x5B341B,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 10.0 * u,
                cy - 3.0 * u,
                cx - 14.0 * u,
                cy - 9.0 * u,
                2.0 * u,
                0x5B341B,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 10.0 * u,
                cy - 3.0 * u,
                cx - 6.0 * u,
                cy - 9.0 * u,
                2.0 * u,
                0x5B341B,
                255,
            );
            // Red bird.
            fill_circle(
                buf,
                w,
                h,
                cx - 10.0 * u,
                cy - 2.0 * u,
                7.0 * u,
                0x3A0A12,
                250,
            );
            fill_circle(
                buf,
                w,
                h,
                cx - 10.0 * u,
                cy - 2.0 * u,
                6.0 * u,
                0xE63946,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx - 7.2 * u,
                cy - 4.0 * u,
                1.9 * u,
                0xFFFFFF,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx - 6.6 * u,
                cy - 4.0 * u,
                0.9 * u,
                0x121419,
                255,
            );
            fill_triangle(
                buf,
                w,
                h,
                (cx - 4.5 * u, cy - 1.5 * u),
                (cx - 4.5 * u, cy + 1.5 * u),
                (cx - 0.5 * u, cy),
                0xFFB703,
                255,
            );
            // Green pig on right.
            fill_circle(
                buf,
                w,
                h,
                cx + 11.0 * u,
                cy + 4.0 * u,
                5.4 * u,
                0x7CC576,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx + 9.5 * u,
                cy + 2.5 * u,
                1.2 * u,
                0xFFFFFF,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx + 12.5 * u,
                cy + 2.5 * u,
                1.2 * u,
                0xFFFFFF,
                255,
            );
            fill_ellipse(
                buf,
                w,
                h,
                cx + 11.0 * u,
                cy + 5.5 * u,
                2.4 * u,
                1.6 * u,
                0x9EE58D,
                255,
            );
        }
        AppKind::Browser => {
            let white = 0xF7FCFF;
            fill_circle(buf, w, h, cx, cy, 21.0 * u, white, 255);
            fill_circle(buf, w, h, cx, cy, 17.6 * u, 0x2F8BDA, 255);
            draw_line_thick(
                buf,
                w,
                h,
                cx - 16.5 * u,
                cy,
                cx + 16.5 * u,
                cy,
                1.8 * u,
                white,
                240,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 13.5 * u,
                cy - 8.5 * u,
                cx + 13.5 * u,
                cy - 8.5 * u,
                1.6 * u,
                white,
                210,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 13.5 * u,
                cy + 8.5 * u,
                cx + 13.5 * u,
                cy + 8.5 * u,
                1.6 * u,
                white,
                210,
            );
            fill_ellipse(buf, w, h, cx, cy, 8.6 * u, 17.6 * u, white, 255);
            fill_ellipse(buf, w, h, cx, cy, 6.0 * u, 15.2 * u, 0x2F8BDA, 255);
        }
        AppKind::Wallet => {
            fill_round_rect(
                buf,
                w,
                h,
                cx - 20.0 * u,
                cy - 11.0 * u,
                40.0 * u,
                27.0 * u,
                8.0 * u,
                0xF7FFFB,
                0xDAF6EA,
                255,
            );
            fill_round_rect(
                buf,
                w,
                h,
                cx - 15.0 * u,
                cy - 17.0 * u,
                22.0 * u,
                10.0 * u,
                4.0 * u,
                0xEAFFF6,
                0xD4F5E7,
                255,
            );
            fill_round_rect(
                buf,
                w,
                h,
                cx + 6.0 * u,
                cy - 3.0 * u,
                16.0 * u,
                13.0 * u,
                5.0 * u,
                0x0E8A64,
                0x0E8A64,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx + 10.5 * u,
                cy + 3.5 * u,
                2.4 * u,
                0xC9FFE6,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 14.0 * u,
                cy + 8.5 * u,
                cx - 2.0 * u,
                cy + 8.5 * u,
                2.0 * u,
                0x8FDCC0,
                235,
            );
        }
        AppKind::Translate => {
            fill_round_rect(
                buf,
                w,
                h,
                cx - 22.0 * u,
                cy - 20.0 * u,
                27.0 * u,
                24.0 * u,
                8.0 * u,
                0xF8FCFF,
                0xE8F2FF,
                255,
            );
            fill_triangle(
                buf,
                w,
                h,
                (cx - 13.0 * u, cy + 4.0 * u),
                (cx - 4.0 * u, cy + 4.0 * u),
                (cx - 18.0 * u, cy + 12.0 * u),
                0xF2F8FF,
                255,
            );
            // Letter "A" drawn with strokes.
            draw_line_thick(
                buf,
                w,
                h,
                cx - 15.0 * u,
                cy - 1.0 * u,
                cx - 9.0 * u,
                cy - 14.0 * u,
                2.6 * u,
                0x1D5FC4,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 9.0 * u,
                cy - 14.0 * u,
                cx - 3.0 * u,
                cy - 1.0 * u,
                2.6 * u,
                0x1D5FC4,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 13.0 * u,
                cy - 5.0 * u,
                cx - 5.0 * u,
                cy - 5.0 * u,
                2.2 * u,
                0x1D5FC4,
                255,
            );
            // Secondary speech bubble with text lines.
            fill_round_rect(
                buf,
                w,
                h,
                cx - 5.0 * u,
                cy - 5.0 * u,
                26.0 * u,
                23.0 * u,
                8.0 * u,
                0xFFF3D6,
                0xFFE2A8,
                255,
            );
            fill_triangle(
                buf,
                w,
                h,
                (cx + 9.0 * u, cy + 18.0 * u),
                (cx + 17.0 * u, cy + 18.0 * u),
                (cx + 20.0 * u, cy + 25.0 * u),
                0xFFE2A8,
                255,
            );
            for i in 0..3 {
                let ly = (cy - 1.0 + i as f32 * 5.0) * u;
                let rx = cx + (17.5 - i as f32 * 2.0) * u;
                draw_line_thick(buf, w, h, cx + 0.5 * u, ly, rx, ly, 1.8 * u, 0x1D5FC4, 235);
            }
        }
        AppKind::Video => {
            let white = 0xFFF8F8;
            // Video camera body.
            fill_round_rect(
                buf,
                w,
                h,
                cx - 25.0 * u,
                cy - 15.0 * u,
                36.0 * u,
                30.0 * u,
                7.0 * u,
                white,
                0xFFE3E3,
                255,
            );
            // Lens / camera head on the right.
            fill_triangle(
                buf,
                w,
                h,
                (cx + 9.0 * u, cy - 6.0 * u),
                (cx + 25.0 * u, cy - 15.0 * u),
                (cx + 25.0 * u, cy + 15.0 * u),
                white,
                255,
            );
            fill_triangle(
                buf,
                w,
                h,
                (cx + 9.0 * u, cy + 6.0 * u),
                (cx + 25.0 * u, cy - 15.0 * u),
                (cx + 25.0 * u, cy + 15.0 * u),
                0xFFE3E3,
                255,
            );
            // Play triangle cut into the camera body.
            fill_triangle(
                buf,
                w,
                h,
                (cx - 12.0 * u, cy - 8.5 * u),
                (cx - 12.0 * u, cy + 8.5 * u),
                (cx + 2.0 * u, cy),
                0xC62828,
                255,
            );
        }
        AppKind::Radio => {
            let white = 0xFFF8F2;
            draw_line_thick(
                buf,
                w,
                h,
                cx + 8.0 * u,
                cy - 8.0 * u,
                cx + 19.0 * u,
                cy - 24.0 * u,
                2.4 * u,
                white,
                250,
            );
            fill_circle(buf, w, h, cx + 19.0 * u, cy - 24.0 * u, 2.4 * u, white, 250);
            fill_round_rect(
                buf,
                w,
                h,
                cx - 22.0 * u,
                cy - 9.0 * u,
                44.0 * u,
                29.0 * u,
                7.0 * u,
                0xFFF8F2,
                0xFFE4CC,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx - 8.0 * u,
                cy + 5.5 * u,
                8.0 * u,
                0x8F3E13,
                255,
            );
            fill_circle(
                buf,
                w,
                h,
                cx - 8.0 * u,
                cy + 5.5 * u,
                3.4 * u,
                0xFFE4CC,
                255,
            );
            for i in 0..3 {
                fill_circle(
                    buf,
                    w,
                    h,
                    cx + (4.0 + i as f32 * 5.5) * u,
                    cy + 0.5 * u,
                    1.7 * u,
                    0xC95018,
                    235,
                );
            }
            draw_line_thick(
                buf,
                w,
                h,
                cx + 3.0 * u,
                cy + 10.0 * u,
                cx + 17.5 * u,
                cy + 10.0 * u,
                2.2 * u,
                0xC95018,
                230,
            );
        }
        AppKind::Compass => {
            let white = 0xFDFDFD;
            fill_circle(buf, w, h, cx, cy, 22.0 * u, white, 255);
            fill_ring(buf, w, h, cx, cy, 22.0 * u, 19.6 * u, 0xFFD3CE, 255);
            for k in 0..8 {
                let ang = k as f32 * std::f32::consts::PI / 4.0;
                let (s, c) = ang.sin_cos();
                let r1 = 15.5 * u;
                let r2 = if k % 2 == 0 { 18.5 * u } else { 17.2 * u };
                draw_line_thick(
                    buf,
                    w,
                    h,
                    cx + c * r1,
                    cy - s * r1,
                    cx + c * r2,
                    cy - s * r2,
                    1.4 * u,
                    0x9A3A30,
                    190,
                );
            }
            // Red north needle and grey south needle (rotated slightly NE/SW).
            fill_triangle(
                buf,
                w,
                h,
                (cx + 10.5 * u, cy - 15.5 * u),
                (cx - 3.2 * u, cy + 1.5 * u),
                (cx + 1.2 * u, cy + 2.8 * u),
                0xE53935,
                255,
            );
            fill_triangle(
                buf,
                w,
                h,
                (cx - 10.5 * u, cy + 15.5 * u),
                (cx + 3.2 * u, cy - 1.5 * u),
                (cx - 1.2 * u, cy - 2.8 * u),
                0x7A828C,
                255,
            );
            fill_circle(buf, w, h, cx, cy, 3.0 * u, 0x26303A, 255);
        }
        AppKind::Fitness => {
            let white = 0xF7FFFB;
            fill_circle(buf, w, h, cx - 7.0 * u, cy - 6.0 * u, 8.6 * u, white, 255);
            fill_circle(buf, w, h, cx + 7.0 * u, cy - 6.0 * u, 8.6 * u, white, 255);
            fill_triangle(
                buf,
                w,
                h,
                (cx - 14.8 * u, cy - 2.0 * u),
                (cx + 14.8 * u, cy - 2.0 * u),
                (cx, cy + 19.5 * u),
                white,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                cx - 9.0 * u,
                cy - 2.0 * u,
                cx - 3.0 * u,
                cy + 3.0 * u,
                2.2 * u,
                0x6EE7A8,
                170,
            );
        }
    }
}

// ===========================================================================
// Mini-app screens
// ===========================================================================

use crate::calendar::{days_in_month, weekday};

pub const APP_NAV_Y: i32 = 442;

pub const CAL_PREV_RECT: (i32, i32, i32, i32) = (24, 100, 48, 48);
pub const CAL_NEXT_RECT: (i32, i32, i32, i32) = (728, 100, 48, 48);
pub const CAL_GRID_X: i32 = 24;
pub const CAL_GRID_Y: i32 = 192;
pub const CAL_GRID_W: i32 = 752;
pub const CAL_GRID_H: i32 = 36;
pub const CAL_ROWS: usize = 6;
pub const CAL_INFO_Y: i32 = 412;

pub const CALC_KEYS: [&str; 20] = [
    "C", "DEL", "%", "/", "7", "8", "9", "*", "4", "5", "6", "-", "1", "2", "3", "+", "+/-", "0",
    ".", "=",
];
pub const CALC_KEY_X: i32 = 24;
pub const CALC_KEY_Y: i32 = 194;
pub const CALC_KEY_W: i32 = 179;
pub const CALC_KEY_H: i32 = 40;
pub const CALC_KEY_GAP_X: i32 = 12;
pub const CALC_KEY_GAP_Y: i32 = 7;

pub const RECORDER_CENTER: (i32, i32) = (400, 282);
pub const RECORDER_HIT_RADIUS: i32 = 74;
pub const MUSIC_PLAY_CENTER: (i32, i32) = (450, 314);
pub const MUSIC_PLAY_RADIUS: i32 = 46;

pub fn cal_col_bounds(col: usize) -> (i32, i32) {
    let c = col.min(6) as i32;
    let x0 = CAL_GRID_X + c * CAL_GRID_W / 7;
    let x1 = CAL_GRID_X + (c + 1) * CAL_GRID_W / 7;
    (x0, x1 - x0)
}

pub fn cal_cell_rect(row: usize, col: usize) -> (i32, i32, i32, i32) {
    let (x, cw) = cal_col_bounds(col);
    (x, CAL_GRID_Y + row as i32 * CAL_GRID_H, cw, CAL_GRID_H)
}

pub fn calc_key_rect(idx: usize) -> (i32, i32, i32, i32) {
    let col = (idx % 4) as i32;
    let row = (idx / 4) as i32;
    (
        CALC_KEY_X + col * (CALC_KEY_W + CALC_KEY_GAP_X),
        CALC_KEY_Y + row * (CALC_KEY_H + CALC_KEY_GAP_Y),
        CALC_KEY_W,
        CALC_KEY_H,
    )
}

/// (background top, background bottom, text color) for a calculator key.
pub fn calc_key_style(idx: usize) -> (u32, u32, u32) {
    match idx {
        0 => (0x3C4149, 0x333840, 0xFFB4AB), // C
        1 => (0x3C4149, 0x333840, 0xE3E6EB), // DEL
        2 | 3 => (0x3C4149, 0x333840, 0xA8C7FA),
        19 => (0xFB8C00, 0xE07B00, 0xFFFFFF), // =
        16 => (0x3C4149, 0x333840, 0xE3E6EB), // +/-
        _ if idx % 4 == 3 => (0x3C4149, 0x333840, 0xA8C7FA),
        _ => (0x2C2F35, 0x26292F, 0xFFFFFF),
    }
}

pub fn note_row_rect(idx: usize) -> (i32, i32, i32, i32) {
    (24, 108 + idx as i32 * 66, 272, 58)
}

pub fn settings_row_rect(idx: usize) -> (i32, i32, i32, i32) {
    (20, 204 + idx as i32 * 58, 760, 46)
}

pub fn is_dark_app(kind: AppKind) -> bool {
    matches!(kind, AppKind::Calculator)
}

pub fn app_title(kind: AppKind) -> &'static str {
    match kind {
        AppKind::PumpHmi => "Pump HMI",
        AppKind::Studio => "Studio",
        AppKind::Simulator => "Sim Lab",
        AppKind::Mcp => "AI MCP",
        AppKind::QuickBoot => "Quick Boot",
        AppKind::Scenarios => "Scenarios",
        AppKind::DeviceModel => "Device Model",
        AppKind::LogicIr => "Logic + IR",
        AppKind::Fieldbus => "Fieldbus",
        AppKind::Monitor => "System",
        AppKind::Docs => "Docs",
        AppKind::About => "About",
        AppKind::Templates => "Templates",
        AppKind::Projects => "Projects",
        AppKind::Tests => "Tests",
        AppKind::Deploy => "Deploy",
        AppKind::BootLog => "Boot Log",
        AppKind::Schemas => "Schemas",
        AppKind::Diagnostics => "Diagnostics",
        AppKind::Clock => "Clock",
        AppKind::Calendar => "Calendar",
        AppKind::Weather => "Weather",
        AppKind::Calculator => "Calculator",
        AppKind::Music => "Music",
        AppKind::Settings => "Settings",
        AppKind::Files => "Files",
        AppKind::Maps => "Maps",
        AppKind::PlayStore => "Play Store",
        AppKind::Email => "Email",
        AppKind::Notes => "Notes",
        AppKind::Recorder => "Recorder",
        AppKind::Contacts => "Contacts",
        AppKind::Snake => "NEON SNAKE",
        AppKind::Birds => "ANGRY BIRDS",
        AppKind::Phone => "Phone",
        AppKind::Messages => "Messages",
        AppKind::Chrome => "Chrome",
        AppKind::Camera => "Camera",
        AppKind::Gallery => "Gallery",
        AppKind::Browser => "Browser",
        AppKind::Wallet => "Wallet",
        AppKind::Translate => "Translate",
        AppKind::Video => "Video",
        AppKind::Radio => "Radio",
        AppKind::Compass => "Compass",
        AppKind::Fitness => "Fitness",
    }
}

/// Title, subtitle, description (multi-line) and accent color for simulated
/// system apps that have no dedicated mini app implementation.
pub fn generic_app_text(kind: AppKind) -> (&'static str, &'static str, &'static str, u32) {
    match kind {
        AppKind::PumpHmi => (
            "Pump Controller HMI",
            "PumpRTU-100  |  IR + Runtime Core + LVGL",
            "Pressure / temperature / flow, start & stop,
latched over-pressure and overload alarms.
Tap to launch /usr/bin/pump-hmi",
            0x0B4FA8,
        ),
        AppKind::Studio => (
            "EasyHMI Studio MVP",
            "6 workspaces  |  open JSON projects",
            "Project / Device / Scene / Logic /
Simulator / Deploy on the host at :8787.
Templates, cascaded rename and validation gate.",
            0x4F46E5,
        ),
        AppKind::Simulator => (
            "Deterministic Sim Lab",
            "Modbus RTU/TCP  |  CAN  |  ADC/PWM",
            "Fault injection: timeout, CRC, packet loss,
offline, bus-off, sensor noise and watchdog.
12 scenarios with record / replay diff.",
            0x0F766E,
        ),
        AppKind::Mcp => (
            "EasyHMI MCP + AI",
            "14 agent tools  |  validate -> deploy",
            "validate_project | compile_project
run_behavior_sim | run_replay_test
capture_screenshot | deploy_device",
            0x7C3AED,
        ),
        AppKind::QuickBoot => (
            "Fast Boot",
            "10.1s -> 1.19s power-on to display",
            "Quiet bootargs, UBI fastmap, pre-rendered
page0 asset and C boot helper.
Kernel 6.1.99 on RK3506.",
            0xD97706,
        ),
        AppKind::Scenarios => (
            "Verification Scenarios",
            "12 deterministic project cases",
            "Start/stop, alarms, Modbus RTU/TCP faults,
CAN bus-off, ADC/PWM, sensor noise,
watchdog restart and PC/board replay.",
            0x0369A1,
        ),
        AppKind::DeviceModel => (
            "Device Model v1",
            "Properties | Commands | Alarms | Protocols",
            "Hardware-neutral semantic model:
pressure / temperature / flow / DI-DO,
Modbus RTU/TCP, CAN, constraints and diagnostics.",
            0x1E40AF,
        ),
        AppKind::LogicIr => (
            "Logic Model + IR v1",
            "State machine -> platform-independent IR",
            "Timed transitions, command timeouts,
alarm latch/ack/reset and event actions.
Shared by PC simulator and RK3506 runtime.",
            0x047857,
        ),
        AppKind::Fieldbus => (
            "Fieldbus & I/O Lab",
            "Modbus RTU/TCP | CAN | DI/DO | ADC/PWM",
            "Holding registers & coils with scaling,
CAN frames, local DI/DO channels,
ADC raw counts and PWM duty readback.",
            0xC2410C,
        ),
        AppKind::Monitor => (
            "System Monitor",
            "RK3506G  |  800x480 DRM / evdev",
            "Linux 6.1.99  |  Buildroot 2024.02
Rust + LVGL 9.6.1  |  ADB / Wi-Fi / Ethernet / CAN
Pump HMI VmRSS about 5.3 MiB",
            0x1E293B,
        ),
        AppKind::Docs => (
            "Project Docs",
            "Stage 1 / 2 / 3 evidence",
            "docs/vertical-slice-rtu.md
docs/stage2-simulation.md
docs/studio-mvp.md  |  docs/boot-optimization.md",
            0x1D4ED8,
        ),
        AppKind::About => (
            "EasyHMI",
            "AI-Native HMI framework",
            "RK3506 + Linux + Rust + LVGL 9.6.
Device model, IR compiler, deterministic sim,
Studio MVP, MCP toolchain and fast boot.",
            0x0284C7,
        ),
        AppKind::Templates => (
            "Project Templates",
            "templates/pump_rtu",
            "Reusable industrial RTU pump project:
Device, Logic, Scene, Simulation and
12 deterministic scenarios. Copy in Studio.",
            0x0E7490,
        ),
        AppKind::Projects => (
            "Open Projects",
            "examples/pump_rtu  |  projects/pump_demo",
            "Plain JSON files readable by Studio, CLI,
MCP and AI agents.
Compile to generated/ir.json (AOT).",
            0xB45309,
        ),
        AppKind::Tests => (
            "Verification",
            "Rust 16 tests  |  MCP suite 38/38",
            "Core, project replay, protocol reports,
PC/RK3506 conformance, 12/12 board
recording replay and hardware checks.",
            0x15803D,
        ),
        AppKind::Deploy => (
            "Deploy Pipeline",
            "Validate -> Compile IR -> Deploy",
            "Cross-build pump-hmi for armv7,
push via ADB, verify process / log / memory,
then restore the EasyHMI desktop.",
            0xB91C1C,
        ),
        AppKind::BootLog => (
            "Boot Optimizer",
            "Log-driven boot profile",
            "Kernel 0.86s + init/UI 0.33s ~ 1.19s.
Removed blocking services, quiet printk,
UBI fastmap and compact boot assets.",
            0x0F172A,
        ),
        AppKind::Schemas => (
            "Schema Contracts",
            "device-model | logic-model | scene | IR v1",
            "JSON Schema Draft 2020-12 plus simulation
config, recording and report schemas.
Stable contracts between tools and runtimes.",
            0x7E22CE,
        ),
        AppKind::Diagnostics => (
            "Diagnostics & Replay",
            "Fault injection + deterministic replay",
            "Record runtime inputs and events, replay on
PC or from RK3506 capture, diff by JSON path
and measure transition/alarm coverage.",
            0xBE123C,
        ),
        AppKind::PlayStore => (
            "Play Store",
            "App store preview",
            "Discover apps, games and updates.\nDemo content only on this device.",
            0x1A8A5F,
        ),
        AppKind::Email => (
            "Inbox",
            "3 unread messages",
            "Design review  |  10:24\nBuild report  |  09:02\nWeekly digest  |  Mon",
            0x2363B0,
        ),
        AppKind::Contacts => (
            "Contacts",
            "12 contacts",
            "Ada Lovelace  |  Lin Chen  |  Grace Hopper\nWang Wei  |  Liu Yang",
            0x1565C0,
        ),
        AppKind::Phone => (
            "Phone",
            "Dialer",
            "Calling is not enabled in this demo.\nUse the Calculator keypad for touch input tests.",
            0x1A9A4C,
        ),
        AppKind::Messages => (
            "Messages",
            "2 conversations",
            "Lin Chen: Build is green\nEasyHMI Bot: Welcome to the Android-style desktop",
            0x1976D2,
        ),
        AppKind::Chrome => (
            "Chrome",
            "Browser preview",
            "EasyHMI local docs\nfile:///root/README.md",
            0x1A73E8,
        ),
        AppKind::Camera => (
            "Camera",
            "12 MP  |  800x480 viewfinder",
            "Camera preview is simulated.\nOpen Gallery to view the saved snapshots.",
            0x3A4350,
        ),
        AppKind::Gallery => (
            "Gallery",
            "24 photos",
            "Recent: easyhmi-launcher.png\nneon-snake-play.png  |  angry-birds-drag.png",
            0x1A73E8,
        ),
        AppKind::Browser => (
            "Browser",
            "Local start page",
            "http://rk3506.local\nEasyHMI device dashboard and docs",
            0x1565C0,
        ),
        AppKind::Wallet => (
            "Wallet",
            "2 cards",
            "EasyHMI Dev Card  |  **** 3506\nTransit card  |  balance 28.50",
            0x0E8A64,
        ),
        AppKind::Translate => (
            "Translate",
            "English to Spanish",
            "Good morning  ->  Buenos dias\nThank you  ->  Gracias",
            0x1D5FC4,
        ),
        AppKind::Video => (
            "Video Player",
            "TF card 720P playback",
            "Plays H.264/MJPEG videos from /mnt/sdcard/video\nwith FFmpeg software decode + RGA + DRM.",
            0xC62828,
        ),
        AppKind::Radio => (
            "FM Radio",
            "98.6 MHz  |  Stereo",
            "Hefei Traffic Radio\nSignal strength: strong",
            0xD9571C,
        ),
        AppKind::Compass => (
            "Compass",
            "N 32°  |  E 117°",
            "Hefei, Anhui\nCalibration: simulated",
            0xC6342B,
        ),
        AppKind::Fitness => (
            "Fitness",
            "Today's activity",
            "Steps 4,280 / 6,000\nActive time 32 min  |  186 kcal",
            0x0F9D6A,
        ),
        _ => (
            "EasyHMI",
            "Simulated app",
            "This app is simulated on RK3506.",
            0x1A73E8,
        ),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AppRenderState {
    pub cal_year: i32,
    pub cal_month: u32,
    pub cal_selected: u32,
    pub notes_selected: usize,
    pub music_playing: bool,
    pub toggles: [bool; 4],
    pub recording: bool,
    pub recording_secs: u64,
}

impl Default for AppRenderState {
    fn default() -> Self {
        Self {
            cal_year: 2026,
            cal_month: 12,
            cal_selected: 29,
            notes_selected: 0,
            music_playing: false,
            toggles: [true, false, false, true],
            recording: false,
            recording_secs: 0,
        }
    }
}

fn draw_card(buf: &mut [u32], w: i32, h: i32, x: f32, y: f32, rw: f32, rh: f32, rad: f32) {
    fill_round_rect(
        buf,
        w,
        h,
        x + 1.0,
        y + 4.0,
        rw,
        rh,
        rad,
        0x243B53,
        0x243B53,
        24,
    );
    fill_round_rect(buf, w, h, x, y, rw, rh, rad, 0xFFFFFF, 0xFAFCFF, 255);
}

fn draw_app_shell(buf: &mut [u32], dark: bool) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    if dark {
        fill_round_rect(
            buf, w, h, 0.0, 0.0, w as f32, h as f32, 0.0, 0x1D1F24, 0x101216, 255,
        );
        draw_status_icons_themed(buf, w, h, 0xEDF1F6, 0x1B1D22, false);
        fill_round_rect(
            buf, w, h, 0.0, 442.0, w as f32, 38.0, 0.0, 0x0B0D11, 0x0B0D11, 255,
        );
        draw_nav_icons(buf, 0xE9EDF3, 0x0B0D11, 235);
        // App bar back button + visible HOME/desktop button.
        fill_circle(buf, w, h, 40.0, 56.0, 21.0, 0x2B2F37, 255);
        draw_line_thick(buf, w, h, 43.0, 49.0, 36.0, 56.0, 2.8, 0xEEF2F6, 255);
        draw_line_thick(buf, w, h, 36.0, 56.0, 43.0, 63.0, 2.8, 0xEEF2F6, 255);
        fill_round_rect(buf, w, h, 696.0, 36.0, 80.0, 32.0, 16.0, 0x2B2F37, 0x2B2F37, 255);
    } else {
        fill_round_rect(
            buf, w, h, 0.0, 0.0, w as f32, h as f32, 0.0, 0xF7F9FC, 0xECF1F7, 255,
        );
        draw_status_icons_themed(buf, w, h, 0x243440, 0xEEF3F9, false);
        fill_round_rect(
            buf, w, h, 0.0, 442.0, w as f32, 38.0, 0.0, 0xE3EAF2, 0xE3EAF2, 255,
        );
        fill_round_rect(
            buf, w, h, 0.0, 442.0, w as f32, 1.0, 0.0, 0xD2DCE7, 0xD2DCE7, 255,
        );
        draw_nav_icons(buf, 0x1E2B37, 0xE3EAF2, 235);
        // App bar back button + visible HOME/desktop button.
        fill_circle(buf, w, h, 40.0, 56.0, 21.0, 0xE4EBF3, 255);
        draw_line_thick(buf, w, h, 43.0, 49.0, 36.0, 56.0, 2.8, 0x1E2B37, 255);
        draw_line_thick(buf, w, h, 36.0, 56.0, 43.0, 63.0, 2.8, 0x1E2B37, 255);
        fill_round_rect(buf, w, h, 696.0, 36.0, 80.0, 32.0, 16.0, 0xE4EBF3, 0xE4EBF3, 255);
    }
}

fn draw_calendar_content(buf: &mut [u32], year: i32, month: u32, selected: u32) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    draw_card(buf, w, h, 20.0, 96.0, 760.0, 60.0, 22.0);

    // Previous / next month buttons.
    fill_circle(buf, w, h, 48.0, 126.0, 20.0, 0xE7EFF9, 255);
    draw_line_thick(buf, w, h, 51.0, 118.0, 44.0, 126.0, 2.6, 0x2F5E8E, 255);
    draw_line_thick(buf, w, h, 44.0, 126.0, 51.0, 134.0, 2.6, 0x2F5E8E, 255);
    fill_circle(buf, w, h, 752.0, 126.0, 20.0, 0xE7EFF9, 255);
    draw_line_thick(buf, w, h, 749.0, 118.0, 756.0, 126.0, 2.6, 0x2F5E8E, 255);
    draw_line_thick(buf, w, h, 756.0, 126.0, 749.0, 134.0, 2.6, 0x2F5E8E, 255);

    let first = weekday(year, month, 1) as usize;
    let days = days_in_month(year, month) as usize;
    for row in 0..CAL_ROWS {
        for col in 0..7 {
            let idx = row * 7 + col;
            if idx < first || idx >= first + days {
                continue;
            }
            let day = (idx - first + 1) as u32;
            let (x, y, cw, ch) = cal_cell_rect(row, col);
            let is_selected = day == selected;
            let is_today = year == 2026 && month == 12 && day == 29;
            let fx = x as f32 + 3.0;
            let fy = y as f32 + 2.0;
            let fw = cw as f32 - 6.0;
            let fh = ch as f32 - 4.0;
            if is_selected {
                fill_round_rect(buf, w, h, fx, fy, fw, fh, 13.0, 0x1A73E8, 0x1667D4, 255);
            } else {
                fill_round_rect(buf, w, h, fx, fy, fw, fh, 13.0, 0xD8E2EE, 0xD8E2EE, 255);
                let bg = if is_today { 0xE4EFFF } else { 0xFFFFFF };
                fill_round_rect(
                    buf,
                    w,
                    h,
                    fx + 1.0,
                    fy + 1.0,
                    fw - 2.0,
                    fh - 2.0,
                    12.0,
                    bg,
                    bg,
                    255,
                );
            }
        }
    }
}

fn draw_calculator_content(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    // Thin display divider.
    fill_round_rect(
        buf, w, h, 24.0, 184.0, 752.0, 1.0, 0.0, 0x343840, 0x343840, 180,
    );
    for idx in 0..CALC_KEYS.len() {
        let (x, y, kw, kh) = calc_key_rect(idx);
        let (top, bottom, _) = calc_key_style(idx);
        fill_round_rect(
            buf,
            w,
            h,
            x as f32,
            y as f32 + 2.0,
            kw as f32,
            kh as f32,
            21.0,
            0x000000,
            0x000000,
            55,
        );
        fill_round_rect(
            buf, w, h, x as f32, y as f32, kw as f32, kh as f32, 21.0, top, bottom, 255,
        );
    }
}

fn draw_clock_content(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    let (cx, cy) = (220.0f32, 256.0f32);
    fill_circle(buf, w, h, cx + 2.0, cy + 5.0, 112.0, 0x243B53, 24);
    fill_circle(buf, w, h, cx, cy, 112.0, 0xDCE5EF, 255);
    fill_circle(buf, w, h, cx, cy, 109.0, 0xFFFFFF, 255);
    fill_circle(buf, w, h, cx, cy, 89.0, 0xF7FAFD, 255);
    for i in 0..60 {
        let ang = i as f32 * 6.0_f32.to_radians();
        let (s, c) = ang.sin_cos();
        let major = i % 5 == 0;
        let r1 = if major { 88.0 } else { 94.0 };
        let r2 = 100.0;
        draw_line_thick(
            buf,
            w,
            h,
            cx + s * r1,
            cy - c * r1,
            cx + s * r2,
            cy - c * r2,
            if major { 3.2 } else { 1.2 },
            if major { 0x31465A } else { 0xB6C4D2 },
            255,
        );
    }
    // 9:41 -> hour hand 290.5 deg, minute hand 246 deg.
    let draw_hand = |buf: &mut [u32], deg: f32, len: f32, thick: f32, col: u32| {
        let ang = deg.to_radians();
        let (s, c) = ang.sin_cos();
        let tx = cx + s * len;
        let ty = cy - c * len;
        draw_line_thick(buf, w, h, cx, cy, tx, ty, thick, col, 255);
        fill_circle(buf, w, h, tx, ty, thick * 0.5, col, 255);
    };
    draw_hand(buf, 290.5, 52.0, 7.0, 0x1F3346);
    draw_hand(buf, 246.0, 78.0, 4.6, 0x1F3346);
    fill_circle(buf, w, h, cx, cy, 6.2, 0x1A73E8, 255);
    fill_circle(buf, w, h, cx, cy, 2.4, 0xFFFFFF, 255);

    // Digital time card.
    draw_card(buf, w, h, 360.0, 126.0, 420.0, 124.0, 24.0);
    // World clock card.
    draw_card(buf, w, h, 360.0, 266.0, 420.0, 154.0, 24.0);
    for i in 1..3 {
        fill_round_rect(
            buf,
            w,
            h,
            384.0,
            266.0 + 36.0 + i as f32 * 34.0,
            372.0,
            1.0,
            0.0,
            0xE4EBF3,
            0xE4EBF3,
            255,
        );
    }
}

fn draw_weather_content(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    // Hero card.
    fill_round_rect(
        buf, w, h, 22.0, 98.0, 760.0, 182.0, 26.0, 0x243B53, 0x243B53, 26,
    );
    fill_round_rect(
        buf, w, h, 20.0, 94.0, 760.0, 182.0, 26.0, 0x4EA3EC, 0x245FAF, 255,
    );
    fill_circle(buf, w, h, 650.0, 164.0, 54.0, 0xFFFFFF, 18);
    draw_sun(buf, w, h, 678.0, 158.0, 28.0);
    draw_cloud(buf, w, h, 648.0, 190.0, 42.0);

    // Hourly forecast card.
    draw_card(buf, w, h, 20.0, 288.0, 760.0, 78.0, 20.0);
    for i in 1..6 {
        fill_round_rect(
            buf,
            w,
            h,
            20.0 + i as f32 * 126.66,
            324.0,
            1.0,
            30.0,
            0.0,
            0xE3EAF2,
            0xE3EAF2,
            210,
        );
    }

    // Five-day forecast card.
    draw_card(buf, w, h, 20.0, 378.0, 760.0, 54.0, 20.0);
    for i in 1..5 {
        fill_round_rect(
            buf,
            w,
            h,
            20.0 + i as f32 * 152.0,
            391.0,
            1.0,
            28.0,
            0.0,
            0xE3EAF2,
            0xE3EAF2,
            210,
        );
    }
}

fn draw_notes_content(buf: &mut [u32], selected: usize) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    draw_card(buf, w, h, 20.0, 96.0, 280.0, 334.0, 22.0);
    draw_card(buf, w, h, 314.0, 96.0, 466.0, 334.0, 22.0);
    for i in 0..3 {
        let (rx, ry, rw, rh) = note_row_rect(i);
        if i == selected {
            fill_round_rect(
                buf, w, h, rx as f32, ry as f32, rw as f32, rh as f32, 14.0, 0xFFF3D6, 0xFFE7B0,
                255,
            );
            fill_round_rect(
                buf,
                w,
                h,
                rx as f32,
                ry as f32 + 10.0,
                4.0,
                rh as f32 - 20.0,
                2.0,
                0xF9A825,
                0xF9A825,
                255,
            );
        }
        if i < 2 {
            let sy = ry as f32 + rh as f32 + 4.0;
            fill_round_rect(
                buf,
                w,
                h,
                rx as f32 + 8.0,
                sy,
                rw as f32 - 16.0,
                1.0,
                0.0,
                0xE6EDF5,
                0xE6EDF5,
                255,
            );
        }
    }
}

fn draw_music_note(buf: &mut [u32], w: i32, h: i32, cx: f32, cy: f32, u: f32) {
    let c = 0xFFF8FB;
    draw_line_thick(
        buf,
        w,
        h,
        cx + 20.0 * u,
        cy - 34.0 * u,
        cx + 20.0 * u,
        cy + 18.0 * u,
        8.0 * u,
        c,
        255,
    );
    draw_line_thick(
        buf,
        w,
        h,
        cx - 22.0 * u,
        cy - 16.0 * u,
        cx - 22.0 * u,
        cy + 30.0 * u,
        8.0 * u,
        c,
        255,
    );
    draw_line_thick(
        buf,
        w,
        h,
        cx - 22.0 * u,
        cy - 16.0 * u,
        cx + 20.0 * u,
        cy - 26.0 * u,
        10.0 * u,
        c,
        255,
    );
    fill_ellipse(
        buf,
        w,
        h,
        cx - 30.0 * u,
        cy + 32.0 * u,
        14.0 * u,
        10.4 * u,
        c,
        255,
    );
    fill_ellipse(
        buf,
        w,
        h,
        cx + 12.0 * u,
        cy + 18.0 * u,
        14.0 * u,
        10.4 * u,
        c,
        255,
    );
}

fn draw_music_content(buf: &mut [u32], playing: bool) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    // Album art.
    fill_round_rect(
        buf, w, h, 54.0, 120.0, 180.0, 180.0, 28.0, 0x243B53, 0x243B53, 30,
    );
    fill_round_rect(
        buf, w, h, 52.0, 116.0, 180.0, 180.0, 28.0, 0xFF86AE, 0x7B3FC4, 255,
    );
    fill_circle(buf, w, h, 130.0, 190.0, 56.0, 0xFFFFFF, 22);
    draw_music_note(buf, w, h, 142.0, 206.0, 1.28);

    // Progress bar.
    fill_round_rect(
        buf, w, h, 280.0, 224.0, 460.0, 6.0, 3.0, 0xDCE4EE, 0xDCE4EE, 255,
    );
    fill_round_rect(
        buf, w, h, 280.0, 224.0, 196.0, 6.0, 3.0, 0xD81B60, 0xF06292, 255,
    );
    fill_circle(buf, w, h, 476.0, 227.0, 6.0, 0xD81B60, 255);

    // Previous / next buttons.
    fill_circle(buf, w, h, 350.0, 314.0, 24.0, 0xE8EEF6, 255);
    fill_triangle(
        buf,
        w,
        h,
        (358.0, 303.0),
        (358.0, 325.0),
        (341.0, 314.0),
        0x263440,
        255,
    );
    fill_round_rect(
        buf, w, h, 338.0, 303.0, 4.0, 22.0, 2.0, 0x263440, 0x263440, 255,
    );
    fill_circle(buf, w, h, 550.0, 314.0, 24.0, 0xE8EEF6, 255);
    fill_triangle(
        buf,
        w,
        h,
        (542.0, 303.0),
        (542.0, 325.0),
        (559.0, 314.0),
        0x263440,
        255,
    );
    fill_round_rect(
        buf, w, h, 558.0, 303.0, 4.0, 22.0, 2.0, 0x263440, 0x263440, 255,
    );

    // Play / pause button.
    fill_circle(buf, w, h, 450.0, 316.0, 36.0, 0xA0154A, 40);
    fill_circle(buf, w, h, 450.0, 314.0, 36.0, 0xD81B60, 255);
    if playing {
        fill_round_rect(
            buf, w, h, 438.0, 299.0, 8.0, 30.0, 3.0, 0xFFFFFF, 0xFFFFFF, 255,
        );
        fill_round_rect(
            buf, w, h, 454.0, 299.0, 8.0, 30.0, 3.0, 0xFFFFFF, 0xFFFFFF, 255,
        );
    } else {
        fill_triangle(
            buf,
            w,
            h,
            (463.0, 314.0),
            (439.0, 300.0),
            (439.0, 328.0),
            0xFFFFFF,
            255,
        );
    }

    // Up-next card.
    draw_card(buf, w, h, 280.0, 366.0, 480.0, 64.0, 18.0);
}

fn draw_settings_content(buf: &mut [u32], toggles: [bool; 4]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    draw_card(buf, w, h, 20.0, 96.0, 760.0, 94.0, 22.0);
    draw_icon(buf, w, h, 64, 143, 52, AppKind::Settings);
    for i in 0..4 {
        let (rx, ry, rw, rh) = settings_row_rect(i);
        draw_card(buf, w, h, rx as f32, ry as f32, rw as f32, rh as f32, 16.0);
        let on = toggles[i];
        let track = if on { 0x1A73E8 } else { 0xC7D2DF };
        let track2 = if on { 0x1667D4 } else { 0xBCC9D8 };
        fill_round_rect(
            buf,
            w,
            h,
            704.0,
            ry as f32 + 9.0,
            56.0,
            28.0,
            14.0,
            track,
            track2,
            255,
        );
        let kx = if on { 746.0 } else { 718.0 };
        fill_circle(buf, w, h, kx, ry as f32 + 23.0, 11.0, 0xFFFFFF, 255);
    }
}

fn draw_recorder_content(buf: &mut [u32], recording: bool) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    let (cx, cy) = RECORDER_CENTER;
    fill_circle(buf, w, h, cx as f32, cy as f32, 76.0, 0xE53935, 18);
    fill_circle(buf, w, h, cx as f32, cy as f32, 62.0, 0xFFE4E1, 255);
    if recording {
        fill_round_rect(
            buf,
            w,
            h,
            cx as f32 - 22.0,
            cy as f32 - 22.0,
            44.0,
            44.0,
            10.0,
            0xD93025,
            0xB3261E,
            255,
        );
    } else {
        fill_circle(buf, w, h, cx as f32, cy as f32, 44.0, 0xE53935, 255);
    }
}

fn draw_files_content(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    draw_card(buf, w, h, 20.0, 96.0, 760.0, 68.0, 22.0);
    fill_round_rect(
        buf, w, h, 40.0, 138.0, 720.0, 8.0, 4.0, 0xDDE6F0, 0xDDE6F0, 255,
    );
    fill_round_rect(
        buf, w, h, 40.0, 138.0, 258.0, 8.0, 4.0, 0x4C9AFF, 0x1A73E8, 255,
    );
    draw_card(buf, w, h, 20.0, 176.0, 760.0, 254.0, 22.0);
    let tiles = [
        (0x4C9AFFu32, 0x1A73E8u32),
        (0x3DD6A3, 0x0E9F6E),
        (0xFFB74D, 0xF57C00),
        (0xF48FB1, 0xD81B60),
        (0xB39DDB, 0x7E57C2),
    ];
    let names = ["Documents", "Downloads", "Pictures", "Music", "recordings"];
    for i in 0..5 {
        let ry = 190.0 + i as f32 * 46.0;
        let (top, bottom) = tiles[i];
        fill_round_rect(
            buf,
            w,
            h,
            38.0,
            ry + 4.0,
            32.0,
            32.0,
            10.0,
            top,
            bottom,
            255,
        );
        // Folder glyph.
        fill_round_rect(
            buf,
            w,
            h,
            45.0,
            ry + 12.0,
            10.0,
            5.0,
            2.0,
            0xFFFFFF,
            0xFFFFFF,
            235,
        );
        fill_round_rect(
            buf,
            w,
            h,
            44.0,
            ry + 15.0,
            20.0,
            13.0,
            4.0,
            0xFFFFFF,
            0xF2F8FF,
            240,
        );
        let _ = names[i];
        if i < 4 {
            fill_round_rect(
                buf,
                w,
                h,
                82.0,
                ry + 44.0,
                680.0,
                1.0,
                0.0,
                0xE6EDF5,
                0xE6EDF5,
                255,
            );
        }
    }
}

fn draw_maps_content(buf: &mut [u32]) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    fill_round_rect(
        buf, w, h, 0.0, 84.0, 800.0, 358.0, 0.0, 0xEAF3E7, 0xE3EEE0, 255,
    );
    // City blocks.
    let blocks = [
        (34.0f32, 110.0f32, 120.0f32, 70.0f32, 0xD8E8D2u32),
        (180.0, 96.0, 90.0, 54.0, 0xF1E7D6),
        (300.0, 120.0, 120.0, 82.0, 0xD8E8D2),
        (470.0, 102.0, 110.0, 62.0, 0xEFE5D4),
        (620.0, 120.0, 130.0, 76.0, 0xD5E6CF),
        (70.0, 230.0, 110.0, 78.0, 0xEFE5D4),
        (250.0, 250.0, 130.0, 68.0, 0xD8E8D2),
        (430.0, 220.0, 100.0, 56.0, 0xF0E6D5),
        (600.0, 232.0, 140.0, 68.0, 0xD7E7D1),
        (40.0, 330.0, 100.0, 50.0, 0xD8E8D2),
        (480.0, 316.0, 120.0, 44.0, 0xD5E6CF),
        (650.0, 322.0, 110.0, 48.0, 0xEFE5D4),
    ];
    for (x, y, rw, rh, col) in blocks {
        fill_round_rect(buf, w, h, x, y, rw, rh, 10.0, col, col, 255);
    }
    // River.
    let river = [
        (530.0f32, 84.0f32),
        (565.0, 150.0),
        (545.0, 215.0),
        (590.0, 282.0),
        (565.0, 350.0),
        (600.0, 442.0),
    ];
    for pair in river.windows(2) {
        draw_line_thick(
            buf, w, h, pair[0].0, pair[0].1, pair[1].0, pair[1].1, 22.0, 0xA9D6F5, 240,
        );
    }
    // Park patches.
    fill_ellipse(buf, w, h, 210.0, 350.0, 60.0, 28.0, 0xBFE0B4, 220);
    fill_ellipse(buf, w, h, 700.0, 170.0, 48.0, 26.0, 0xBFE0B4, 210);
    // Roads.
    let roads = [
        (0.0f32, 206.0f32, 800.0f32, 206.0f32),
        (0.0, 300.0, 800.0, 300.0),
        (230.0, 84.0, 230.0, 442.0),
        (420.0, 84.0, 420.0, 442.0),
        (660.0, 84.0, 660.0, 442.0),
    ];
    for (x1, y1, x2, y2) in roads {
        draw_line_thick(buf, w, h, x1, y1, x2, y2, 13.0, 0xC8D3DD, 255);
        draw_line_thick(buf, w, h, x1, y1, x2, y2, 9.0, 0xFFFFFF, 255);
    }
    // Diagonal avenue.
    draw_line_thick(buf, w, h, 230.0, 300.0, 420.0, 206.0, 12.0, 0xC8D3DD, 255);
    draw_line_thick(buf, w, h, 230.0, 300.0, 420.0, 206.0, 8.0, 0xFFFFFF, 255);
    // Pin with pulse.
    fill_circle(buf, w, h, 400.0, 232.0, 34.0, 0xE53935, 35);
    fill_circle(buf, w, h, 400.0, 232.0, 20.0, 0xE53935, 255);
    fill_triangle(
        buf,
        w,
        h,
        (389.0, 244.0),
        (411.0, 244.0),
        (400.0, 268.0),
        0xE53935,
        255,
    );
    fill_circle(buf, w, h, 400.0, 232.0, 7.5, 0xFFFFFF, 255);
    // Top location chip and bottom place card.
    draw_card(buf, w, h, 20.0, 98.0, 300.0, 42.0, 21.0);
    draw_card(buf, w, h, 20.0, 350.0, 760.0, 82.0, 22.0);
    fill_round_rect(
        buf, w, h, 660.0, 370.0, 96.0, 38.0, 19.0, 0x4C9AFF, 0x1A73E8, 255,
    );
}

fn draw_generic_content(buf: &mut [u32], kind: AppKind) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    let (_title, _subtitle, _desc, accent) = generic_app_text(kind);
    fill_circle(buf, w, h, 401.0, 192.0, 76.0, 0x243B53, 22);
    fill_circle(buf, w, h, 400.0, 188.0, 76.0, 0xFFFFFF, 255);
    draw_icon(buf, w, h, 400, 188, 104, kind);
    // Accent pill behind the "simulated app" label.
    let tint = rgb(
        (c_r(accent) as u32 + 255 * 5) / 6,
        (c_g(accent) as u32 + 255 * 5) / 6,
        (c_b(accent) as u32 + 255 * 5) / 6,
    );
    fill_round_rect(buf, w, h, 280.0, 386.0, 240.0, 32.0, 16.0, tint, tint, 255);
}

pub const VIDEO_LIST_PER_PAGE: usize = 5;
pub const VIDEO_LIST_PREV_RECT: (i32, i32, i32, i32) = (24, 418, 76, 20);
pub const VIDEO_LIST_NEXT_RECT: (i32, i32, i32, i32) = (700, 418, 76, 20);

pub fn video_list_row_rect(slot: usize) -> (i32, i32, i32, i32) {
    (24, 126 + slot as i32 * 56, 752, 52)
}

/// Light Material-style TF-card video browser. Labels are layered by LVGL.
pub fn render_video_list(buf: &mut [u32], total: usize, page: usize) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    draw_app_shell(buf, false);
    draw_card(buf, w, h, 20.0, 120.0, 760.0, 294.0, 22.0);

    let start = page * VIDEO_LIST_PER_PAGE;
    let count = total.saturating_sub(start).min(VIDEO_LIST_PER_PAGE);
    if count == 0 {
        fill_circle(buf, w, h, 401.0, 226.0, 62.0, 0x243B53, 20);
        fill_circle(buf, w, h, 400.0, 222.0, 62.0, 0xFFFFFF, 255);
        draw_icon(buf, w, h, 400, 222, 92, AppKind::Video);
    } else {
        for slot in 0..count {
            let (rx, ry, rw, _rh) = video_list_row_rect(slot);
            draw_icon(buf, w, h, rx + 30, ry + 26, 38, AppKind::Video);
            // Right chevron.
            draw_line_thick(
                buf,
                w,
                h,
                rx as f32 + rw as f32 - 30.0,
                ry as f32 + 20.0,
                rx as f32 + rw as f32 - 24.0,
                ry as f32 + 26.0,
                2.4,
                0x8494A4,
                255,
            );
            draw_line_thick(
                buf,
                w,
                h,
                rx as f32 + rw as f32 - 24.0,
                ry as f32 + 26.0,
                rx as f32 + rw as f32 - 30.0,
                ry as f32 + 32.0,
                2.4,
                0x8494A4,
                255,
            );
            if slot + 1 < count {
                fill_round_rect(
                    buf,
                    w,
                    h,
                    rx as f32 + 64.0,
                    ry as f32 + 55.0,
                    rw as f32 - 88.0,
                    1.0,
                    0.0,
                    0xE6EDF5,
                    0xE6EDF5,
                    255,
                );
            }
        }
    }

    if total > VIDEO_LIST_PER_PAGE {
        for (x, y, rw, rh) in [VIDEO_LIST_PREV_RECT, VIDEO_LIST_NEXT_RECT] {
            fill_round_rect(
                buf, w, h, x as f32, y as f32, rw as f32, rh as f32, 10.0, 0xE3EAF2, 0xDCE5EF, 255,
            );
        }
    }
}

pub fn render_app(buf: &mut [u32], kind: AppKind, st: &AppRenderState) {
    let w = SCREEN_W;
    let h = SCREEN_H;
    let dark = is_dark_app(kind);
    draw_app_shell(buf, dark);
    match kind {
        AppKind::Calendar => draw_calendar_content(buf, st.cal_year, st.cal_month, st.cal_selected),
        AppKind::Calculator => draw_calculator_content(buf),
        AppKind::Clock => draw_clock_content(buf),
        AppKind::Weather => draw_weather_content(buf),
        AppKind::Notes => draw_notes_content(buf, st.notes_selected),
        AppKind::Music => draw_music_content(buf, st.music_playing),
        AppKind::Settings => draw_settings_content(buf, st.toggles),
        AppKind::Recorder => draw_recorder_content(buf, st.recording),
        AppKind::Files => draw_files_content(buf),
        AppKind::Maps => draw_maps_content(buf),
        _ => draw_generic_content(buf, kind),
    }
    let _ = (w, h);
}
