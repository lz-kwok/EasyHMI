mod render;
mod ui;

use render::{Fx, Renderer, CELL};
use rs_lvgl::sys;
use snake_core::{Game, Phase};
use std::ffi::CString;
use std::fs;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ui::{take_events, Ui, UiEvent};

const BEST_FILE: &str = "/root/.neon_snake_best";

fn load_best() -> u32 {
    fs::read_to_string(BEST_FILE)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn save_best(best: u32) {
    let _ = fs::write(BEST_FILE, best.to_string());
}

fn seed_from_time() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x1234_5678);
    nanos ^ ((std::process::id() as u64) << 32) | 0x9E37_79B9
}


fn cell_center(cell: (i32, i32)) -> (f32, f32) {
    (
        cell.0 as f32 * CELL as f32 + CELL as f32 * 0.5,
        cell.1 as f32 * CELL as f32 + CELL as f32 * 0.5,
    )
}

fn main() {
    let max_seconds: Option<f32> = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| *v > 0.0);

    rs_lvgl::init();

    let drm_path = CString::new("/dev/dri/card0").unwrap();
    let disp = unsafe { sys::lv_linux_drm_create() };
    assert!(!disp.is_null(), "lv_linux_drm_create failed");
    let rc = unsafe { sys::lv_linux_drm_set_file(disp, drm_path.as_ptr(), -1) };
    assert_eq!(
        rc,
        sys::lv_result_t_LV_RESULT_OK,
        "lv_linux_drm_set_file failed"
    );

    let ev_path = CString::new("/dev/input/event0").unwrap();
    let indev = unsafe {
        sys::lv_evdev_create(sys::lv_indev_type_t_LV_INDEV_TYPE_POINTER, ev_path.as_ptr())
    };
    assert!(!indev.is_null(), "lv_evdev_create failed");
    unsafe {
        let timer = sys::lv_indev_get_read_timer(indev);
        if !timer.is_null() {
            sys::lv_timer_set_period(timer, 8);
        }
    }

    let scr = unsafe { sys::lv_display_get_screen_active(disp) };
    let mut ui = unsafe { Ui::new(scr) };
    let seed = seed_from_time();
    let mut game = Game::new(seed, load_best());
    let renderer = Renderer::new();
    let mut fx = Fx::new(seed ^ 0xD1B5_4A32_D192_ED03);

    if std::env::var("NEON_SNAKE_STATE").map(|v| v == "play").unwrap_or(false) {
        game.primary_action();
    }
    {
        let time = 0.0;
        renderer.draw(ui.buffer_mut(), &game, time, &fx);
        ui.invalidate_canvas();
        ui.refresh(&game);
    }
    if let Ok(path) = std::env::var("NEON_SNAKE_SNAPSHOT") {
        unsafe {
            sys::lv_timer_handler();
            dump_snapshot(scr, &path);
            rs_lvgl::deinit();
        }
        return;
    }

    let started = Instant::now();
    let mut quit = false;
    let mut last = started;
    let mut last_render = started - Duration::from_millis(100);
    println!("NEON SNAKE started (800x480 DRM/evdev)");

    loop {
        let now = Instant::now();
        let dt = now.duration_since(last);
        last = now;
        let dt_ms = dt.as_millis().min(250) as u32;
        let dt_sec = dt.as_secs_f32().min(0.25);
        let elapsed = now.duration_since(started).as_secs_f32();

        for ev in take_events() {
            match ev {
                UiEvent::Direction(d) => game.queue_direction(d),
                UiEvent::PrimaryAction => game.primary_action(),
                UiEvent::Home => quit = true,
            }
        }
        if quit {
            break;
        }

        let prev_phase = game.phase;
        let prev_score = game.score;
        let prev_food = game.food;
        let prev_head = game.snake[0];

        game.update(dt_ms);

        if game.score > prev_score {
            let (cx, cy) = cell_center(prev_food);
            fx.spawn_eat(cx, cy);
        }
        if prev_phase == Phase::Playing && game.phase == Phase::GameOver {
            let (cx, cy) = cell_center(prev_head);
            fx.spawn_crash(cx, cy);
            save_best(game.best);
        }
        fx.update(dt_sec);

        if now.duration_since(last_render) >= Duration::from_millis(33) {
            renderer.draw(ui.buffer_mut(), &game, elapsed, &fx);
            ui.invalidate_canvas();
            last_render = now;
        }
        ui.refresh(&game);

        unsafe {
            sys::lv_timer_handler();
        }

        if let Some(limit) = max_seconds {
            if elapsed >= limit {
                break;
            }
        }
        thread::sleep(Duration::from_millis(3));
    }

    // Leave the last frame intact for a short moment before teardown.
    thread::sleep(Duration::from_millis(120));
    unsafe {
        rs_lvgl::deinit();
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
