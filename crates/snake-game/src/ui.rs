//! LVGL widget layout, canvas attachment, and touch event bridging.

use crate::render::{BOARD_H, BOARD_W};
use core::ffi::c_void;
use rs_lvgl::sys;
use snake_core::{Direction, Game, Phase};
use std::cell::{Cell, RefCell};
use std::ffi::CString;

// 布局：12 + 棋盘面板 620 + 间距 12 + 侧栏 144 + 右边距 12 = 800
// 画布四周留白 10px（面板宽高 = 600+20=620，408+20=428），
// 使所有网格（包括四角格）都完整落在圆角边框内部，不会被圆角或画布边缘裁切。
const BOARD_X: i32 = 12;
const BOARD_Y: i32 = 26;
const BOARD_PAD: i32 = 10;
const BOARD_PANEL_W: i32 = BOARD_W + BOARD_PAD * 2;
const BOARD_PANEL_H: i32 = BOARD_H + BOARD_PAD * 2;

const SIDEBAR_X: i32 = 644;
const SIDEBAR_Y: i32 = 26;
const SIDEBAR_W: i32 = 144;
const SIDEBAR_H: i32 = 428;

const ACT_UP: usize = 1;
const ACT_DOWN: usize = 2;
const ACT_LEFT: usize = 3;
const ACT_RIGHT: usize = 4;
const ACT_PRIMARY: usize = 5;
const ACT_HOME: usize = 6;

#[derive(Clone, Copy, Debug)]
pub enum UiEvent {
    Direction(Direction),
    PrimaryAction,
    Home,
}

thread_local! {
    static EVENTS: RefCell<Vec<UiEvent>> = const { RefCell::new(Vec::new()) };
    static PRESS_POS: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static SWIPE_FIRED: Cell<bool> = const { Cell::new(false) };
}

pub fn take_events() -> Vec<UiEvent> {
    EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut()))
}

fn push_event(ev: UiEvent) {
    EVENTS.with(|e| e.borrow_mut().push(ev));
}

fn color(hex: u32) -> sys::lv_color_t {
    unsafe { sys::lv_color_hex(hex) }
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| CString::new("").unwrap())
}

unsafe fn set_bg_grad(
    obj: *mut sys::lv_obj_t,
    top: u32,
    bottom: u32,
    radius: i32,
    border: u32,
    border_w: i32,
    shadow: u32,
    shadow_w: i32,
    shadow_opa: u8,
) {
    unsafe {
        sys::lv_obj_set_style_bg_opa(obj, 255, 0);
        sys::lv_obj_set_style_bg_color(obj, color(top), 0);
        sys::lv_obj_set_style_bg_grad_color(obj, color(bottom), 0);
        sys::lv_obj_set_style_bg_grad_dir(obj, sys::lv_grad_dir_t_LV_GRAD_DIR_VER, 0);
        sys::lv_obj_set_style_radius(obj, radius, 0);
        sys::lv_obj_set_style_border_color(obj, color(border), 0);
        sys::lv_obj_set_style_border_width(obj, border_w, 0);
        sys::lv_obj_set_style_border_opa(obj, 220, 0);
        sys::lv_obj_set_style_shadow_color(obj, color(shadow), 0);
        sys::lv_obj_set_style_shadow_width(obj, shadow_w, 0);
        sys::lv_obj_set_style_shadow_opa(obj, shadow_opa, 0);
        sys::lv_obj_set_style_shadow_offset_y(obj, 2, 0);
        sys::lv_obj_set_style_clip_corner(obj, true, 0);
        sys::lv_obj_set_style_pad_all(obj, 0, 0);
    }
}

unsafe fn make_panel(
    parent: *mut sys::lv_obj_t,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    top: u32,
    bottom: u32,
    radius: i32,
    border: u32,
    border_w: i32,
    shadow: u32,
    shadow_w: i32,
    shadow_opa: u8,
) -> *mut sys::lv_obj_t {
    unsafe {
        let obj = sys::lv_obj_create(parent);
        sys::lv_obj_remove_style_all(obj);
        sys::lv_obj_set_pos(obj, x, y);
        sys::lv_obj_set_size(obj, w, h);
        sys::lv_obj_set_scrollable(obj, false);
        set_bg_grad(
            obj, top, bottom, radius, border, border_w, shadow, shadow_w, shadow_opa,
        );
        obj
    }
}

