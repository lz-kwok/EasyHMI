mod render;
mod ui;

use angry_core::{AngryGame, GameEvent, SLING_ANCHOR};
use render::{Fx, Renderer};
use rs_lvgl::sys;
use std::ffi::CString;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ui::{take_events, Ui, UiEvent};

fn seed_from_time() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x1234_5678);
    nanos ^ ((std::process::id() as u64) << 32) | 0x9E37_79B9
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
        sys::lv_evdev_create(
            sys::lv_indev_type_t_LV_INDEV_TYPE_POINTER,
            ev_path.as_ptr(),
        )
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
    let mut game = AngryGame::new();
    let renderer = Renderer::new();
    let mut fx = Fx::new(seed_from_time() ^ 0xD1B5_4A32_D192_ED03);

    // Optional debug state for snapshot/AI verification (does not affect normal play).
    if let Ok(state) = std::env::var("NEON_BIRDS_STATE") {
        game.primary_action(); // Intro -> Aiming
        if state == "drag" {
            let _ = game.pointer_down(SLING_ANCHOR.0, SLING_ANCHOR.1);
            game.drag_to(SLING_ANCHOR.0 - 52.0, SLING_ANCHOR.1 + 34.0);
        } else if state == "flying" {
            let _ = game.pointer_down(SLING_ANCHOR.0, SLING_ANCHOR.1);
            game.drag_to(SLING_ANCHOR.0 - 52.0, SLING_ANCHOR.1 + 34.0);
            game.pointer_up(game.bird.x, game.bird.y);
            for _ in 0..35 {
                game.update(16);
            }
            for ev in game.drain_events() {
                match ev {
                    GameEvent::Impact { x, y, strength } => fx.spawn_impact(x, y, strength),
                    GameEvent::BlockDestroyed { x, y, mat } => fx.spawn_block(x, y, mat),
                    GameEvent::PigDestroyed { x, y } => fx.spawn_pig(x, y),
                    _ => {}
                }
            }
        }
    }

    {
        renderer.draw(ui.buffer_mut(), &game, 0.0, &fx);
        ui.invalidate_canvas();
        ui.refresh(&game);
        if let Ok(path) = std::env::var("NEON_BIRDS_SNAPSHOT") {
            unsafe { dump_snapshot(scr, &path) };
            unsafe { rs_lvgl::deinit() };
            return;
        }
    }

    let started = Instant::now();
    let mut quit = false;
    let mut last = started;
    let mut last_render = started - Duration::from_millis(100);
    println!("ANGRY BIRDS started (800x480 DRM/evdev)");

    loop {
        let now = Instant::now();
        let dt = now.duration_since(last);
        last = now;
        let dt_ms = dt.as_millis().min(250) as u32;
        let dt_sec = dt.as_secs_f32().min(0.25);
        let elapsed = now.duration_since(started).as_secs_f32();

        for ev in take_events() {
            match ev {
                UiEvent::PointerDown(x, y) => {
                    game.pointer_down(x, y);
                }
                UiEvent::PointerMove(x, y) => game.pointer_move(x, y),
                UiEvent::PointerUp(x, y) => game.pointer_up(x, y),
                UiEvent::Restart => game.restart_level(),
                UiEvent::PrimaryAction => game.primary_action(),
                UiEvent::Home => quit = true,
            }
        }
        if quit {
            break;
        }

        game.update(dt_ms);
        for ev in game.drain_events() {
            match ev {
                GameEvent::BirdLaunched { x, y, vx, vy } => {
                    let _ = (x, y, vx, vy);
                }
                GameEvent::BlockDestroyed { x, y, mat } => fx.spawn_block(x, y, mat),
                GameEvent::PigDestroyed { x, y } => fx.spawn_pig(x, y),
                GameEvent::Impact { x, y, strength } => fx.spawn_impact(x, y, strength),
                GameEvent::LevelClear { .. } => {}
                GameEvent::LevelFailed => {}
                GameEvent::NextBird => {}
                GameEvent::NextLevel => {}
            }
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
