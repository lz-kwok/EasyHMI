//! RK3506 vertical-slice HMI: industrial RTU pump controller rendered with LVGL
//! from the same platform-independent IR used by the PC simulator.

use easyhmi_ir::IrProject;
use easyhmi_runtime_core::Runtime;
use easyhmi_sim::{run_scenario, Scenario};
use rs_lvgl::sys;
use serde_json::json;
use std::ffi::CString;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

const IR_JSON: &str = include_str!("../../../examples/pump_rtu/generated/ir.json");
const SCENARIO_START_STOP: &str = include_str!("../../../examples/pump_rtu/scenarios/start_stop.json");
const SCENARIO_OVERPRESSURE: &str = include_str!("../../../examples/pump_rtu/scenarios/overpressure_fault.json");
const SCENARIO_PARAMETER_LIMITS: &str = include_str!("../../../examples/pump_rtu/scenarios/parameter_limits.json");
const SCENARIO_COMM_LOSS: &str = include_str!("../../../examples/pump_rtu/scenarios/comm_loss.json");
const SCENARIO_ALARM_RECOVERY: &str = include_str!("../../../examples/pump_rtu/scenarios/alarm_recovery.json");
const SCENARIO_MODBUS_FAULTS: &str = include_str!("../../../examples/pump_rtu/scenarios/modbus_faults.json");
const SCENARIO_LOCAL_IO: &str = include_str!("../../../examples/pump_rtu/scenarios/local_io.json");
const SCENARIO_SENSOR_NOISE: &str = include_str!("../../../examples/pump_rtu/scenarios/sensor_noise.json");
const SCENARIO_MODBUS_TCP_FAULTS: &str = include_str!("../../../examples/pump_rtu/scenarios/modbus_tcp_faults.json");
const SCENARIO_CAN_BUS: &str = include_str!("../../../examples/pump_rtu/scenarios/can_bus.json");
const SCENARIO_ADC_PWM: &str = include_str!("../../../examples/pump_rtu/scenarios/adc_pwm.json");
const SCENARIO_WATCHDOG_RESTART: &str = include_str!("../../../examples/pump_rtu/scenarios/watchdog_restart.json");
const COMMANDS: [&str; 4] = ["start", "stop", "acknowledge_alarm", "reset_fault"];

static PENDING_CMD: AtomicI32 = AtomicI32::new(-1);

struct UiHandles {
    state_label: *mut sys::lv_obj_t,
    pressure_label: *mut sys::lv_obj_t,
    temperature_label: *mut sys::lv_obj_t,
    flow_label: *mut sys::lv_obj_t,
    alarm_label: *mut sys::lv_obj_t,
    command_label: *mut sys::lv_obj_t,
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| CString::new("").unwrap())
}

unsafe fn add_label(
    parent: *mut sys::lv_obj_t,
    text: &str,
    font: *const sys::lv_font_t,
    color: u32,
    x: i32,
    y: i32,
    w: i32,
) -> *mut sys::lv_obj_t {
    unsafe {
        let label = sys::lv_label_create(parent);
        let c = cstr(text);
        sys::lv_label_set_text(label, c.as_ptr());
        sys::lv_obj_set_style_text_font(label, font, 0);
        sys::lv_obj_set_style_text_color(label, sys::lv_color_hex(color), 0);
        sys::lv_obj_set_pos(label, x, y);
        if w > 0 {
            sys::lv_obj_set_width(label, w);
        }
        label
    }
}

unsafe extern "C" fn button_cb(ev: *mut sys::lv_event_t) {
    let code = unsafe { sys::lv_event_get_code(ev) };
    if code == sys::lv_event_code_t_LV_EVENT_CLICKED {
        let idx = unsafe { sys::lv_event_get_user_data(ev) } as usize as i32;
        PENDING_CMD.store(idx, Ordering::SeqCst);
    }
}

unsafe fn add_button(scr: *mut sys::lv_obj_t, text: &str, x: i32, idx: i32) -> *mut sys::lv_obj_t {
    unsafe {
        let btn = sys::lv_button_create(scr);
        sys::lv_obj_set_pos(btn, x, 392);
        sys::lv_obj_set_size(btn, 170, 56);
        let c = cstr(text);
        let label = sys::lv_label_create(btn);
        sys::lv_label_set_text(label, c.as_ptr());
        sys::lv_obj_set_style_text_font(label, &sys::lv_font_montserrat_20, 0);
        sys::lv_obj_center(label);
        sys::lv_obj_add_event_cb(
            btn,
            Some(button_cb),
            sys::lv_event_code_t_LV_EVENT_CLICKED,
            idx as usize as *mut std::ffi::c_void,
        );
        btn
    }
}

unsafe fn set_text(label: *mut sys::lv_obj_t, text: &str) {
    unsafe {
        if label.is_null() {
            return;
        }
        let c = cstr(text);
        sys::lv_label_set_text(label, c.as_ptr());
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
        println!("snapshot saved {}x{} -> {}", w, h, path);
        sys::lv_draw_buf_destroy(buf);
    }
}

