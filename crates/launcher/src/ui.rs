//! Launcher panel UI: two game cards rendered with LVGL panels + software preview canvases.

use crate::render::{
    draw_birds_preview, draw_snake_preview, PREVIEW_H, PREVIEW_W,
};
use core::ffi::c_void;
use rs_lvgl::sys;
use std::cell::RefCell;
use std::ffi::CString;

const ACT_SNAKE: usize = 1;
const ACT_BIRDS: usize = 2;

#[derive(Clone, Copy, Debug)]
pub enum UiEvent {
    Select(usize),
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
        sys::lv_obj_set_style_shadow_offset_y(obj, 3, 0);
        sys::lv_obj_set_style_clip_corner(obj, true, 0);
        sys::lv_obj_set_style_pad_all(obj, 0, 0);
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

unsafe extern "C" fn card_cb(ev: *mut sys::lv_event_t) {
    let code = unsafe { sys::lv_event_get_code(ev) };
    if code != sys::lv_event_code_t_LV_EVENT_CLICKED {
        return;
    }
    let action = unsafe { sys::lv_event_get_user_data(ev) as usize };
    match action {
        ACT_SNAKE => push_event(UiEvent::Select(0)),
        ACT_BIRDS => push_event(UiEvent::Select(1)),
        _ => {}
    }
}

pub struct Ui {
    snake_canvas: *mut sys::lv_obj_t,
    birds_canvas: *mut sys::lv_obj_t,
    snake_buf: Box<[u32]>,
    birds_buf: Box<[u32]>,
}

impl Ui {
    pub unsafe fn new(scr: *mut sys::lv_obj_t) -> Self {
        unsafe {
            sys::lv_obj_set_style_bg_opa(scr, 255, 0);
            sys::lv_obj_set_style_bg_color(scr, color(0x0C1630), 0);
            sys::lv_obj_set_style_bg_grad_color(scr, color(0x03050C), 0);
            sys::lv_obj_set_style_bg_grad_dir(scr, sys::lv_grad_dir_t_LV_GRAD_DIR_VER, 0);
            sys::lv_obj_set_scrollable(scr, false);

            make_label(
                scr,
                "EASYHMI ARCADE",
                &sys::lv_font_montserrat_48,
                0x7DF9FF,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                22,
            );
            make_label(
                scr,
                "SELECT A GAME TO LAUNCH",
                &sys::lv_font_montserrat_16,
                0xB7D9EA,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                82,
            );
            make_label(
                scr,
                "RK3506  |  800x480  |  DRM/EVDEV TOUCH",
                &sys::lv_font_montserrat_12,
                0x6E93B3,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                108,
            );

            // ---- Card 1: NEON SNAKE ----
            let card1 = sys::lv_obj_create(scr);
            sys::lv_obj_remove_style_all(card1);
            sys::lv_obj_set_pos(card1, 48, 142);
            sys::lv_obj_set_size(card1, 336, 300);
            sys::lv_obj_set_scrollable(card1, false);
            sys::lv_obj_set_clickable(card1, true);
            set_bg_grad(card1, 0x10283F, 0x07101E, 20, 0x2AD9F5, 2, 0x00B8FF, 18, 110);
            sys::lv_obj_set_style_bg_color(card1, color(0x163B57), sys::lv_state_t_LV_STATE_PRESSED as u32);
            sys::lv_obj_set_style_bg_grad_color(card1, color(0x0B1B2D), sys::lv_state_t_LV_STATE_PRESSED as u32);
            let mut snake_buf = vec![0u32; (PREVIEW_W * PREVIEW_H) as usize];
            let snake_canvas = sys::lv_canvas_create(card1);
            sys::lv_obj_remove_style_all(snake_canvas);
            sys::lv_obj_set_pos(snake_canvas, 23, 18);
            sys::lv_obj_set_size(snake_canvas, PREVIEW_W, PREVIEW_H);
            sys::lv_obj_set_clickable(snake_canvas, false);
            sys::lv_obj_set_scrollable(snake_canvas, false);
            sys::lv_canvas_set_buffer(
                snake_canvas,
                snake_buf.as_mut_ptr() as *mut c_void,
                PREVIEW_W,
                PREVIEW_H,
                sys::lv_color_format_t_LV_COLOR_FORMAT_XRGB8888,
            );
            make_label(
                card1,
                "NEON SNAKE",
                &sys::lv_font_montserrat_28,
                0x7DF9FF,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                170,
            );
            make_label(
                card1,
                "Swipe / D-Pad  |  Obstacles  |  High Score",
                &sys::lv_font_montserrat_12,
                0xB7D9EA,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                210,
            );
            make_label(
                card1,
                "PLAY  >",
                &sys::lv_font_montserrat_24,
                0xFFD166,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                250,
            );
            sys::lv_obj_add_event_cb(
                card1,
                Some(card_cb),
                sys::lv_event_code_t_LV_EVENT_CLICKED,
                ACT_SNAKE as *mut c_void,
            );

            // ---- Card 2: ANGRY BIRDS ----
            let card2 = sys::lv_obj_create(scr);
            sys::lv_obj_remove_style_all(card2);
            sys::lv_obj_set_pos(card2, 416, 142);
            sys::lv_obj_set_size(card2, 336, 300);
            sys::lv_obj_set_scrollable(card2, false);
            sys::lv_obj_set_clickable(card2, true);
            set_bg_grad(card2, 0x2B1B16, 0x0D0A0C, 20, 0xFFB703, 2, 0xFF8A00, 18, 100);
            sys::lv_obj_set_style_bg_color(card2, color(0x4A2A1A), sys::lv_state_t_LV_STATE_PRESSED as u32);
            sys::lv_obj_set_style_bg_grad_color(card2, color(0x1A1010), sys::lv_state_t_LV_STATE_PRESSED as u32);
            let mut birds_buf = vec![0u32; (PREVIEW_W * PREVIEW_H) as usize];
            let birds_canvas = sys::lv_canvas_create(card2);
            sys::lv_obj_remove_style_all(birds_canvas);
            sys::lv_obj_set_pos(birds_canvas, 23, 18);
            sys::lv_obj_set_size(birds_canvas, PREVIEW_W, PREVIEW_H);
            sys::lv_obj_set_clickable(birds_canvas, false);
            sys::lv_obj_set_scrollable(birds_canvas, false);
            sys::lv_canvas_set_buffer(
                birds_canvas,
                birds_buf.as_mut_ptr() as *mut c_void,
                PREVIEW_W,
                PREVIEW_H,
                sys::lv_color_format_t_LV_COLOR_FORMAT_XRGB8888,
            );
            make_label(
                card2,
                "ANGRY BIRDS",
                &sys::lv_font_montserrat_28,
                0xFFB703,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                170,
            );
            make_label(
                card2,
                "Drag Slingshot  |  Physics  |  3 Levels",
                &sys::lv_font_montserrat_12,
                0xF4E3C8,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                210,
            );
            make_label(
                card2,
                "PLAY  >",
                &sys::lv_font_montserrat_24,
                0xFFD166,
                sys::lv_align_t_LV_ALIGN_TOP_MID,
                0,
                250,
            );
            sys::lv_obj_add_event_cb(
                card2,
                Some(card_cb),
                sys::lv_event_code_t_LV_EVENT_CLICKED,
                ACT_BIRDS as *mut c_void,
            );

            make_label(
                scr,
                "TAP A CARD TO PLAY   |   USE MENU IN GAME TO RETURN TO PANEL",
                &sys::lv_font_montserrat_12,
                0x7C9BB5,
                sys::lv_align_t_LV_ALIGN_BOTTOM_MID,
                0,
                -12,
            );

            Self {
                snake_canvas,
                birds_canvas,
                snake_buf: snake_buf.into_boxed_slice(),
                birds_buf: birds_buf.into_boxed_slice(),
            }
        }
    }

    pub fn render_previews(&mut self) {
        draw_snake_preview(&mut self.snake_buf);
        draw_birds_preview(&mut self.birds_buf);
        unsafe {
            sys::lv_obj_invalidate(self.snake_canvas);
            sys::lv_obj_invalidate(self.birds_canvas);
        }
    }
}