unsafe fn make_label(
    parent: *mut sys::lv_obj_t,
    text: &str,
    font: *const sys::lv_font_t,
    text_color: u32,
    align: sys::lv_align_t,
    x_ofs: i32,
    y_ofs: i32,
) -> *mut sys::lv_obj_t {
    unsafe {
        let label = sys::lv_label_create(parent);
        let c = cstr(text);
        sys::lv_label_set_text(label, c.as_ptr());
        sys::lv_obj_set_style_text_font(label, font, 0);
        sys::lv_obj_set_style_text_color(label, color(text_color), 0);
        sys::lv_obj_set_style_text_align(label, sys::lv_text_align_t_LV_TEXT_ALIGN_CENTER, 0);
        sys::lv_obj_align(label, align, x_ofs, y_ofs);
        label
    }
}

unsafe fn set_label_text(label: *mut sys::lv_obj_t, text: &str) {
    unsafe {
        let c = cstr(text);
        sys::lv_label_set_text(label, c.as_ptr());
    }
}

unsafe fn make_dpad_button(
    parent: *mut sys::lv_obj_t,
    x: i32,
    y: i32,
    symbol: &str,
    action: usize,
) -> (*mut sys::lv_obj_t, *mut sys::lv_obj_t) {
    unsafe {
        let btn = sys::lv_obj_create(parent);
        sys::lv_obj_remove_style_all(btn);
        sys::lv_obj_set_pos(btn, x, y);
        sys::lv_obj_set_size(btn, 40, 40);
        sys::lv_obj_set_scrollable(btn, false);
        sys::lv_obj_set_clickable(btn, true);
        set_bg_grad(
            btn,
            0x1D4964,
            0x0A1D2E,
            11,
            0x37D8FF,
            2,
            0x00B7FF,
            12,
            100,
        );
        sys::lv_obj_set_style_bg_color(
            btn,
            color(0x2A7DA8),
            sys::lv_state_t_LV_STATE_PRESSED as u32,
        );
        sys::lv_obj_set_style_bg_grad_color(
            btn,
            color(0x125A7A),
            sys::lv_state_t_LV_STATE_PRESSED as u32,
        );
        let label = make_label(
            btn,
            symbol,
            &sys::lv_font_montserrat_20,
            0xE8FBFF,
            sys::lv_align_t_LV_ALIGN_CENTER,
            0,
            0,
        );
        sys::lv_obj_add_event_cb(
            btn,
            Some(action_cb),
            sys::lv_event_code_t_LV_EVENT_CLICKED,
            action as *mut c_void,
        );
        (btn, label)
    }
}

unsafe extern "C" fn action_cb(ev: *mut sys::lv_event_t) {
    let action = unsafe { sys::lv_event_get_user_data(ev) as usize };
    match action {
        ACT_UP => push_event(UiEvent::Direction(Direction::Up)),
        ACT_DOWN => push_event(UiEvent::Direction(Direction::Down)),
        ACT_LEFT => push_event(UiEvent::Direction(Direction::Left)),
        ACT_RIGHT => push_event(UiEvent::Direction(Direction::Right)),
        ACT_PRIMARY => push_event(UiEvent::PrimaryAction),
        ACT_HOME => push_event(UiEvent::Home),
        _ => {}
    }
}

unsafe extern "C" fn overlay_cb(ev: *mut sys::lv_event_t) {
    let code = unsafe { sys::lv_event_get_code(ev) };
    if code == sys::lv_event_code_t_LV_EVENT_CLICKED {
        push_event(UiEvent::PrimaryAction);
    }
}

unsafe fn active_point() -> Option<(i32, i32)> {
    unsafe {
        let indev = sys::lv_indev_active();
        if indev.is_null() {
            return None;
        }
        let mut pt = sys::lv_point_t { x: 0, y: 0 };
        sys::lv_indev_get_point(indev, &mut pt);
        Some((pt.x, pt.y))
    }
}