fn fmt_value(v: Option<&serde_json::Value>, unit: &str) -> String {
    let text = match v {
        Some(serde_json::Value::Number(n)) => format!("{:.2}", n.as_f64().unwrap_or(0.0)),
        Some(serde_json::Value::Bool(b)) => if *b { "ON".into() } else { "OFF".into() },
        Some(v) => v.to_string(),
        None => "--".into(),
    };
    if unit.is_empty() { text } else { format!("{text} {unit}") }
}

fn scenario_text(name: &str) -> Option<&'static str> {
    match name {
        "start_stop" => Some(SCENARIO_START_STOP),
        "overpressure_fault" => Some(SCENARIO_OVERPRESSURE),
        "parameter_limits" => Some(SCENARIO_PARAMETER_LIMITS),
        "comm_loss" => Some(SCENARIO_COMM_LOSS),
        "alarm_recovery" => Some(SCENARIO_ALARM_RECOVERY),
        "modbus_faults" => Some(SCENARIO_MODBUS_FAULTS),
        "local_io" => Some(SCENARIO_LOCAL_IO),
        "sensor_noise" => Some(SCENARIO_SENSOR_NOISE),
        "modbus_tcp_faults" => Some(SCENARIO_MODBUS_TCP_FAULTS),
        "can_bus" => Some(SCENARIO_CAN_BUS),
        "adc_pwm" => Some(SCENARIO_ADC_PWM),
        "watchdog_restart" => Some(SCENARIO_WATCHDOG_RESTART),
        _ => None,
    }
}

fn maybe_run_self_test() -> Option<i32> {
    if let Ok(name) = std::env::var("EASYHMI_RECORD") {
        let Some(text) = scenario_text(&name) else {
            eprintln!("unknown EASYHMI_RECORD scenario: {name}");
            return Some(2);
        };
        let ir: IrProject = serde_json::from_str(IR_JSON).expect("embedded IR JSON");
        let scenario: Scenario = serde_json::from_str(text).expect("embedded scenario JSON");
        let recording = easyhmi_sim::record::record_scenario(&ir, "pump_rtu", &scenario, 0);
        println!(
            "{}",
            serde_json::to_string_pretty(&recording).unwrap_or_default()
        );
        return Some(if recording.expected.ok { 0 } else { 1 });
    }
    let name = std::env::var("EASYHMI_SELF_TEST").ok()?;
    let Some(text) = scenario_text(&name) else {
        eprintln!("unknown EASYHMI_SELF_TEST scenario: {name}");
        return Some(2);
    };
    let ir: IrProject = serde_json::from_str(IR_JSON).expect("embedded IR JSON");
    let scenario: Scenario = serde_json::from_str(text).expect("embedded scenario JSON");
    let result = run_scenario(&ir, &scenario);
    println!(
        "{}",
        serde_json::to_string_pretty(&result).unwrap_or_default()
    );
    Some(if result.ok { 0 } else { 1 })
}

