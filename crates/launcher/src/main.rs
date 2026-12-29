mod render;
mod ui;

use rs_lvgl::sys;
use std::ffi::CString;
use std::process::Command;
use std::thread;
use std::time::Duration;
use ui::{take_events, Ui, UiEvent};

const GAME_PATHS: [&str; 2] = ["/usr/bin/neon-snake", "/usr/bin/angry-birds"];
const GAME_NAMES: [&str; 2] = ["NEON SNAKE", "ANGRY BIRDS"];

fn main() {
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
            sys::lv_evdev_create(
                sys::lv_indev_type_t_LV_INDEV_TYPE_POINTER,
                ev_path.as_ptr(),
            )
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

        let scr = unsafe { sys::lv_display_get_screen_active(disp) };
        let mut ui = unsafe { Ui::new(scr) };
        ui.render_previews();
        println!("EASYHMI LAUNCHER panel ready");
        if let Ok(path) = std::env::var("EASYHMI_SNAPSHOT") {
            unsafe {
                sys::lv_timer_handler();
                dump_snapshot(scr, &path);
                rs_lvgl::deinit();
            }
            return;
        }

        let mut selection: Option<usize> = None;
        while selection.is_none() {
            for ev in take_events() {
                match ev {
                    UiEvent::Select(idx) => {
                        selection = Some(idx);
                        break;
                    }
                }
            }
            unsafe {
                sys::lv_timer_handler();
            }
            thread::sleep(Duration::from_millis(8));
        }

        let idx = selection.unwrap();
        println!("Launching {} ({})", GAME_NAMES[idx], GAME_PATHS[idx]);

        // Release DRM Master / LVGL before transferring ownership to the game process.
        unsafe {
            rs_lvgl::deinit();
        }
        drop(ui);

        let status = Command::new(GAME_PATHS[idx]).status();
        match status {
            Ok(st) => println!("{} exited: {:?}", GAME_NAMES[idx], st.code()),
            Err(e) => eprintln!("Failed to launch {}: {e}", GAME_PATHS[idx]),
        }
        thread::sleep(Duration::from_millis(200));
        // Loop re-initializes LVGL/DRM and shows the panel again.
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
