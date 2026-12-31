mod calc;
mod calendar;
mod render;
mod ui;

use rs_lvgl::sys;
use std::ffi::CString;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::process::Command;
use std::thread;
use std::time::Duration;
use ui::{LaunchAction, Ui, UiEvent, take_events};

const GAME_PATHS: [&str; 4] = [
    "/usr/bin/neon-snake",
    "/usr/bin/angry-birds",
    "/usr/bin/easyhmi-video",
    "/usr/bin/pump-hmi",
];
const GAME_NAMES: [&str; 4] = ["NEON SNAKE", "ANGRY BIRDS", "VIDEO PLAYER", "PUMP HMI"];
const GAME_VIDEO: usize = 2;

fn main() {
    let timing = std::env::var_os("EASYHMI_TIMING").is_some();
    let t_start = std::time::Instant::now();
    let mut return_page = 0usize;
    let mut start_video_list = false;
    let mut first_frame_signaled = false;
    loop {
        rs_lvgl::init();

        let drm_path = CString::new("/dev/dri/card0").unwrap();
        let disp = unsafe { sys::lv_linux_drm_create() };
        if disp.is_null() {
            eprintln!("lv_linux_drm_create failed");
            std::process::exit(1);
        }
        let rc = unsafe { sys::lv_linux_drm_set_file(disp, drm_path.as_ptr(), -1) };
        if rc != sys::lv_result_t_LV_RESULT_OK {
            eprintln!("lv_linux_drm_set_file failed: {rc}");
            std::process::exit(1);
        }

        let ev_path = CString::new("/dev/input/event0").unwrap();
        let indev = unsafe {
            sys::lv_evdev_create(sys::lv_indev_type_t_LV_INDEV_TYPE_POINTER, ev_path.as_ptr())
        };
        if indev.is_null() {
            eprintln!("lv_evdev_create failed");
            std::process::exit(1);
        }
        unsafe {
            let timer = sys::lv_indev_get_read_timer(indev);
            if !timer.is_null() {
                sys::lv_timer_set_period(timer, 8);
            }
        }

        if timing { eprintln!("TIMING drm_evdev={:?}", t_start.elapsed()); }
        let scr = unsafe { sys::lv_display_get_screen_active(disp) };
        let mut ui = unsafe { Ui::new(scr) };
        if timing { eprintln!("TIMING ui_new={:?}", t_start.elapsed()); }
        if return_page != 0 {
            ui.set_page(return_page);
            println!("EASYHMI LAUNCHER restored page {}", return_page);
        }
        if start_video_list {
            ui.open_video_list();
            println!("EASYHMI LAUNCHER restored video list");
        }
        if let Ok(view) = std::env::var("EASYHMI_VIEW") {
            ui.debug_view(&view);
        }

        // Force the first frame to DRM before building any deferred pages/apps.
        unsafe {
            sys::lv_obj_invalidate(scr);
            sys::lv_refr_now(disp);
        }
        if timing { eprintln!("TIMING first_refr={:?}", t_start.elapsed()); }
        if !first_frame_signaled {
            first_frame_signaled = true;
            signal_first_frame();
        }
        println!("EASYHMI LAUNCHER Android-style home ready");
        if let Ok(path) = std::env::var("EASYHMI_SNAPSHOT") {
            if let Ok(script) = std::env::var("EASYHMI_QA_TAPS") {
                run_qa_script(&mut ui, &script);
            }
            unsafe {
                sys::lv_timer_handler();
                dump_snapshot(scr, &path);
                rs_lvgl::deinit();
            }
            return;
        }

        let mut selection: Option<LaunchAction> = None;
        while selection.is_none() {
            for ev in take_events() {
                match ev {
                    UiEvent::PointerDown(x, y) => ui.pointer_down(x, y),
                    UiEvent::PointerMove(x, y) => ui.pointer_move(x, y),
                    UiEvent::PointerUp(x, y) => {
                        selection = ui.pointer_up(x, y);
                        if selection.is_some() {
                            break;
                        }
                    }
                }
            }
            if selection.is_some() {
                break;
            }
            unsafe {
                sys::lv_timer_handler();
            }
            ui.tick();
            thread::sleep(Duration::from_millis(8));
        }

        let launch = selection.unwrap();
        let idx = launch.index;
        return_page = ui.current_page();
        start_video_list = ui.in_video_list();
        if let Some(arg) = &launch.arg {
            println!(
                "Launching {} ({}) from page {} file={}",
                GAME_NAMES[idx], GAME_PATHS[idx], return_page, arg
            );
        } else {
            println!(
                "Launching {} ({}) from page {}",
                GAME_NAMES[idx], GAME_PATHS[idx], return_page
            );
        }

        // Release DRM Master / LVGL before transferring ownership to the child process.
        unsafe {
            rs_lvgl::deinit();
        }
        drop(ui);

        let mut cmd = Command::new(GAME_PATHS[idx]);
        if let Some(arg) = launch.arg {
            cmd.arg(arg);
        }
        let status = cmd.status();
        match status {
            Ok(st) => {
                println!("{} exited: {:?}", GAME_NAMES[idx], st.code());
                // Video player exit code 42 means the in-player HOME button was pressed.
                if idx == GAME_VIDEO && st.code() == Some(42) {
                    return_page = 0;
                    start_video_list = false;
                }
            }
            Err(e) => eprintln!("Failed to launch {}: {e}", GAME_PATHS[idx]),
        }
        thread::sleep(Duration::from_millis(200));
        // Loop re-initializes LVGL/DRM and restores the previous page or video list.
    }
}