fn main() {
    if let Some(code) = maybe_run_self_test() {
        std::process::exit(code);
    }
    let timing = std::env::var_os("EASYHMI_TIMING").is_some();
    let t0 = Instant::now();
    let ir: IrProject = serde_json::from_str(IR_JSON).expect("embedded IR JSON");
    let mut runtime = Runtime::new(&ir);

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
    let indev = unsafe { sys::lv_evdev_create(sys::lv_indev_type_t_LV_INDEV_TYPE_POINTER, ev_path.as_ptr()) };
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
    unsafe {
        sys::lv_obj_set_style_bg_color(scr, sys::lv_color_hex(0x0B1220), 0);
        sys::lv_obj_set_style_bg_opa(scr, 255, 0);
        sys::lv_obj_set_style_pad_all(scr, 0, 0);
        sys::lv_obj_set_style_border_width(scr, 0, 0);
        add_label(scr, "PUMP CONTROLLER  ·  PumpRTU-100", &sys::lv_font_montserrat_24, 0xF4FAFF, 28, 24, 740);
        add_label(scr, "STATE", &sys::lv_font_montserrat_16, 0x7DD3FC, 28, 86, 200);
        add_label(scr, "PRESSURE", &sys::lv_font_montserrat_16, 0x7DD3FC, 28, 168, 200);
        add_label(scr, "TEMPERATURE", &sys::lv_font_montserrat_16, 0x7DD3FC, 420, 168, 220);
        add_label(scr, "FLOW", &sys::lv_font_montserrat_16, 0x7DD3FC, 28, 250, 200);
        add_label(scr, "ALARMS", &sys::lv_font_montserrat_16, 0x7DD3FC, 28, 318, 200);
    }
    let state_label = unsafe { add_label(scr, "stopped", &sys::lv_font_montserrat_32, 0xFFFFFF, 28, 108, 740) };
    let pressure_label = unsafe { add_label(scr, "0.10 MPa", &sys::lv_font_montserrat_28, 0x86EFAC, 28, 190, 360) };
    let temperature_label = unsafe { add_label(scr, "25.00 C", &sys::lv_font_montserrat_28, 0xFDE68A, 420, 190, 350) };
    let flow_label = unsafe { add_label(scr, "0.00 m3/h", &sys::lv_font_montserrat_28, 0x93C5FD, 28, 272, 360) };
    let alarm_label = unsafe { add_label(scr, "none", &sys::lv_font_montserrat_20, 0xFCA5A5, 28, 340, 740) };
    let command_label = unsafe { add_label(scr, "cmd: -", &sys::lv_font_montserrat_16, 0x94A3B8, 420, 86, 350) };
    unsafe {
        add_button(scr, "START", 20, 0);
        add_button(scr, "STOP", 210, 1);
        add_button(scr, "ACK", 400, 2);
        add_button(scr, "RESET", 590, 3);
    }
    if timing {
        eprintln!("TIMING pump_ui_ready={:?}", t0.elapsed());
    }

    let snapshot = std::env::var("EASYHMI_SNAPSHOT").ok();
    let auto_demo = std::env::var_os("EASYHMI_AUTO_DEMO").is_some();
    let auto_exit_ms: u64 = std::env::var("EASYHMI_AUTO_EXIT_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut pressure = runtime.property("pressure").and_then(|v| v.as_f64()).unwrap_or(0.1);
    let mut temperature = runtime.property("temperature").and_then(|v| v.as_f64()).unwrap_or(25.0);
    let mut flow = runtime.property("flow").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let mut last_ms = 0u64;
    let mut last_plant_ms = 0u64;
    let mut started_demo = false;
    let mut last_logged_state = runtime.state().to_string();
    let ui = UiHandles {
        state_label,
        pressure_label,
        temperature_label,
        flow_label,
        alarm_label,
        command_label,
    };

    if let Some(path) = snapshot {
        unsafe {
            sys::lv_timer_handler();
            dump_snapshot(scr, &path);
            rs_lvgl::deinit();
        }
        return;
    }

    loop {
        let elapsed_ms = t0.elapsed().as_millis() as u64;
        if auto_demo && !started_demo && elapsed_ms >= 100 {
            started_demo = true;
            let out = runtime.execute_command("start");
            eprintln!("AUTO start: {out:?}");
        }
        if runtime.now_ms() < elapsed_ms {
            if let Err(e) = runtime.advance_to(elapsed_ms) {
                eprintln!("runtime advance error: {e}");
            }
        }
        if elapsed_ms.saturating_sub(last_plant_ms) >= 100 {
            last_plant_ms = elapsed_ms;
            let running = runtime.property("pump_running").and_then(|v| v.as_bool()).unwrap_or(false);
            if running {
                pressure = (pressure + 0.08).min(2.0);
                flow = (flow + 1.5).min(20.0);
                temperature += 0.4;
            } else {
                pressure = (pressure - 0.15).max(0.1);
                flow = (flow - 2.0).max(0.0);
                temperature = (temperature - 0.2).max(25.0);
            }
            runtime.set_property("pressure", json!((pressure * 100.0).round() / 100.0));
            runtime.set_property("temperature", json!((temperature * 10.0).round() / 10.0));
            runtime.set_property("flow", json!((flow * 100.0).round() / 100.0));
        }
        let pending_idx = PENDING_CMD.swap(-1, Ordering::SeqCst);
        if pending_idx >= 0 && (pending_idx as usize) < COMMANDS.len() {
            let cmd = COMMANDS[pending_idx as usize];
            let out = runtime.execute_command(cmd);
            eprintln!("command {cmd}: {out:?}");
            unsafe { set_text(ui.command_label, &format!("cmd: {cmd} -> {}", if out.accepted { "OK" } else { "REJECTED" })) };
        }
        if runtime.state() != last_logged_state {
            last_logged_state = runtime.state().to_string();
            eprintln!("state -> {}", last_logged_state);
        }
        unsafe {
            sys::lv_timer_handler();
            set_text(ui.state_label, runtime.state());
            set_text(ui.pressure_label, &fmt_value(runtime.property("pressure"), "MPa"));
            set_text(ui.temperature_label, &fmt_value(runtime.property("temperature"), "C"));
            set_text(ui.flow_label, &fmt_value(runtime.property("flow"), "m3/h"));
            let active = runtime.active_alarms();
            let alarms = if active.is_empty() { "none".to_string() } else { active.join(", ") };
            set_text(ui.alarm_label, &alarms);
        }
        last_ms = last_ms.max(elapsed_ms);
        if auto_exit_ms > 0 && elapsed_ms >= auto_exit_ms {
            eprintln!("AUTO exit at {}ms state={} alarms={:?}", elapsed_ms, runtime.state(), runtime.active_alarms());
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}