unsafe extern "C" fn board_touch_cb(ev: *mut sys::lv_event_t) {
    let code = unsafe { sys::lv_event_get_code(ev) };
    if code == sys::lv_event_code_t_LV_EVENT_PRESSED {
        if let Some(pos) = unsafe { active_point() } {
            PRESS_POS.with(|p| p.set(pos));
            SWIPE_FIRED.with(|f| f.set(false));
        }
        return;
    }
    if code == sys::lv_event_code_t_LV_EVENT_PRESSING
        || code == sys::lv_event_code_t_LV_EVENT_RELEASED
    {
        if SWIPE_FIRED.with(|f| f.get()) {
            return;
        }
        let Some((x, y)) = (unsafe { active_point() }) else {
            return;
        };
        let (sx, sy) = PRESS_POS.with(|p| p.get());
        let dx = x - sx;
        let dy = y - sy;
        let threshold = 26;
        if dx.abs().max(dy.abs()) < threshold {
            return;
        }
        SWIPE_FIRED.with(|f| f.set(true));
        let dir = if dx.abs() > dy.abs() {
            if dx > 0 {
                Direction::Right
            } else {
                Direction::Left
            }
        } else if dy > 0 {
            Direction::Down
        } else {
            Direction::Up
        };
        push_event(UiEvent::Direction(dir));
    }
}

pub struct Ui {
    canvas: *mut sys::lv_obj_t,
    canvas_buf: Box<[u32]>,
    score_label: *mut sys::lv_obj_t,
    best_label: *mut sys::lv_obj_t,
    level_label: *mut sys::lv_obj_t,
    overlay: *mut sys::lv_obj_t,
    overlay_title: *mut sys::lv_obj_t,
    overlay_sub: *mut sys::lv_obj_t,
    overlay_prompt: *mut sys::lv_obj_t,
    center_label: *mut sys::lv_obj_t,
    last_score: u32,
    last_best: u32,
    last_level: u32,
    last_phase: Option<Phase>,
    last_center_phase: Option<Phase>,
}