fn signal_first_frame() {
    if let Ok(path) = std::env::var("EASYHMI_READY_FIFO") {
        // O_NONBLOCK avoids hanging the launcher if the boot-script reader timed out.
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(0o4000)
            .open(path)
        {
            let _ = file.write_all(b"first-frame\n");
        }
    }
}

/// QA helper for snapshot mode: replay synthetic taps/swipes before rendering.
/// Format: `tap,x,y;swipe,x1,y1,x2,y2;wait,ms` (steps separated by `;`).
fn run_qa_script(ui: &mut Ui, script: &str) {
    for step in script.split(';') {
        let parts: Vec<&str> = step.trim().split(',').map(str::trim).collect();
        if parts.is_empty() {
            continue;
        }
        let num = |i: usize| -> Option<i32> { parts.get(i).and_then(|s| s.parse::<i32>().ok()) };
        match parts[0] {
            "tap" => {
                if let (Some(x), Some(y)) = (num(1), num(2)) {
                    ui.pointer_down(x, y);
                    let _ = ui.pointer_up(x, y);
                }
            }
            "swipe" => {
                if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (num(1), num(2), num(3), num(4)) {
                    ui.pointer_down(x1, y1);
                    for k in 1..=10 {
                        let x = x1 + (x2 - x1) * k / 10;
                        let y = y1 + (y2 - y1) * k / 10;
                        ui.pointer_move(x, y);
                        std::thread::sleep(Duration::from_millis(8));
                    }
                    let _ = ui.pointer_up(x2, y2);
                    for _ in 0..30 {
                        ui.tick();
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
            }
            "wait" => {
                if let Some(ms) = num(1) {
                    for _ in 0..(ms / 20).max(1) {
                        ui.tick();
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
            }
            _ => {}
        }
    }
    for _ in 0..8 {
        ui.tick();
        std::thread::sleep(Duration::from_millis(10));
    }
}

unsafe fn dump_snapshot(scr: *mut sys::lv_obj_t, path: &str) {
    unsafe {
        sys::lv_obj_update_layout(scr);
        let buf = sys::lv_snapshot_take(scr, sys::lv_color_format_t_LV_COLOR_FORMAT_RGB888);
        if buf.is_null() {
            eprintln!("snapshot failed");
            return;
        }
        let w = (*buf).header.w();
        let h = (*buf).header.h();
        let stride = (*buf).header.stride();
        let data = std::slice::from_raw_parts((*buf).data, (stride * h) as usize);
        let mut ppm = Vec::with_capacity((w * h * 3 + 32) as usize);
        ppm.extend_from_slice(format!("P6\n{} {}\n255\n", w, h).as_bytes());
        for y in 0..h {
            let row = &data[(y * stride) as usize..((y * stride) + w * 3) as usize];
            for px in row.chunks_exact(3) {
                ppm.push(px[2]);
                ppm.push(px[1]);
                ppm.push(px[0]);
            }
        }
        let _ = std::fs::write(path, ppm);
        println!("snapshot saved {}x{} stride={} -> {}", w, h, stride, path);
        sys::lv_draw_buf_destroy(buf);
    }
}
