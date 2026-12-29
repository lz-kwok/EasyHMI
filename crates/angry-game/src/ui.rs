//! LVGL 9.6 widget layout, canvas attachment and touch/button event bridge for ANGRY BIRDS.

use crate::render::{BOARD_H, BOARD_W};
use core::ffi::c_void;
use angry_core::{AngryGame, Phase};
use rs_lvgl::sys;
use std::cell::RefCell;
use std::ffi::CString;

const BOARD_X: i32 = 12;
const BOARD_Y: i32 = 26;
const BOARD_PAD: i32 = 10;
const BOARD_PANEL_W: i32 = BOARD_W + BOARD_PAD * 2;
const BOARD_PANEL_H: i32 = BOARD_H + BOARD_PAD * 2;

const SIDEBAR_X: i32 = 644;
const SIDEBAR_Y: i32 = 26;
const SIDEBAR_W: i32 = 144;
const SIDEBAR_H: i32 = 428;

const ACT_RESTART: usize = 1;
const ACT_PRIMARY: usize = 2;
const ACT_HOME: usize = 3;

#[derive(Clone, Copy, Debug)]
pub enum UiEvent {
    PointerDown(f32, f32),
    PointerMove(f32, f32),
    PointerUp(f32, f32),
    Restart,
    PrimaryAction,
    Home,
}

