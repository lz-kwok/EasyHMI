//! Simulated Android desktop and built-in mini apps for the EasyHMI launcher.
//!
//! Software canvases paint the wallpaper, icons, widgets and app chrome. LVGL
//! labels sit above the canvases, and one transparent full-screen touch layer
//! handles taps, horizontal page swipes and the page-snap animation.

use crate::calc::{CalcKey, CalcOp, CalcState};
use crate::calendar::{
    WEEKDAYS_SHORT, date_label, days_in_month, month_title, next_month, prev_month, weekday,
};
use crate::render::{
    APP_NAV_Y, AppKind, AppRenderState, CAL_GRID_H, CAL_GRID_Y, CAL_INFO_Y, CAL_NEXT_RECT,
    CAL_PREV_RECT, CAL_ROWS, CAL_WIDGET_RECT, CALC_KEYS, DOCK_APPS, GRID_APPS, MUSIC_PLAY_CENTER,
    MUSIC_PLAY_RADIUS, RECORDER_CENTER, RECORDER_HIT_RADIUS, SCREEN_H, SCREEN_W, TOOLS_APPS,
    VIDEO_LIST_NEXT_RECT, VIDEO_LIST_PER_PAGE, VIDEO_LIST_PREV_RECT, WEATHER_WIDGET_RECT,
    app_title, cal_cell_rect, cal_col_bounds, calc_key_rect, calc_key_style, dock_icon_center,
    generic_app_text, grid_cell_rect, grid_icon_center, is_dark_app, load_prebuilt_home_page0,
    note_row_rect, render_app, render_home_page, render_video_list, settings_row_rect,
    tools_cell_rect, tools_icon_center, video_list_row_rect,
};
use core::ffi::c_void;
use rs_lvgl::sys;
use std::cell::RefCell;
use std::ffi::CString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const PAGE_W: i32 = SCREEN_W;
const PAGE_COUNT: usize = 2;
const GAME_SNAKE: usize = 0;
const GAME_BIRDS: usize = 1;
const GAME_VIDEO: usize = 2;
const GAME_PUMP: usize = 3;

const VIDEO_ROOT: &str = "/mnt/sdcard";
const VIDEO_DIR: &str = "/mnt/sdcard/video";

#[derive(Clone, Debug)]
pub struct LaunchAction {
    pub index: usize,
    pub arg: Option<String>,
}

#[derive(Clone, Debug)]
struct VideoFile {
    name: String,
    rel: String,
    path: PathBuf,
    size: u64,
}

fn is_video_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        ".mp4", ".m4v", ".mov", ".mkv", ".avi", ".mjpeg", ".mjpg", ".h264",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

fn scan_dir(dir: &Path, depth: usize, out: &mut Vec<VideoFile>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for ent in entries.flatten() {
        let path = ent.path();
        let Ok(ft) = ent.file_type() else {
            continue;
        };
        let fname = ent.file_name().to_string_lossy().to_string();
        if ft.is_dir() {
            if fname.starts_with('.') || fname.eq_ignore_ascii_case("System Volume Information") {
                continue;
            }
            scan_dir(&path, depth + 1, out);
        } else if ft.is_file() && is_video_file(&fname) {
            let size = ent.metadata().map(|m| m.len()).unwrap_or(0);
            let rel = path
                .strip_prefix(VIDEO_ROOT)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(VideoFile {
                name: fname,
                rel,
                path,
                size,
            });
        }
    }
}