impl Ui {
    pub unsafe fn new(scr: *mut sys::lv_obj_t) -> Self {
        unsafe {
            // Screen background gradient
            sys::lv_obj_set_style_bg_opa(scr, 255, 0);
            sys::lv_obj_set_style_bg_color(scr, color(0x0A1024), 0);
            sys::lv_obj_set_style_bg_grad_color(scr, color(0x03050C), 0);
            sys::lv_obj_set_style_bg_grad_dir(scr, sys::lv_grad_dir_t_LV_GRAD_DIR_VER, 0);
            sys::lv_obj_set_scrollable(scr, false);

            // Board container
            let board = make_panel(
                scr,
                BOARD_X,
                BOARD_Y,
                BOARD_PANEL_W,
                BOARD_PANEL_H,
                0x0D1729,
                0x050811,
                20,
                0x23CDEB,
                2,
                0x00B8FF,
                22,
                110,
            );

            let mut canvas_buf = vec![0u32; (BOARD_W * BOARD_H) as usize];
            let canvas = sys::lv_canvas_create(board);
            sys::lv_obj_remove_style_all(canvas);
            sys::lv_obj_set_pos(canvas, BOARD_PAD, BOARD_PAD);
            sys::lv_obj_set_size(canvas, BOARD_W, BOARD_H);
            sys::lv_obj_set_clickable(canvas, false);
            sys::lv_obj_set_scrollable(canvas, false);
            sys::lv_canvas_set_buffer(
                canvas,
                canvas_buf.as_mut_ptr() as *mut c_void,
                BOARD_W,
                BOARD_H,
                sys::lv_color_format_t_LV_COLOR_FORMAT_XRGB8888,
            );

            // Transparent touch layer above the canvas for swipe detection
            let touch = sys::lv_obj_create(board);
            sys::lv_obj_remove_style_all(touch);
            sys::lv_obj_set_pos(touch, BOARD_PAD, BOARD_PAD);
            sys::lv_obj_set_size(touch, BOARD_W, BOARD_H);
            sys::lv_obj_set_scrollable(touch, false);
            sys::lv_obj_set_clickable(touch, true);
            sys::lv_obj_set_style_bg_opa(touch, 0, 0);
            sys::lv_obj_set_style_border_width(touch, 0, 0);
            sys::lv_obj_add_event_cb(
                touch,
                Some(board_touch_cb),
                sys::lv_event_code_t_LV_EVENT_PRESSED,
                std::ptr::null_mut(),
            );
            sys::lv_obj_add_event_cb(
                touch,
                Some(board_touch_cb),
                sys::lv_event_code_t_LV_EVENT_PRESSING,
                std::ptr::null_mut(),
            );
            sys::lv_obj_add_event_cb(
                touch,
                Some(board_touch_cb),
                sys::lv_event_code_t_LV_EVENT_RELEASED,
                std::ptr::null_mut(),
            );

            // Start / pause / game-over overlay
            let overlay = make_panel(
                board,
                BOARD_PAD,
                BOARD_PAD,
                BOARD_W,
                BOARD_H,
                0x050B16,
                0x03060D,
                16,
                0x2AD9F5,
                1,
                0x000000,
                0,
                0,
            );
            sys::lv_obj_set_style_bg_opa(overlay, 214, 0);
            sys::lv_obj_set_clickable(overlay, true);
            let overlay_title = make_label(
                overlay,
                "NEON SNAKE",
                &sys::lv_font_montserrat_48,
                0x7DF9FF,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                102,
            );
            let overlay_sub = make_label(
                overlay,
                "SWIPE OR D-PAD TO STEER",
                &sys::lv_font_montserrat_16,
                0xB7D9EA,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                182,
            );
            let overlay_prompt = make_label(
                overlay,
                "TAP TO START",
                &sys::lv_font_montserrat_24,
                0xFFD166,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                296,
            );
            sys::lv_obj_add_event_cb(
                overlay,
                Some(overlay_cb),
                sys::lv_event_code_t_LV_EVENT_CLICKED,
                std::ptr::null_mut(),
            );

            // Sidebar panel
            let side = make_panel(
                scr,
                SIDEBAR_X,
                SIDEBAR_Y,
                SIDEBAR_W,
                SIDEBAR_H,
                0x16263C,
                0x080D18,
                20,
                0x2B546F,
                1,
                0x000000,
                16,
                120,
            );

            make_label(
                side,
                "NEON",
                &sys::lv_font_montserrat_20,
                0x7DF9FF,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                4,
            );
            let snake_title = make_label(
                side,
                "SNAKE",
                &sys::lv_font_montserrat_24,
                0xF4FBFF,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                22,
            );
            sys::lv_obj_set_style_text_letter_space(snake_title, 1, 0);

            // divider
            let div = sys::lv_obj_create(side);
            sys::lv_obj_remove_style_all(div);
            sys::lv_obj_set_pos(div, 18, 58);
            sys::lv_obj_set_size(div, 108, 2);
            sys::lv_obj_set_style_bg_opa(div, 180, 0);
            sys::lv_obj_set_style_bg_color(div, color(0x2AD9F5), 0);
            sys::lv_obj_set_style_radius(div, 1, 0);

            make_label(
                side,
                "SCORE",
                &sys::lv_font_montserrat_12,
                0x6E93B3,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                66,
            );
            let score_label = make_label(
                side,
                "0",
                &sys::lv_font_montserrat_40,
                0xF4FBFF,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                80,
            );
            make_label(
                side,
                "BEST",
                &sys::lv_font_montserrat_12,
                0x6E93B3,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                128,
            );
            let best_label = make_label(
                side,
                "0",
                &sys::lv_font_montserrat_20,
                0x7DF9FF,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                142,
            );
            make_label(
                side,
                "SPEED",
                &sys::lv_font_montserrat_12,
                0x6E93B3,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                178,
            );
            let level_label = make_label(
                side,
                "LV 1",
                &sys::lv_font_montserrat_20,
                0xFFD166,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                192,
            );

            // D-pad: 3x3 grid, each button 40x40, gap 6, starts y=272
            let bx0 = 6;
            let by0 = 224;
            let step = 45;
            make_dpad_button(
                side,
                bx0 + step,
                by0,
                "\u{F077}",
                ACT_UP,
            );
            make_dpad_button(
                side,
                bx0,
                by0 + step,
                "\u{F053}",
                ACT_LEFT,
            );
            let (_center_btn, center_label) = make_dpad_button(
                side,
                bx0 + step,
                by0 + step,
                "\u{F04C}",
                ACT_PRIMARY,
            );
            make_dpad_button(
                side,
                bx0 + step * 2,
                by0 + step,
                "\u{F054}",
                ACT_RIGHT,
            );
            make_dpad_button(
                side,
                bx0 + step,
                by0 + step * 2,
                "\u{F078}",
                ACT_DOWN,
            );

            // MENU button at bottom of sidebar: exit game back to launcher panel.
            let home = sys::lv_obj_create(side);
            sys::lv_obj_remove_style_all(home);
            sys::lv_obj_set_pos(home, 16, 362);
            sys::lv_obj_set_size(home, 112, 44);
            sys::lv_obj_set_scrollable(home, false);
            sys::lv_obj_set_clickable(home, true);
            set_bg_grad(home, 0x4A1D24, 0x2A0D12, 12, 0xFF8A6A, 1, 0x000000, 0, 0);
            sys::lv_obj_set_style_bg_color(home, color(0x6A2A32), sys::lv_state_t_LV_STATE_PRESSED as u32);
            sys::lv_obj_set_style_bg_grad_color(home, color(0x3A121A), sys::lv_state_t_LV_STATE_PRESSED as u32);
            make_label(
                home,
                "MENU",
                &sys::lv_font_montserrat_16,
                0xFFE8D8,
                sys::lv_align_t_LV_ALIGN_CENTER,
                0,
                0,
            );
            sys::lv_obj_add_event_cb(
                home,
                Some(action_cb),
                sys::lv_event_code_t_LV_EVENT_CLICKED,
                ACT_HOME as *mut c_void,
            );

            Self {
                canvas,
                canvas_buf: canvas_buf.into_boxed_slice(),
                score_label,
                best_label,
                level_label,
                overlay,
                overlay_title,
                overlay_sub,
                overlay_prompt,
                center_label,
                last_score: u32::MAX,
                last_best: u32::MAX,
                last_level: u32::MAX,
                last_phase: None,
                last_center_phase: None,
            }
        }
    }