thread_local! {
    static EVENTS: RefCell<Vec<UiEvent>> = const { RefCell::new(Vec::new()) };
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

#[allow(clippy::too_many_arguments)]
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
        set_bg_grad(obj, top, bottom, radius, border, border_w, shadow, shadow_w, shadow_opa);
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

unsafe extern "C" fn action_cb(ev: *mut sys::lv_event_t) {
    let action = unsafe { sys::lv_event_get_user_data(ev) as usize };
    match action {
        ACT_RESTART => push_event(UiEvent::Restart),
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

unsafe fn active_local_point() -> Option<(f32, f32)> {
    unsafe {
        let indev = sys::lv_indev_active();
        if indev.is_null() {
            return None;
        }
        let mut pt = sys::lv_point_t { x: 0, y: 0 };
        sys::lv_indev_get_point(indev, &mut pt);
        let ox = (BOARD_X + BOARD_PAD) as f32;
        let oy = (BOARD_Y + BOARD_PAD) as f32;
        Some((pt.x as f32 - ox, pt.y as f32 - oy))
    }
}

unsafe extern "C" fn board_touch_cb(ev: *mut sys::lv_event_t) {
    let code = unsafe { sys::lv_event_get_code(ev) };
    let Some((x, y)) = (unsafe { active_local_point() }) else {
        return;
    };
    if code == sys::lv_event_code_t_LV_EVENT_PRESSED {
        push_event(UiEvent::PointerDown(x, y));
    } else if code == sys::lv_event_code_t_LV_EVENT_PRESSING {
        push_event(UiEvent::PointerMove(x, y));
    } else if code == sys::lv_event_code_t_LV_EVENT_RELEASED {
        push_event(UiEvent::PointerUp(x, y));
    }
}

pub struct Ui {
    canvas: *mut sys::lv_obj_t,
    canvas_buf: Box<[u32]>,
    score_label: *mut sys::lv_obj_t,
    birds_label: *mut sys::lv_obj_t,
    level_label: *mut sys::lv_obj_t,
    overlay: *mut sys::lv_obj_t,
    overlay_title: *mut sys::lv_obj_t,
    overlay_sub: *mut sys::lv_obj_t,
    overlay_prompt: *mut sys::lv_obj_t,
    last_score: u32,
    last_birds: u32,
    last_level: usize,
    last_phase: Option<Phase>,
}

impl Ui {
    pub unsafe fn new(scr: *mut sys::lv_obj_t) -> Self {
        unsafe {
            // Screen background gradient (deep midnight blue).
            sys::lv_obj_set_style_bg_opa(scr, 255, 0);
            sys::lv_obj_set_style_bg_color(scr, color(0x101A30), 0);
            sys::lv_obj_set_style_bg_grad_color(scr, color(0x04060D), 0);
            sys::lv_obj_set_style_bg_grad_dir(scr, sys::lv_grad_dir_t_LV_GRAD_DIR_VER, 0);
            sys::lv_obj_set_scrollable(scr, false);

            // Playfield panel (frame around the 600x408 sky/backyard canvas with 10px inset).
            let board = make_panel(
                scr,
                BOARD_X,
                BOARD_Y,
                BOARD_PANEL_W,
                BOARD_PANEL_H,
                0x162C4A,
                0x081221,
                20,
                0xFFB703,
                2,
                0x000000,
                22,
                150,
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

            // Transparent touch layer above canvas for drag slingshot.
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

            // Intro / clear / fail overlay.
            let overlay = make_panel(
                board,
                BOARD_PAD,
                BOARD_PAD,
                BOARD_W,
                BOARD_H,
                0x0A1220,
                0x03060D,
                16,
                0xFFB703,
                1,
                0x000000,
                0,
                0,
            );
            sys::lv_obj_set_style_bg_opa(overlay, 216, 0);
            sys::lv_obj_set_clickable(overlay, true);
            let overlay_title = make_label(
                overlay,
                "ANGRY BIRDS",
                &sys::lv_font_montserrat_48,
                0xFFB703,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                92,
            );
            let overlay_sub = make_label(
                overlay,
                "DRAG BIRD BACK & RELEASE",
                &sys::lv_font_montserrat_20,
                0xF4E3C8,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                186,
            );
            sys::lv_obj_set_width(overlay_sub, 548);
            let overlay_prompt = make_label(
                overlay,
                "TAP TO START",
                &sys::lv_font_montserrat_24,
                0xFFD166,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                302,
            );
            sys::lv_obj_add_event_cb(
                overlay,
                Some(overlay_cb),
                sys::lv_event_code_t_LV_EVENT_CLICKED,
                std::ptr::null_mut(),
            );

            // Sidebar panel.
            let side = make_panel(
                scr,
                SIDEBAR_X,
                SIDEBAR_Y,
                SIDEBAR_W,
                SIDEBAR_H,
                0x1B2E48,
                0x09101E,
                20,
                0x3B678A,
                1,
                0x000000,
                16,
                120,
            );

            make_label(
                side,
                "ANGRY",
                &sys::lv_font_montserrat_24,
                0xFFB703,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                10,
            );
            make_label(
                side,
                "BIRDS",
                &sys::lv_font_montserrat_28,
                0xFF5A4E,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                36,
            );
            make_label(
                side,
                "SLINGSHOT",
                &sys::lv_font_montserrat_12,
                0x93B8D2,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                70,
            );

            // divider
            let div = sys::lv_obj_create(side);
            sys::lv_obj_remove_style_all(div);
            sys::lv_obj_set_pos(div, 18, 90);
            sys::lv_obj_set_size(div, 108, 2);
            sys::lv_obj_set_style_bg_opa(div, 180, 0);
            sys::lv_obj_set_style_bg_color(div, color(0xFFB703), 0);
            sys::lv_obj_set_style_radius(div, 1, 0);

            make_label(
                side,
                "SCORE",
                &sys::lv_font_montserrat_12,
                0x6E93B3,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                100,
            );
            let score_label = make_label(
                side,
                "0",
                &sys::lv_font_montserrat_40,
                0xF4FBFF,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                114,
            );

            make_label(
                side,
                "BIRDS LEFT",
                &sys::lv_font_montserrat_12,
                0x6E93B3,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                174,
            );
            let birds_label = make_label(
                side,
                "3",
                &sys::lv_font_montserrat_24,
                0xFFD166,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                190,
            );

            make_label(
                side,
                "LEVEL",
                &sys::lv_font_montserrat_12,
                0x6E93B3,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                232,
            );
            let level_label = make_label(
                side,
                "1 / 3",
                &sys::lv_font_montserrat_20,
                0x7DF9FF,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                248,
            );

            make_label(
                side,
                "DRAG BIRD\nRELEASE TO FIRE",
                &sys::lv_font_montserrat_12,
                0x9EC2D8,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                284,
            );

            // Restart button.
            let btn = sys::lv_obj_create(side);
            sys::lv_obj_remove_style_all(btn);
            sys::lv_obj_set_pos(btn, 8, 356);
            sys::lv_obj_set_size(btn, 62, 44);
            sys::lv_obj_set_scrollable(btn, false);
            sys::lv_obj_set_clickable(btn, true);
            set_bg_grad(
                btn,
                0xFFB703,
                0xC94E12,
                12,
                0xFFE08A,
                2,
                0xFF8A00,
                14,
                110,
            );
            sys::lv_obj_set_style_bg_color(
                btn,
                color(0xFF7A2B),
                sys::lv_state_t_LV_STATE_PRESSED as u32,
            );
            sys::lv_obj_set_style_bg_grad_color(
                btn,
                color(0x9C3410),
                sys::lv_state_t_LV_STATE_PRESSED as u32,
            );
            let btn_label = make_label(
                btn,
                "RESTART",
                &sys::lv_font_montserrat_12,
                0x2A1406,
                sys::lv_align_t_LV_ALIGN_CENTER,
                0,
                0,
            );
            let _ = btn_label;
            sys::lv_obj_add_event_cb(
                btn,
                Some(action_cb),
                sys::lv_event_code_t_LV_EVENT_CLICKED,
                ACT_RESTART as *mut c_void,
            );

            // MENU button next to RESTART in sidebar: exit game back to launcher panel.
            let home = sys::lv_obj_create(side);
            sys::lv_obj_remove_style_all(home);
            sys::lv_obj_set_pos(home, 74, 356);
            sys::lv_obj_set_size(home, 62, 44);
            sys::lv_obj_set_scrollable(home, false);
            sys::lv_obj_set_clickable(home, true);
            set_bg_grad(home, 0x4A1D24, 0x2A0D12, 12, 0xFF8A6A, 1, 0x000000, 0, 0);
            sys::lv_obj_set_style_bg_color(home, color(0x6A2A32), sys::lv_state_t_LV_STATE_PRESSED as u32);
            sys::lv_obj_set_style_bg_grad_color(home, color(0x3A121A), sys::lv_state_t_LV_STATE_PRESSED as u32);
            make_label(
                home,
                "MENU",
                &sys::lv_font_montserrat_12,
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
                birds_label,
                level_label,
                overlay,
                overlay_title,
                overlay_sub,
                overlay_prompt,
                last_score: u32::MAX,
                last_birds: u32::MAX,
                last_level: usize::MAX,
                last_phase: None,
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

    pub fn refresh(&mut self, game: &AngryGame) {
        unsafe {
            if game.score != self.last_score {
                self.last_score = game.score;
                set_label_text(self.score_label, &game.score.to_string());
            }
            if game.birds_left != self.last_birds {
                self.last_birds = game.birds_left;
                set_label_text(self.birds_label, &game.birds_left.to_string());
            }
            if game.level_index != self.last_level {
                self.last_level = game.level_index;
                set_label_text(
                    self.level_label,
                    &format!("{} / {}", game.level_index + 1, game.level_count()),
                );
            }
            if self.last_phase != Some(game.phase) {
                self.last_phase = Some(game.phase);
                match game.phase {
                    Phase::Intro => {
                        sys::lv_obj_set_hidden(self.overlay, false);
                        set_label_text(self.overlay_title, "ANGRY BIRDS");
                        sys::lv_obj_set_style_text_color(self.overlay_title, color(0xFFB703), 0);
                        set_label_text(
                            self.overlay_sub,
                            &format!(
                                "{}  {}\nDRAG BIRD BACK & RELEASE",
                                game.level().subtitle,
                                game.level().name
                            ),
                        );
                        set_label_text(self.overlay_prompt, "TAP TO START");
                    }
                    Phase::Aiming | Phase::Flying => {
                        sys::lv_obj_set_hidden(self.overlay, true);
                    }
                    Phase::LevelClear => {
                        sys::lv_obj_set_hidden(self.overlay, false);
                        set_label_text(self.overlay_title, "LEVEL CLEAR");
                        sys::lv_obj_set_style_text_color(self.overlay_title, color(0xFFD166), 0);
                        set_label_text(
                            self.overlay_sub,
                            &format!(
                                "{}\nSCORE {}",
                                game.level().name,
                                game.score
                            ),
                        );
                        let prompt = if game.level_index + 1 >= game.level_count() {
                            "TAP TO PLAY AGAIN"
                        } else {
                            "TAP FOR NEXT LEVEL"
                        };
                        set_label_text(self.overlay_prompt, prompt);
                    }
                    Phase::LevelFailed => {
                        sys::lv_obj_set_hidden(self.overlay, false);
                        set_label_text(self.overlay_title, "LEVEL FAILED");
                        sys::lv_obj_set_style_text_color(self.overlay_title, color(0xFF5A5A), 0);
                        set_label_text(
                            self.overlay_sub,
                            &format!("THE PIGS SURVIVED\nSCORE {}", game.score),
                        );
                        set_label_text(self.overlay_prompt, "TAP TO RETRY");
                    }
                }
            }
        }
    }
}