/// Scan /mnt/sdcard/video recursively plus video files at the card root.
fn scan_videos() -> Vec<VideoFile> {
    let mut out = Vec::new();
    let vdir = Path::new(VIDEO_DIR);
    if vdir.is_dir() {
        scan_dir(vdir, 0, &mut out);
    }
    if let Ok(entries) = fs::read_dir(VIDEO_ROOT) {
        for ent in entries.flatten() {
            let path = ent.path();
            let Ok(ft) = ent.file_type() else {
                continue;
            };
            let fname = ent.file_name().to_string_lossy().to_string();
            if ft.is_file() && is_video_file(&fname) {
                if out.iter().any(|f| f.path == path) {
                    continue;
                }
                let size = ent.metadata().map(|m| m.len()).unwrap_or(0);
                let rel = path
                    .strip_prefix(VIDEO_ROOT)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .to_string();
                out.push(VideoFile {
                    name: fname,
                    rel,
                    path,
                    size,
                });
            }
        }
    }
    out.sort_by(|a, b| a.rel.to_lowercase().cmp(&b.rel.to_lowercase()));
    out
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{} KB", (bytes + 1023) / 1024)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum UiEvent {
    PointerDown(i32, i32),
    PointerMove(i32, i32),
    PointerUp(i32, i32),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Align {
    Left,
    Center,
    Right,
}

fn lv_align(a: Align) -> sys::lv_text_align_t {
    match a {
        Align::Left => sys::lv_text_align_t_LV_TEXT_ALIGN_LEFT,
        Align::Center => sys::lv_text_align_t_LV_TEXT_ALIGN_CENTER,
        Align::Right => sys::lv_text_align_t_LV_TEXT_ALIGN_RIGHT,
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn add_label(
    parent: *mut sys::lv_obj_t,
    text: &str,
    font: *const sys::lv_font_t,
    text_color: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    align: Align,
) -> *mut sys::lv_obj_t {
    unsafe {
        let label = sys::lv_label_create(parent);
        let c = cstr(text);
        sys::lv_label_set_text(label, c.as_ptr());
        sys::lv_obj_set_style_text_font(label, font, 0);
        sys::lv_obj_set_style_text_color(label, color(text_color), 0);
        sys::lv_obj_set_style_text_align(label, lv_align(align), 0);
        sys::lv_obj_set_pos(label, x, y);
        if width > 0 {
            sys::lv_obj_set_size(label, width, if height > 0 { height } else { 16 });
        }
        label
    }
}

unsafe fn add_outlined(
    parent: *mut sys::lv_obj_t,
    text: &str,
    font: *const sys::lv_font_t,
    text_color: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    align: Align,
) -> *mut sys::lv_obj_t {
    unsafe {
        let label = add_label(parent, text, font, text_color, x, y, width, height, align);
        sys::lv_obj_set_style_text_outline_stroke_color(label, color(0x08131F), 0);
        sys::lv_obj_set_style_text_outline_stroke_width(label, 1, 0);
        sys::lv_obj_set_style_text_outline_stroke_opa(label, 175, 0);
        label
    }
}

unsafe fn set_label_text(label: *mut sys::lv_obj_t, text: &str) {
    unsafe {
        if label.is_null() {
            return;
        }
        let c = cstr(text);
        sys::lv_label_set_text(label, c.as_ptr());
    }
}

unsafe fn event_point(ev: *mut sys::lv_event_t) -> Option<(i32, i32)> {
    unsafe {
        let indev = sys::lv_event_get_indev(ev);
        if indev.is_null() {
            return None;
        }
        let mut pt = sys::lv_point_t { x: 0, y: 0 };
        sys::lv_indev_get_point(indev, &mut pt);
        Some((pt.x, pt.y))
    }
}

unsafe extern "C" fn touch_cb(ev: *mut sys::lv_event_t) {
    let code = unsafe { sys::lv_event_get_code(ev) };
    let Some((x, y)) = (unsafe { event_point(ev) }) else {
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

unsafe fn make_layer(
    parent: *mut sys::lv_obj_t,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> *mut sys::lv_obj_t {
    unsafe {
        let obj = sys::lv_obj_create(parent);
        sys::lv_obj_remove_style_all(obj);
        sys::lv_obj_set_pos(obj, x, y);
        sys::lv_obj_set_size(obj, w, h);
        sys::lv_obj_set_scrollable(obj, false);
        sys::lv_obj_set_clickable(obj, false);
        sys::lv_obj_set_style_pad_all(obj, 0, 0);
        sys::lv_obj_set_style_border_width(obj, 0, 0);
        sys::lv_obj_set_style_bg_opa(obj, 0, 0);
        obj
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Home,
    App(AppKind),
    VideoList,
}

struct ScrollAnim {
    from: i32,
    to: i32,
    target_page: usize,
    start: Instant,
    duration: Duration,
}

fn in_rect(x: i32, y: i32, rect: (i32, i32, i32, i32)) -> bool {
    let (rx, ry, rw, rh) = rect;
    x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

fn calc_key_from_idx(idx: usize) -> CalcKey {
    match idx {
        0 => CalcKey::Clear,
        1 => CalcKey::Delete,
        2 => CalcKey::Percent,
        3 => CalcKey::Op(CalcOp::Div),
        4 => CalcKey::Digit(7),
        5 => CalcKey::Digit(8),
        6 => CalcKey::Digit(9),
        7 => CalcKey::Op(CalcOp::Mul),
        8 => CalcKey::Digit(4),
        9 => CalcKey::Digit(5),
        10 => CalcKey::Digit(6),
        11 => CalcKey::Op(CalcOp::Sub),
        12 => CalcKey::Digit(1),
        13 => CalcKey::Digit(2),
        14 => CalcKey::Digit(3),
        15 => CalcKey::Op(CalcOp::Add),
        16 => CalcKey::Negate,
        17 => CalcKey::Digit(0),
        18 => CalcKey::Dot,
        19 => CalcKey::Equals,
        _ => CalcKey::Clear,
    }
}

pub struct Ui {
    screen: Screen,
    page: usize,
    return_page: usize,
    scroll_x: i32,
    anim: Option<ScrollAnim>,
    home_strip: *mut sys::lv_obj_t,
    pages: [*mut sys::lv_obj_t; PAGE_COUNT],
    page_canvases: [*mut sys::lv_obj_t; PAGE_COUNT],
    page_ready: [bool; PAGE_COUNT],
    _page_bufs: Vec<Box<[u32]>>,
    app_root: *mut sys::lv_obj_t,
    app_canvas: *mut sys::lv_obj_t,
    app_labels: *mut sys::lv_obj_t,
    app_buf: Box<[u32]>,
    // Mini-app state.
    cal_year: i32,
    cal_month: u32,
    cal_selected: u32,
    calc: CalcState,
    notes_selected: usize,
    music_playing: bool,
    toggles: [bool; 4],
    recording: bool,
    record_started: Option<Instant>,
    record_elapsed: u64,
    recorder_timer_label: *mut sys::lv_obj_t,
    video_files: Vec<VideoFile>,
    video_page: usize,
    // Touch state.
    touch_down: bool,
    touch_start: (i32, i32),
    drag_base: i32,
    dragging: bool,
}

impl Ui {
    pub unsafe fn new(scr: *mut sys::lv_obj_t) -> Self {
        let timing = std::env::var_os("EASYHMI_TIMING").is_some();
        let t0 = std::time::Instant::now();
        unsafe {
            sys::lv_obj_set_style_bg_opa(scr, 255, 0);
            sys::lv_obj_set_style_bg_color(scr, color(0x0A1424), 0);
            sys::lv_obj_set_style_pad_all(scr, 0, 0);
            sys::lv_obj_set_style_border_width(scr, 0, 0);
            sys::lv_obj_set_scrollable(scr, false);

            // ---- Home carousel: two 800x480 pages; only page 0 is rendered now ----
            let home_strip = make_layer(scr, 0, 0, SCREEN_W, SCREEN_H);
            let mut page_bufs: Vec<Box<[u32]>> = Vec::with_capacity(PAGE_COUNT);
            let mut pages: [*mut sys::lv_obj_t; PAGE_COUNT] = [std::ptr::null_mut(); PAGE_COUNT];
            let mut page_canvases: [*mut sys::lv_obj_t; PAGE_COUNT] =
                [std::ptr::null_mut(); PAGE_COUNT];
            let mut page_ready = [false; PAGE_COUNT];
            for (i, slot) in pages.iter_mut().enumerate() {
                let mut buf = vec![0u32; (SCREEN_W * SCREEN_H) as usize].into_boxed_slice();
                if i == 0 {
                    if !load_prebuilt_home_page0(&mut buf) {
                        render_home_page(&mut buf, i);
                    }
                    if timing { eprintln!("TIMING render_page0={:?}", t0.elapsed()); }
                    page_ready[i] = true;
                }
                let page = make_layer(home_strip, i as i32 * PAGE_W, 0, SCREEN_W, SCREEN_H);
                let canvas = sys::lv_canvas_create(page);
                sys::lv_obj_remove_style_all(canvas);
                sys::lv_obj_set_pos(canvas, 0, 0);
                sys::lv_obj_set_size(canvas, SCREEN_W, SCREEN_H);
                sys::lv_obj_set_clickable(canvas, false);
                sys::lv_obj_set_scrollable(canvas, false);
                sys::lv_canvas_set_buffer(
                    canvas,
                    buf.as_mut_ptr() as *mut c_void,
                    SCREEN_W,
                    SCREEN_H,
                    sys::lv_color_format_t_LV_COLOR_FORMAT_XRGB8888,
                );
                page_bufs.push(buf);
                page_canvases[i] = canvas;
                *slot = page;
            }
            if timing { eprintln!("TIMING canvases={:?}", t0.elapsed()); }
            build_home_labels(pages[0], 0);
            if timing { eprintln!("TIMING labels0={:?}", t0.elapsed()); }

            // ---- App screen container (hidden while on the home screens) ----
            let app_root = make_layer(scr, 0, 0, SCREEN_W, SCREEN_H);
            sys::lv_obj_set_hidden(app_root, true);
            let mut app_buf = vec![0u32; (SCREEN_W * SCREEN_H) as usize].into_boxed_slice();
            let app_canvas = sys::lv_canvas_create(app_root);
            sys::lv_obj_remove_style_all(app_canvas);
            sys::lv_obj_set_pos(app_canvas, 0, 0);
            sys::lv_obj_set_size(app_canvas, SCREEN_W, SCREEN_H);
            sys::lv_obj_set_clickable(app_canvas, false);
            sys::lv_obj_set_scrollable(app_canvas, false);
            sys::lv_canvas_set_buffer(
                app_canvas,
                app_buf.as_mut_ptr() as *mut c_void,
                SCREEN_W,
                SCREEN_H,
                sys::lv_color_format_t_LV_COLOR_FORMAT_XRGB8888,
            );
            let app_labels = make_layer(app_root, 0, 0, SCREEN_W, SCREEN_H);

            // ---- Full-screen touch layer on top of everything ----
            let touch = make_layer(scr, 0, 0, SCREEN_W, SCREEN_H);
            sys::lv_obj_set_clickable(touch, true);
            sys::lv_obj_set_style_bg_opa(touch, 0, 0);
            for code in [
                sys::lv_event_code_t_LV_EVENT_PRESSED,
                sys::lv_event_code_t_LV_EVENT_PRESSING,
                sys::lv_event_code_t_LV_EVENT_RELEASED,
            ] {
                sys::lv_obj_add_event_cb(touch, Some(touch_cb), code, std::ptr::null_mut());
            }

            let ui = Self {
                screen: Screen::Home,
                page: 0,
                return_page: 0,
                scroll_x: 0,
                anim: None,
                home_strip,
                pages,
                page_canvases,
                page_ready,
                _page_bufs: page_bufs,
                app_root,
                app_canvas,
                app_labels,
                app_buf,
                cal_year: 2026,
                cal_month: 12,
                cal_selected: 29,
                calc: CalcState::default(),
                notes_selected: 0,
                music_playing: false,
                toggles: [true, false, false, true],
                recording: false,
                record_started: None,
                record_elapsed: 0,
                recorder_timer_label: std::ptr::null_mut(),
                video_files: Vec::new(),
                video_page: 0,
                touch_down: false,
                touch_start: (0, 0),
                drag_base: 0,
                dragging: false,
            };
            ui.position_pages();
            if timing { eprintln!("TIMING ui_new_total={:?}", t0.elapsed()); }
            ui
        }
    }

    fn app_state(&self) -> AppRenderState {
        AppRenderState {
            cal_year: self.cal_year,
            cal_month: self.cal_month,
            cal_selected: self.cal_selected,
            notes_selected: self.notes_selected,
            music_playing: self.music_playing,
            toggles: self.toggles,
            recording: self.recording,
            recording_secs: self.record_elapsed,
        }
    }

    unsafe fn position_pages(&self) {
        unsafe {
            for (i, &page) in self.pages.iter().enumerate() {
                sys::lv_obj_set_pos(page, i as i32 * PAGE_W + self.scroll_x, 0);
            }
        }
    }

    /// Render a home page's pixel buffer and labels on first use.
    unsafe fn ensure_page_ready(&mut self, page: usize) {
        if page >= PAGE_COUNT || self.page_ready[page] {
            return;
        }
        render_home_page(&mut self._page_bufs[page], page);
        unsafe {
            build_home_labels(self.pages[page], page);
            sys::lv_obj_invalidate(self.page_canvases[page]);
        }
        self.page_ready[page] = true;
    }

    fn finish_anim(&mut self) {
        if let Some(anim) = self.anim.take() {
            self.scroll_x = anim.to;
            self.page = anim.target_page;
            unsafe {
                self.position_pages();
            }
        }
    }

    fn open_app(&mut self, kind: AppKind) {
        self.finish_anim();
        self.return_page = self.page;
        self.screen = Screen::App(kind);
        unsafe {
            sys::lv_obj_set_hidden(self.home_strip, true);
            sys::lv_obj_set_hidden(self.app_root, false);
        }
        self.refresh_app();
    }

    fn go_home(&mut self, main_page: bool) {
        self.screen = Screen::Home;
        self.page = if main_page { 0 } else { self.return_page };
        self.scroll_x = -(self.page as i32) * PAGE_W;
        self.anim = None;
        self.recording = false;
        self.record_started = None;
        self.record_elapsed = 0;
        self.recorder_timer_label = std::ptr::null_mut();
        unsafe {
            self.ensure_page_ready(self.page);
            sys::lv_obj_set_hidden(self.app_root, true);
            sys::lv_obj_set_hidden(self.home_strip, false);
            self.position_pages();
            sys::lv_obj_invalidate(self.home_strip);
        }
    }

    pub fn open_video_list(&mut self) {
        self.finish_anim();
        self.return_page = self.page;
        self.screen = Screen::VideoList;
        self.video_files = scan_videos();
        self.video_page = 0;
        unsafe {
            sys::lv_obj_set_hidden(self.home_strip, true);
            sys::lv_obj_set_hidden(self.app_root, false);
        }
        self.refresh_video_list();
    }

    pub fn in_video_list(&self) -> bool {
        self.screen == Screen::VideoList
    }

    fn refresh_video_list(&mut self) {
        let total = self.video_files.len();
        let pages = if total == 0 {
            1
        } else {
            (total + VIDEO_LIST_PER_PAGE - 1) / VIDEO_LIST_PER_PAGE
        };
        if self.video_page >= pages {
            self.video_page = pages - 1;
        }
        let page = self.video_page;
        unsafe {
            sys::lv_obj_clean(self.app_labels);
            render_video_list(&mut self.app_buf, total, page);
            sys::lv_obj_invalidate(self.app_canvas);
            build_video_list_labels(self.app_labels, &self.video_files, page);
        }
    }

    fn refresh_app(&mut self) {
        let Screen::App(kind) = self.screen else {
            return;
        };
        let state = self.app_state();
        self.recorder_timer_label = std::ptr::null_mut();
        unsafe {
            sys::lv_obj_clean(self.app_labels);
            render_app(&mut self.app_buf, kind, &state);
            sys::lv_obj_invalidate(self.app_canvas);
            let timer = build_app_labels(self.app_labels, kind, &state, &self.calc);
            if kind == AppKind::Recorder {
                self.recorder_timer_label = timer;
            }
        }
    }

    // ------------------------------------------------------------------
    // Pointer handling
    // ------------------------------------------------------------------

    pub fn pointer_down(&mut self, x: i32, y: i32) {
        self.finish_anim();
        self.touch_down = true;
        self.touch_start = (x, y);
        self.drag_base = self.scroll_x;
        self.dragging = false;
        let _ = y;
    }

    pub fn pointer_move(&mut self, x: i32, y: i32) {
        if !self.touch_down || self.screen != Screen::Home {
            return;
        }
        let (sx, sy) = self.touch_start;
        let dx = x - sx;
        let dy = y - sy;
        if !self.dragging && dx.abs() > 12 && dx.abs() > dy.abs() * 3 / 2 {
            self.dragging = true;
            if self.page + 1 < PAGE_COUNT {
                unsafe {
                    self.ensure_page_ready(self.page + 1);
                }
            }
        }
        if self.dragging {
            let mut target = self.drag_base + dx;
            let min_scroll = -((PAGE_COUNT as i32 - 1) * PAGE_W);
            // Rubber-band resistance at the first and last page.
            if target > 0 {
                target /= 3;
            } else if target < min_scroll {
                target = min_scroll + (target - min_scroll) / 3;
            }
            self.scroll_x = target;
            unsafe {
                self.position_pages();
            }
        }
    }

    pub fn pointer_up(&mut self, x: i32, y: i32) -> Option<LaunchAction> {
        if !self.touch_down {
            return None;
        }
        self.touch_down = false;
        let (sx, sy) = self.touch_start;
        let dx = x - sx;
        let dy = y - sy;

        if self.screen == Screen::Home && self.dragging {
            self.dragging = false;
            let mut target_page = self.page;
            if self.scroll_x < -(self.page as i32) * PAGE_W - 92 && self.page + 1 < PAGE_COUNT {
                target_page = self.page + 1;
            } else if self.scroll_x > -(self.page as i32) * PAGE_W + 92 && self.page > 0 {
                target_page = self.page - 1;
            }
            let to = -(target_page as i32) * PAGE_W;
            self.anim = Some(ScrollAnim {
                from: self.scroll_x,
                to,
                target_page,
                start: Instant::now(),
                duration: Duration::from_millis(190),
            });
            return None;
        }

        if dx.abs() > 12 || dy.abs() > 12 {
            return None;
        }
        match self.screen {
            Screen::Home => self.tap_home(x, y),
            Screen::App(_) => {
                self.tap_app(x, y);
                None
            }
            Screen::VideoList => self.tap_video_list(x, y),
        }
    }

    fn tap_home(&mut self, x: i32, y: i32) -> Option<LaunchAction> {
        // Dock icons are shared by both pages.
        for (i, app) in DOCK_APPS.iter().enumerate() {
            let (cx, cy) = dock_icon_center(i);
            if (x - cx).abs() <= 40 && (y - cy).abs() <= 40 {
                match app.kind {
                    AppKind::PumpHmi => {
                        return Some(LaunchAction {
                            index: GAME_PUMP,
                            arg: None,
                        });
                    }
                    AppKind::Snake => {
                        return Some(LaunchAction {
                            index: GAME_SNAKE,
                            arg: None,
                        });
                    }
                    AppKind::Birds => {
                        return Some(LaunchAction {
                            index: GAME_BIRDS,
                            arg: None,
                        });
                    }
                    AppKind::Video => {
                        self.open_video_list();
                        return None;
                    }
                    kind => self.open_app(kind),
                }
                return None;
            }
        }
        if self.page == 0 {
            for (i, app) in GRID_APPS.iter().enumerate() {
                if in_rect(x, y, grid_cell_rect(i)) {
                    match app.kind {
                        AppKind::Snake => {
                            return Some(LaunchAction {
                                index: GAME_SNAKE,
                                arg: None,
                            });
                        }
                        AppKind::Birds => {
                            return Some(LaunchAction {
                                index: GAME_BIRDS,
                                arg: None,
                            });
                        }
                        AppKind::PumpHmi => {
                            return Some(LaunchAction {
                                index: GAME_PUMP,
                                arg: None,
                            });
                        }
                        AppKind::Video => {
                            self.open_video_list();
                            return None;
                        }
                        kind => self.open_app(kind),
                    }
                    return None;
                }
            }
        } else {
            if in_rect(x, y, CAL_WIDGET_RECT) {
                self.open_app(AppKind::Calendar);
                return None;
            }
            if in_rect(x, y, WEATHER_WIDGET_RECT) {
                self.open_app(AppKind::Weather);
                return None;
            }
            for (i, app) in TOOLS_APPS.iter().enumerate() {
                if in_rect(x, y, tools_cell_rect(i)) {
                    match app.kind {
                        AppKind::Video => {
                            self.open_video_list();
                            return None;
                        }
                        kind => self.open_app(kind),
                    }
                    return None;
                }
            }
        }
        None
    }

    fn tap_video_list(&mut self, x: i32, y: i32) -> Option<LaunchAction> {
        if y >= APP_NAV_Y {
            if x < 250 {
                self.go_home(false);
            } else {
                self.go_home(true);
            }
            return None;
        }
        if x >= 684 && (28..90).contains(&y) {
            self.go_home(true);
            return None;
        }
        if x <= 74 && (28..90).contains(&y) {
            self.go_home(false);
            return None;
        }
        let total = self.video_files.len();
        let start = self.video_page * VIDEO_LIST_PER_PAGE;
        let count = total.saturating_sub(start).min(VIDEO_LIST_PER_PAGE);
        for slot in 0..count {
            if in_rect(x, y, video_list_row_rect(slot)) {
                let file = &self.video_files[start + slot];
                let path = file.path.to_string_lossy().to_string();
                println!("VIDEO_LIST: selected {}", path);
                return Some(LaunchAction {
                    index: GAME_VIDEO,
                    arg: Some(path),
                });
            }
        }
        if total > VIDEO_LIST_PER_PAGE {
            if in_rect(x, y, VIDEO_LIST_PREV_RECT) && self.video_page > 0 {
                self.video_page -= 1;
                self.refresh_video_list();
            } else if in_rect(x, y, VIDEO_LIST_NEXT_RECT)
                && (self.video_page + 1) * VIDEO_LIST_PER_PAGE < total
            {
                self.video_page += 1;
                self.refresh_video_list();
            }
        }
        None
    }

    fn tap_app(&mut self, x: i32, y: i32) {
        let Screen::App(kind) = self.screen else {
            return;
        };
        // Android three-button navigation bar.
        if y >= APP_NAV_Y {
            if x < 250 {
                self.go_home(false);
            } else if x < 560 {
                self.go_home(true);
            } else if x < 780 {
                self.go_home(true);
            }
            return;
        }
        // Explicit HOME button: return directly to desktop page 0.
        if x >= 684 && (28..90).contains(&y) {
            self.go_home(true);
            return;
        }
        // App bar back arrow.
        if x <= 74 && (28..90).contains(&y) {
            self.go_home(false);
            return;
        }

        let mut changed = false;
        match kind {
            AppKind::Calendar => {
                if in_rect(x, y, CAL_PREV_RECT) {
                    let (ny, nm) = prev_month(self.cal_year, self.cal_month);
                    self.cal_year = ny;
                    self.cal_month = nm;
                    self.cal_selected = self.cal_selected.min(days_in_month(ny, nm));
                    changed = true;
                } else if in_rect(x, y, CAL_NEXT_RECT) {
                    let (ny, nm) = next_month(self.cal_year, self.cal_month);
                    self.cal_year = ny;
                    self.cal_month = nm;
                    self.cal_selected = self.cal_selected.min(days_in_month(ny, nm));
                    changed = true;
                } else if (CAL_GRID_Y..CAL_GRID_Y + CAL_ROWS as i32 * CAL_GRID_H).contains(&y) {
                    let row = ((y - CAL_GRID_Y) / CAL_GRID_H) as usize;
                    for col in 0..7 {
                        let (cx, cw) = cal_col_bounds(col);
                        if x >= cx && x < cx + cw {
                            let first = weekday(self.cal_year, self.cal_month, 1) as usize;
                            let days = days_in_month(self.cal_year, self.cal_month) as usize;
                            let idx = row * 7 + col;
                            if idx >= first && idx < first + days {
                                self.cal_selected = (idx - first + 1) as u32;
                                changed = true;
                            }
                            break;
                        }
                    }
                }
            }
            AppKind::Calculator => {
                for idx in 0..CALC_KEYS.len() {
                    if in_rect(x, y, calc_key_rect(idx)) {
                        self.calc.key(calc_key_from_idx(idx));
                        changed = true;
                        break;
                    }
                }
            }
            AppKind::Notes => {
                for i in 0..3 {
                    if in_rect(x, y, note_row_rect(i)) {
                        self.notes_selected = i;
                        changed = true;
                        break;
                    }
                }
            }
            AppKind::Music => {
                let (cx, cy) = MUSIC_PLAY_CENTER;
                let dx = x - cx;
                let dy = y - cy;
                if dx * dx + dy * dy <= MUSIC_PLAY_RADIUS * MUSIC_PLAY_RADIUS {
                    self.music_playing = !self.music_playing;
                    changed = true;
                }
            }
            AppKind::Settings => {
                for i in 0..4 {
                    if in_rect(x, y, settings_row_rect(i)) {
                        self.toggles[i] = !self.toggles[i];
                        changed = true;
                        break;
                    }
                }
            }
            AppKind::Recorder => {
                let (cx, cy) = RECORDER_CENTER;
                let dx = x - cx;
                let dy = y - cy;
                if dx * dx + dy * dy <= RECORDER_HIT_RADIUS * RECORDER_HIT_RADIUS {
                    self.recording = !self.recording;
                    if self.recording {
                        self.record_started = Some(Instant::now());
                        self.record_elapsed = 0;
                    } else {
                        self.record_started = None;
                        self.record_elapsed = 0;
                    }
                    changed = true;
                }
            }
            _ => {}
        }
        if changed {
            self.refresh_app();
        }
    }

    pub fn current_page(&self) -> usize {
        self.page
    }

    /// Restore the home page after returning from an external app/game.
    pub fn set_page(&mut self, page: usize) {
        let page = page.min(PAGE_COUNT - 1);
        self.finish_anim();
        self.page = page;
        self.scroll_x = -(page as i32) * PAGE_W;
        self.anim = None;
        unsafe {
            self.ensure_page_ready(page);
            self.position_pages();
            sys::lv_obj_invalidate(self.home_strip);
        }
    }

    /// QA/snapshot helper: jump directly to a home page or mini app.
    pub fn debug_view(&mut self, view: &str) {
        let lower = view.to_ascii_lowercase();
        if lower == "video" || lower == "videolist" || lower == "video-list" {
            self.open_video_list();
            return;
        }
        let kind = match lower.as_str() {
            "clock" => Some(AppKind::Clock),
            "calendar" => Some(AppKind::Calendar),
            "weather" => Some(AppKind::Weather),
            "calculator" => Some(AppKind::Calculator),
            "music" => Some(AppKind::Music),
            "settings" => Some(AppKind::Settings),
            "files" => Some(AppKind::Files),
            "maps" => Some(AppKind::Maps),
            "playstore" | "play-store" => Some(AppKind::PlayStore),
            "email" => Some(AppKind::Email),
            "notes" => Some(AppKind::Notes),
            "recorder" => Some(AppKind::Recorder),
            "contacts" => Some(AppKind::Contacts),
            "phone" => Some(AppKind::Phone),
            "messages" => Some(AppKind::Messages),
            "chrome" => Some(AppKind::Chrome),
            "camera" => Some(AppKind::Camera),
            "gallery" => Some(AppKind::Gallery),
            "browser" => Some(AppKind::Browser),
            "wallet" => Some(AppKind::Wallet),
            "translate" => Some(AppKind::Translate),
            "radio" => Some(AppKind::Radio),
            "compass" => Some(AppKind::Compass),
            "fitness" => Some(AppKind::Fitness),
            "pump" | "pumphmi" | "pump-hmi" => Some(AppKind::PumpHmi),
            "studio" => Some(AppKind::Studio),
            "simlab" | "sim-lab" | "simulator" => Some(AppKind::Simulator),
            "mcp" | "aimcp" | "ai-mcp" => Some(AppKind::Mcp),
            "quickboot" | "quick-boot" | "boot" => Some(AppKind::QuickBoot),
            "scenarios" => Some(AppKind::Scenarios),
            "device" | "devicemodel" | "device-model" => Some(AppKind::DeviceModel),
            "logic" | "logicir" | "logic-ir" | "ir" => Some(AppKind::LogicIr),
            "fieldbus" => Some(AppKind::Fieldbus),
            "system" | "monitor" => Some(AppKind::Monitor),
            "docs" | "doc" => Some(AppKind::Docs),
            "about" => Some(AppKind::About),
            "templates" | "template" => Some(AppKind::Templates),
            "projects" | "project" => Some(AppKind::Projects),
            "tests" | "test" => Some(AppKind::Tests),
            "deploy" => Some(AppKind::Deploy),
            "bootlog" | "boot-log" => Some(AppKind::BootLog),
            "schemas" | "schema" => Some(AppKind::Schemas),
            "diagnostics" | "diag" => Some(AppKind::Diagnostics),
            _ => None,
        };
        if let Some(kind) = kind {
            self.open_app(kind);
        } else if view.eq_ignore_ascii_case("page1") || view.eq_ignore_ascii_case("tools") {
            self.page = 1;
            self.scroll_x = -PAGE_W;
            self.anim = None;
            unsafe {
                self.ensure_page_ready(1);
                self.position_pages();
            }
        }
    }

    /// Called from the main loop: advances the page-snap animation and the
    /// recorder timer without rebuilding the rest of the UI.
    pub fn tick(&mut self) {
        if let Some(anim) = &self.anim {
            let elapsed = anim.start.elapsed();
            let t = (elapsed.as_secs_f32() / anim.duration.as_secs_f32()).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(3);
            let from = anim.from;
            let to = anim.to;
            let target = anim.target_page;
            self.scroll_x = (from as f32 + (to - from) as f32 * ease).round() as i32;
            if t >= 1.0 {
                self.scroll_x = to;
                self.page = target;
                self.anim = None;
            }
            unsafe {
                self.position_pages();
            }
        }
        if self.screen == Screen::App(AppKind::Recorder) && self.recording {
            if let Some(start) = self.record_started {
                let secs = start.elapsed().as_secs();
                if secs != self.record_elapsed {
                    self.record_elapsed = secs;
                    let text = format!("{:02}:{:02}", (secs / 60).min(99), secs % 60);
                    unsafe {
                        set_label_text(self.recorder_timer_label, &text);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Home page labels
// ---------------------------------------------------------------------------

unsafe fn build_home_labels(page_obj: *mut sys::lv_obj_t, page: usize) {
    unsafe {
        add_label(
            page_obj,
            "9:41",
            &sys::lv_font_montserrat_12,
            0xF4FAFF,
            18,
            6,
            0,
            16,
            Align::Left,
        );
        if page == 0 {
            add_label(
                page_obj,
                "Search EasyHMI tools & docs",
                &sys::lv_font_montserrat_14,
                0x5F707C,
                78,
                43,
                410,
                18,
                Align::Left,
            );
            let temp = add_outlined(
                page_obj,
                "RK3506G",
                &sys::lv_font_montserrat_16,
                0xFFFFFF,
                584,
                34,
                190,
                20,
                Align::Left,
            );
            let _ = temp;
            add_outlined(
                page_obj,
                "EasyHMI Edge",
                &sys::lv_font_montserrat_12,
                0xE6F2FC,
                584,
                55,
                190,
                16,
                Align::Left,
            );
            for (idx, app) in GRID_APPS.iter().enumerate() {
                let (cell_x, _, cell_w, _) = grid_cell_rect(idx);
                let (_, cy) = grid_icon_center(idx);
                add_outlined(
                    page_obj,
                    app.name,
                    &sys::lv_font_montserrat_12,
                    0xFFFFFF,
                    cell_x,
                    cy + 32,
                    cell_w,
                    16,
                    Align::Center,
                );
            }
        } else {
            add_label(
                page_obj,
                "Platform & tools",
                &sys::lv_font_montserrat_16,
                0x2F3D48,
                78,
                41,
                380,
                20,
                Align::Left,
            );
            add_outlined(
                page_obj,
                "RK3506 | Linux 6.1.99",
                &sys::lv_font_montserrat_14,
                0xFFFFFF,
                600,
                42,
                160,
                18,
                Align::Center,
            );

            // Boot profile widget.
            let (_, _, _, _) = CAL_WIDGET_RECT;
            add_label(
                page_obj,
                "1.19s",
                &sys::lv_font_montserrat_32,
                0xFFFFFF,
                20,
                112,
                132,
                40,
                Align::Center,
            );
            add_label(
                page_obj,
                "BOOT",
                &sys::lv_font_montserrat_16,
                0xFFC857,
                20,
                158,
                132,
                20,
                Align::Center,
            );
            add_label(
                page_obj,
                "POWER-ON",
                &sys::lv_font_montserrat_12,
                0xD6E4F5,
                20,
                186,
                132,
                16,
                Align::Center,
            );
            add_label(
                page_obj,
                "Boot profile",
                &sys::lv_font_montserrat_16,
                0xFFFFFF,
                166,
                102,
                150,
                20,
                Align::Left,
            );
            for (i, text) in ["Kernel 6.1.99", "UBI fastmap", "C boot helper"]
                .iter()
                .enumerate()
            {
                add_label(
                    page_obj,
                    text,
                    &sys::lv_font_montserrat_12,
                    0xE4EEF8,
                    182,
                    141 + i as i32 * 26,
                    138,
                    16,
                    Align::Left,
                );
            }

            // Platform stats widget.
            add_label(
                page_obj,
                "14",
                &sys::lv_font_montserrat_40,
                0xFFFFFF,
                430,
                102,
                180,
                48,
                Align::Left,
            );
            add_label(
                page_obj,
                "MCP tools",
                &sys::lv_font_montserrat_16,
                0xE8F3FF,
                432,
                150,
                170,
                20,
                Align::Left,
            );
            add_label(
                page_obj,
                "12 scenarios  |  8 crates",
                &sys::lv_font_montserrat_12,
                0xD6E9FB,
                432,
                176,
                180,
                16,
                Align::Left,
            );
            add_label(
                page_obj,
                "Rust + LVGL 9.6",
                &sys::lv_font_montserrat_12,
                0xB9D6EE,
                432,
                198,
                180,
                16,
                Align::Left,
            );

            // Tools app labels.
            for (idx, app) in TOOLS_APPS.iter().enumerate() {
                let (cell_x, _, cell_w, _) = tools_cell_rect(idx);
                let (_, cy) = tools_icon_center(idx);
                add_outlined(
                    page_obj,
                    app.name,
                    &sys::lv_font_montserrat_12,
                    0xFFFFFF,
                    cell_x,
                    cy + 32,
                    cell_w,
                    16,
                    Align::Center,
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Video list labels
// ---------------------------------------------------------------------------

unsafe fn build_video_list_labels(labels: *mut sys::lv_obj_t, files: &[VideoFile], page: usize) {
    unsafe {
        add_label(
            labels,
            "9:41",
            &sys::lv_font_montserrat_12,
            0x243440,
            18,
            6,
            0,
            16,
            Align::Left,
        );
        add_label(
            labels,
            "Video",
            &sys::lv_font_montserrat_24,
            0x18242E,
            74,
            42,
            300,
            30,
            Align::Left,
        );
        add_label(
            labels,
            "HOME",
            &sys::lv_font_montserrat_12,
            0x18242E,
            696,
            43,
            80,
            18,
            Align::Center,
        );
        add_label(
            labels,
            "TF card videos",
            &sys::lv_font_montserrat_16,
            0x18242E,
            28,
            94,
            300,
            20,
            Align::Left,
        );
        let total = files.len();
        let right = if total == 0 {
            "No video files".to_string()
        } else {
            format!(
                "{} file{}  |  /mnt/sdcard/video",
                total,
                if total == 1 { "" } else { "s" }
            )
        };
        add_label(
            labels,
            &right,
            &sys::lv_font_montserrat_12,
            0x5D6D7C,
            400,
            97,
            372,
            16,
            Align::Right,
        );
        if total == 0 {
            add_label(
                labels,
                "No videos found",
                &sys::lv_font_montserrat_20,
                0x18242E,
                100,
                296,
                600,
                24,
                Align::Center,
            );
            add_label(
                labels,
                "Copy MP4 / MKV / AVI / MJPEG files to /mnt/sdcard/video",
                &sys::lv_font_montserrat_14,
                0x5D6D7C,
                40,
                334,
                720,
                18,
                Align::Center,
            );
        } else {
            let start = page * VIDEO_LIST_PER_PAGE;
            let count = total.saturating_sub(start).min(VIDEO_LIST_PER_PAGE);
            for slot in 0..count {
                let f = &files[start + slot];
                let (_, ry, _, _) = video_list_row_rect(slot);
                add_label(
                    labels,
                    &f.name,
                    &sys::lv_font_montserrat_16,
                    0x18242E,
                    88,
                    ry + 6,
                    650,
                    20,
                    Align::Left,
                );
                let sub = format!("{}  |  {}", f.rel, format_size(f.size));
                add_label(
                    labels,
                    &sub,
                    &sys::lv_font_montserrat_12,
                    0x5D6D7C,
                    88,
                    ry + 27,
                    650,
                    16,
                    Align::Left,
                );
            }
            if total > VIDEO_LIST_PER_PAGE {
                add_label(
                    labels,
                    "<",
                    &sys::lv_font_montserrat_14,
                    0x2F5E8E,
                    VIDEO_LIST_PREV_RECT.0,
                    VIDEO_LIST_PREV_RECT.1 + 1,
                    VIDEO_LIST_PREV_RECT.2,
                    18,
                    Align::Center,
                );
                add_label(
                    labels,
                    ">",
                    &sys::lv_font_montserrat_14,
                    0x2F5E8E,
                    VIDEO_LIST_NEXT_RECT.0,
                    VIDEO_LIST_NEXT_RECT.1 + 1,
                    VIDEO_LIST_NEXT_RECT.2,
                    18,
                    Align::Center,
                );
                let pages = (total + VIDEO_LIST_PER_PAGE - 1) / VIDEO_LIST_PER_PAGE;
                let page_txt = format!("{} / {}", page + 1, pages);
                add_label(
                    labels,
                    &page_txt,
                    &sys::lv_font_montserrat_12,
                    0x5D6D7C,
                    300,
                    420,
                    200,
                    16,
                    Align::Center,
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// App labels
// ---------------------------------------------------------------------------

unsafe fn build_app_labels(
    labels: *mut sys::lv_obj_t,
    kind: AppKind,
    state: &AppRenderState,
    calc: &CalcState,
) -> *mut sys::lv_obj_t {
    unsafe {
        let dark = is_dark_app(kind);
        let fg = if dark { 0xF2F5F9 } else { 0x18242E };
        let sub = if dark { 0x9AA0A6 } else { 0x5D6D7C };
        let time_fg = if dark { 0xEDF1F6 } else { 0x243440 };

        add_label(
            labels,
            "9:41",
            &sys::lv_font_montserrat_12,
            time_fg,
            18,
            6,
            0,
            16,
            Align::Left,
        );
        add_label(
            labels,
            app_title(kind),
            &sys::lv_font_montserrat_24,
            fg,
            74,
            42,
            600,
            30,
            Align::Left,
        );
        add_label(
            labels,
            "HOME",
            &sys::lv_font_montserrat_12,
            fg,
            696,
            43,
            80,
            18,
            Align::Center,
        );

        let mut timer_label = std::ptr::null_mut();
        match kind {
            AppKind::Calendar => {
                add_label(
                    labels,
                    &month_title(state.cal_year, state.cal_month),
                    &sys::lv_font_montserrat_24,
                    fg,
                    80,
                    112,
                    640,
                    30,
                    Align::Center,
                );
                for col in 0..7 {
                    let (x, w) = cal_col_bounds(col);
                    let c = if col == 0 || col == 6 {
                        0xC05A4A
                    } else {
                        0x7B8794
                    };
                    add_label(
                        labels,
                        WEEKDAYS_SHORT[col],
                        &sys::lv_font_montserrat_12,
                        c,
                        x,
                        166,
                        w,
                        16,
                        Align::Center,
                    );
                }
                let first = weekday(state.cal_year, state.cal_month, 1) as usize;
                let days = days_in_month(state.cal_year, state.cal_month) as usize;
                for day in 1..=days {
                    let idx = first + day - 1;
                    let row = idx / 7;
                    let col = idx % 7;
                    if row >= CAL_ROWS {
                        continue;
                    }
                    let (x, y, cw, _) = cal_cell_rect(row, col);
                    let selected = day as u32 == state.cal_selected;
                    let today = state.cal_year == 2026 && state.cal_month == 12 && day == 29;
                    let c = if selected {
                        0xFFFFFF
                    } else if today {
                        0x1A73E8
                    } else if col == 0 || col == 6 {
                        0x9A5A50
                    } else {
                        0x253441
                    };
                    let font = if selected || today {
                        &sys::lv_font_montserrat_16
                    } else {
                        &sys::lv_font_montserrat_14
                    };
                    add_label(
                        labels,
                        &day.to_string(),
                        font,
                        c,
                        x,
                        y + 8,
                        cw,
                        20,
                        Align::Center,
                    );
                }
                let info = format!(
                    "{}  |  No events today",
                    date_label(state.cal_year, state.cal_month, state.cal_selected)
                );
                add_label(
                    labels,
                    &info,
                    &sys::lv_font_montserrat_12,
                    sub,
                    24,
                    CAL_INFO_Y,
                    752,
                    16,
                    Align::Center,
                );
            }
            AppKind::Calculator => {
                let expr_color = if calc.expression.is_empty() {
                    0x767C85
                } else {
                    0x9AA0A6
                };
                add_label(
                    labels,
                    &calc.expression,
                    &sys::lv_font_montserrat_16,
                    expr_color,
                    40,
                    98,
                    720,
                    20,
                    Align::Right,
                );
                let disp_color = if calc.display == "Error" {
                    0xFFB4AB
                } else {
                    0xFFFFFF
                };
                add_label(
                    labels,
                    &calc.display,
                    &sys::lv_font_montserrat_48,
                    disp_color,
                    40,
                    122,
                    720,
                    58,
                    Align::Right,
                );
                for (idx, key) in CALC_KEYS.iter().enumerate() {
                    let (x, y, kw, _) = calc_key_rect(idx);
                    let (_, _, tc) = calc_key_style(idx);
                    let small = key.len() > 2;
                    let font = if small {
                        &sys::lv_font_montserrat_16
                    } else {
                        &sys::lv_font_montserrat_20
                    };
                    add_label(
                        labels,
                        key,
                        font,
                        tc,
                        x,
                        if small { y + 10 } else { y + 8 },
                        kw,
                        24,
                        Align::Center,
                    );
                }
            }
            AppKind::Clock => {
                add_label(
                    labels,
                    "9:41",
                    &sys::lv_font_montserrat_48,
                    fg,
                    386,
                    136,
                    360,
                    56,
                    Align::Left,
                );
                add_label(
                    labels,
                    "Tuesday, 29 December 2026",
                    &sys::lv_font_montserrat_16,
                    if dark { sub } else { 0x4E5E6D },
                    388,
                    194,
                    360,
                    20,
                    Align::Left,
                );
                add_label(
                    labels,
                    "Hefei, China  |  GMT+8",
                    &sys::lv_font_montserrat_12,
                    sub,
                    388,
                    220,
                    360,
                    16,
                    Align::Left,
                );
                add_label(
                    labels,
                    "World clock",
                    &sys::lv_font_montserrat_14,
                    0x18242E,
                    384,
                    278,
                    220,
                    18,
                    Align::Left,
                );
                let cities = ["London", "New York", "Tokyo"];
                let times = ["01:41", "20:41", "10:41"];
                for i in 0..3 {
                    let y = 306 + i as i32 * 34;
                    add_label(
                        labels,
                        cities[i],
                        &sys::lv_font_montserrat_14,
                        0x263441,
                        384,
                        y,
                        240,
                        18,
                        Align::Left,
                    );
                    add_label(
                        labels,
                        times[i],
                        &sys::lv_font_montserrat_16,
                        0x18242E,
                        640,
                        y - 1,
                        110,
                        22,
                        Align::Right,
                    );
                }
            }
            AppKind::Weather => {
                add_label(
                    labels,
                    "Hefei",
                    &sys::lv_font_montserrat_24,
                    0xFFFFFF,
                    44,
                    106,
                    300,
                    30,
                    Align::Left,
                );
                add_label(
                    labels,
                    "24\u{00B0}C",
                    &sys::lv_font_montserrat_48,
                    0xFFFFFF,
                    40,
                    136,
                    300,
                    56,
                    Align::Left,
                );
                add_label(
                    labels,
                    "Sunny",
                    &sys::lv_font_montserrat_16,
                    0xFFFFFF,
                    46,
                    200,
                    300,
                    20,
                    Align::Left,
                );
                add_label(
                    labels,
                    "H:27\u{00B0}  L:18\u{00B0}  Feels like 26\u{00B0}",
                    &sys::lv_font_montserrat_12,
                    0xE3F1FF,
                    46,
                    230,
                    380,
                    16,
                    Align::Left,
                );
                add_label(
                    labels,
                    "Hourly forecast",
                    &sys::lv_font_montserrat_14,
                    0x18242E,
                    40,
                    298,
                    240,
                    18,
                    Align::Left,
                );
                let hours = ["Now", "13:00", "14:00", "15:00", "16:00", "17:00"];
                let temps = [
                    "24\u{00B0}",
                    "25\u{00B0}",
                    "26\u{00B0}",
                    "27\u{00B0}",
                    "26\u{00B0}",
                    "24\u{00B0}",
                ];
                for i in 0..6 {
                    let x = 20 + i as i32 * 760 / 6;
                    let w = (20 + (i as i32 + 1) * 760 / 6) - x;
                    add_label(
                        labels,
                        hours[i],
                        &sys::lv_font_montserrat_12,
                        sub,
                        x,
                        320,
                        w,
                        16,
                        Align::Center,
                    );
                    add_label(
                        labels,
                        temps[i],
                        &sys::lv_font_montserrat_16,
                        0x18242E,
                        x,
                        340,
                        w,
                        22,
                        Align::Center,
                    );
                }
                let forecast = [
                    "Wed  27\u{00B0}/18\u{00B0}",
                    "Thu  26\u{00B0}/17\u{00B0}",
                    "Fri  25\u{00B0}/16\u{00B0}",
                    "Sat  23\u{00B0}/15\u{00B0}",
                    "Sun  24\u{00B0}/16\u{00B0}",
                ];
                for (i, text) in forecast.iter().enumerate() {
                    add_label(
                        labels,
                        text,
                        &sys::lv_font_montserrat_14,
                        0x263441,
                        20 + i as i32 * 152,
                        396,
                        152,
                        20,
                        Align::Center,
                    );
                }
            }
            AppKind::Notes => {
                let notes = [
                    ("Welcome to EasyHMI", "Launcher guide"),
                    ("Shopping list", "Weekend errands"),
                    ("UI review notes", "Dec 29, 2026"),
                ];
                for (i, (title, preview)) in notes.iter().enumerate() {
                    let (_, ry, _, _) = note_row_rect(i);
                    add_label(
                        labels,
                        title,
                        &sys::lv_font_montserrat_16,
                        0x18242E,
                        40,
                        ry + 8,
                        244,
                        20,
                        Align::Left,
                    );
                    add_label(
                        labels,
                        preview,
                        &sys::lv_font_montserrat_12,
                        sub,
                        40,
                        ry + 33,
                        244,
                        16,
                        Align::Left,
                    );
                }
                let (title, meta, body) = match state.notes_selected {
                    1 => (
                        "Shopping list",
                        "Weekend errands  |  5 items",
                        "Coffee beans\nFresh fruit\nUSB-C cable\nNotebook\nGreen tea",
                    ),
                    2 => (
                        "UI review notes",
                        "Dec 29, 2026  |  3 min read",
                        "Calendar and Calculator are now interactive.\nCalculator supports + - * / and percent.\nSwipe left on the home screen to open widgets.\nTap any app icon to open it.",
                    ),
                    _ => (
                        "Welcome to EasyHMI",
                        "Launcher guide  |  2 min read",
                        "This desktop runs fully on RK3506 with LVGL 9.6 and a software renderer.\n\nSwipe left or right on the home screen to switch pages.\n\nTap any icon to open a simulated Android app. Calendar and Calculator are fully interactive.",
                    ),
                };
                add_label(
                    labels,
                    title,
                    &sys::lv_font_montserrat_24,
                    0x18242E,
                    338,
                    114,
                    420,
                    30,
                    Align::Left,
                );
                add_label(
                    labels,
                    meta,
                    &sys::lv_font_montserrat_12,
                    sub,
                    338,
                    150,
                    420,
                    16,
                    Align::Left,
                );
                let body_label = add_label(
                    labels,
                    body,
                    &sys::lv_font_montserrat_14,
                    0x34414D,
                    338,
                    186,
                    420,
                    216,
                    Align::Left,
                );
                sys::lv_obj_set_style_text_line_space(body_label, 8, 0);
            }
            AppKind::Music => {
                add_label(
                    labels,
                    "NOW PLAYING",
                    &sys::lv_font_montserrat_12,
                    0xD81B60,
                    280,
                    112,
                    280,
                    16,
                    Align::Left,
                );
                add_label(
                    labels,
                    "Neon Skyline",
                    &sys::lv_font_montserrat_28,
                    fg,
                    280,
                    134,
                    460,
                    34,
                    Align::Left,
                );
                add_label(
                    labels,
                    "EasyHMI Synthwave",
                    &sys::lv_font_montserrat_16,
                    sub,
                    280,
                    176,
                    460,
                    20,
                    Align::Left,
                );
                add_label(
                    labels,
                    "1:24",
                    &sys::lv_font_montserrat_12,
                    sub,
                    280,
                    238,
                    80,
                    16,
                    Align::Left,
                );
                add_label(
                    labels,
                    "3:18",
                    &sys::lv_font_montserrat_12,
                    sub,
                    660,
                    238,
                    80,
                    16,
                    Align::Right,
                );
                add_label(
                    labels,
                    "UP NEXT",
                    &sys::lv_font_montserrat_12,
                    0xD81B60,
                    300,
                    378,
                    200,
                    16,
                    Align::Left,
                );
                add_label(
                    labels,
                    "Midnight Drive  |  3:42",
                    &sys::lv_font_montserrat_14,
                    0x263441,
                    300,
                    396,
                    420,
                    18,
                    Align::Left,
                );
                add_label(
                    labels,
                    if state.music_playing {
                        "PLAYING"
                    } else {
                        "PAUSED"
                    },
                    &sys::lv_font_montserrat_12,
                    0xD81B60,
                    510,
                    380,
                    200,
                    16,
                    Align::Right,
                );
            }
            AppKind::Settings => {
                add_label(
                    labels,
                    "RK3506G  |  EasyHMI",
                    &sys::lv_font_montserrat_20,
                    fg,
                    104,
                    108,
                    620,
                    24,
                    Align::Left,
                );
                add_label(
                    labels,
                    "Android-style launcher 1.0  |  800x480 DRM/evdev",
                    &sys::lv_font_montserrat_12,
                    sub,
                    104,
                    138,
                    640,
                    16,
                    Align::Left,
                );
                add_label(
                    labels,
                    "Buildroot 2024.02  |  Linux 6.1.118  |  LVGL 9.6.1",
                    &sys::lv_font_montserrat_12,
                    sub,
                    104,
                    160,
                    640,
                    16,
                    Align::Left,
                );
                let rows = ["Wi-Fi", "Bluetooth", "Auto-rotate", "Location"];
                for (i, name) in rows.iter().enumerate() {
                    let (_, ry, _, _) = settings_row_rect(i);
                    let on = state.toggles[i];
                    add_label(
                        labels,
                        name,
                        &sys::lv_font_montserrat_16,
                        fg,
                        40,
                        ry + 13,
                        280,
                        20,
                        Align::Left,
                    );
                    add_label(
                        labels,
                        if on { "On" } else { "Off" },
                        &sys::lv_font_montserrat_14,
                        if on { 0x1A73E8 } else { 0x7C8A98 },
                        596,
                        ry + 14,
                        64,
                        18,
                        Align::Right,
                    );
                }
            }
            AppKind::Recorder => {
                add_label(
                    labels,
                    if state.recording {
                        "Recording"
                    } else {
                        "Ready to record"
                    },
                    &sys::lv_font_montserrat_20,
                    if state.recording { 0xB3261E } else { 0x40505F },
                    100,
                    104,
                    600,
                    24,
                    Align::Center,
                );
                let time_text = format!(
                    "{:02}:{:02}",
                    (state.recording_secs / 60).min(99),
                    state.recording_secs % 60
                );
                timer_label = add_label(
                    labels,
                    &time_text,
                    &sys::lv_font_montserrat_48,
                    fg,
                    100,
                    134,
                    600,
                    56,
                    Align::Center,
                );
                add_label(
                    labels,
                    "Tap the button to start or stop",
                    &sys::lv_font_montserrat_12,
                    sub,
                    100,
                    360,
                    600,
                    16,
                    Align::Center,
                );
                add_label(
                    labels,
                    "Simulated capture  |  saved to /root/recordings",
                    &sys::lv_font_montserrat_12,
                    0x8794A2,
                    100,
                    382,
                    600,
                    16,
                    Align::Center,
                );
            }
            AppKind::Files => {
                add_label(
                    labels,
                    "Internal storage",
                    &sys::lv_font_montserrat_14,
                    0x18242E,
                    40,
                    106,
                    300,
                    18,
                    Align::Left,
                );
                add_label(
                    labels,
                    "34.6 MB used of 97 MB",
                    &sys::lv_font_montserrat_12,
                    sub,
                    400,
                    108,
                    360,
                    16,
                    Align::Right,
                );
                add_label(
                    labels,
                    "Free 62.4 MB  |  64% available",
                    &sys::lv_font_montserrat_12,
                    sub,
                    40,
                    146,
                    360,
                    16,
                    Align::Left,
                );
                let names = ["Documents", "Downloads", "Pictures", "Music", "recordings"];
                let metas = [
                    "12 items  |  4.2 MB",
                    "8 items  |  18.7 MB",
                    "24 items  |  9.1 MB",
                    "15 items  |  2.6 MB",
                    "0 items  |  0 B",
                ];
                for i in 0..5 {
                    let y = 190 + i as i32 * 46;
                    add_label(
                        labels,
                        names[i],
                        &sys::lv_font_montserrat_16,
                        0x18242E,
                        82,
                        y + 8,
                        300,
                        20,
                        Align::Left,
                    );
                    add_label(
                        labels,
                        metas[i],
                        &sys::lv_font_montserrat_12,
                        sub,
                        480,
                        y + 11,
                        280,
                        16,
                        Align::Right,
                    );
                }
            }
            AppKind::Maps => {
                add_label(
                    labels,
                    "Hefei, Anhui",
                    &sys::lv_font_montserrat_14,
                    0x263441,
                    40,
                    110,
                    250,
                    18,
                    Align::Left,
                );
                add_label(
                    labels,
                    "Hefei University of Technology",
                    &sys::lv_font_montserrat_20,
                    0x18242E,
                    40,
                    364,
                    600,
                    24,
                    Align::Left,
                );
                add_label(
                    labels,
                    "193 Xiyou Road, Hefei  |  12 min drive",
                    &sys::lv_font_montserrat_12,
                    sub,
                    40,
                    396,
                    600,
                    16,
                    Align::Left,
                );
                add_label(
                    labels,
                    "Route",
                    &sys::lv_font_montserrat_14,
                    0xFFFFFF,
                    660,
                    379,
                    96,
                    18,
                    Align::Center,
                );
            }
            _ => {
                let (title, subtitle, desc, accent) = generic_app_text(kind);
                add_label(
                    labels,
                    title,
                    &sys::lv_font_montserrat_28,
                    fg,
                    100,
                    266,
                    600,
                    34,
                    Align::Center,
                );
                add_label(
                    labels,
                    subtitle,
                    &sys::lv_font_montserrat_16,
                    sub,
                    100,
                    302,
                    600,
                    20,
                    Align::Center,
                );
                let desc_label = add_label(
                    labels,
                    desc,
                    &sys::lv_font_montserrat_14,
                    0x4E5E6D,
                    100,
                    324,
                    600,
                    58,
                    Align::Center,
                );
                sys::lv_obj_set_style_text_line_space(desc_label, 2, 0);
                add_label(
                    labels,
                    "EASYHMI PROJECT MODULE",
                    &sys::lv_font_montserrat_12,
                    accent,
                    280,
                    393,
                    240,
                    16,
                    Align::Center,
                );
            }
        }
        timer_label
    }
}