    pub fn buffer_mut(&mut self) -> &mut [u32] {
        &mut self.canvas_buf
    }

    pub fn invalidate_canvas(&self) {
        unsafe {
            sys::lv_obj_invalidate(self.canvas);
        }
    }

    pub fn refresh(&mut self, game: &Game) {
        unsafe {
            if game.score != self.last_score {
                self.last_score = game.score;
                set_label_text(self.score_label, &game.score.to_string());
            }
            if game.best != self.last_best {
                self.last_best = game.best;
                set_label_text(self.best_label, &game.best.to_string());
            }
            if game.level != self.last_level {
                self.last_level = game.level;
                set_label_text(self.level_label, &format!("LV {}", game.level));
            }
            if self.last_phase != Some(game.phase) {
                self.last_phase = Some(game.phase);
                match game.phase {
                    Phase::Ready => {
                        sys::lv_obj_set_hidden(self.overlay, false);
                        set_label_text(self.overlay_title, "NEON SNAKE");
                        sys::lv_obj_set_style_text_color(
                            self.overlay_title,
                            color(0x7DF9FF),
                            0,
                        );
                        set_label_text(self.overlay_sub, "SWIPE OR D-PAD TO STEER");
                        set_label_text(self.overlay_prompt, "TAP TO START");
                    }
                    Phase::Playing => {
                        sys::lv_obj_set_hidden(self.overlay, true);
                    }
                    Phase::Paused => {
                        sys::lv_obj_set_hidden(self.overlay, false);
                        set_label_text(self.overlay_title, "PAUSED");
                        sys::lv_obj_set_style_text_color(
                            self.overlay_title,
                            color(0xFFD166),
                            0,
                        );
                        set_label_text(
                            self.overlay_sub,
                            &format!("SCORE {}   LEVEL {}", game.score, game.level),
                        );
                        set_label_text(self.overlay_prompt, "TAP TO RESUME");
                    }
                    Phase::GameOver => {
                        sys::lv_obj_set_hidden(self.overlay, false);
                        set_label_text(self.overlay_title, "GAME OVER");
                        sys::lv_obj_set_style_text_color(
                            self.overlay_title,
                            color(0xFF5A5A),
                            0,
                        );
                        set_label_text(
                            self.overlay_sub,
                            &format!("SCORE {}   BEST {}", game.score, game.best),
                        );
                        set_label_text(self.overlay_prompt, "TAP TO RESTART");
                    }
                }
            }
            if self.last_center_phase != Some(game.phase) {
                self.last_center_phase = Some(game.phase);
                let icon = match game.phase {
                    Phase::Playing => "\u{F04C}", // pause
                    Phase::Paused => "\u{F04B}",  // play
                    Phase::GameOver => "\u{F021}", // refresh
                    Phase::Ready => "\u{F04B}",   // play
                };
                set_label_text(self.center_label, icon);
            }
        }
    }
}
