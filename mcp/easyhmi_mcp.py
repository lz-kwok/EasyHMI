#!/usr/bin/python3
"""EasyHMI MCP server (stdio JSON-RPC, stdlib only).

Exposes EasyHMI embedded game/HMI toolchain to OpenGame / OpenCode / other MCP hosts:
  get_device_capabilities, list_components, validate_ui, inspect_ui, generate_ui,
  build_ui, run_simulator, capture_screenshot, run_ui_test, deploy_device,
  validate_project, compile_project, run_behavior_sim, run_replay_test
"""

from __future__ import annotations

import json
import os
import re
import shlex
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "armv7-unknown-linux-gnueabihf"
HOST_ENV = ROOT / "scripts" / "env-host.sh"
RK_ENV = ROOT / "scripts" / "env-rk3506.sh"
DEVICE_CAP = ROOT / "targets" / "rk3506" / "device-capability.json"
SCHEMAS = ROOT / "schemas"
SCENES = ROOT / "scenes"
GENERATED = ROOT / "generated"

APPS = {
    "easyhmi-launcher": {
        "package": "easyhmi-launcher",
        "binary": "easyhmi-launcher",
        "installed": "/usr/bin/easyhmi-launcher",
        "script": "deploy-easyhmi-panel.sh",
        "description": "Launcher panel with NEON SNAKE and ANGRY BIRDS cards",
    },
    "neon-snake": {
        "package": "snake-game",
        "binary": "snake-game",
        "installed": "/usr/bin/neon-snake",
        "script": "deploy-neon-snake.sh",
        "description": "NEON SNAKE game (Rust + LVGL 9.6 + software renderer)",
    },
    "angry-birds": {
        "package": "angry-birds",
        "binary": "angry-birds",
        "installed": "/usr/bin/angry-birds",
        "script": "deploy-angry-birds.sh",
        "description": "ANGRY BIRDS: SLINGSHOT STRIKE (Rust + LVGL 9.6 physics game)",
    },
    "pump-hmi": {
        "package": "pump-hmi",
        "binary": "pump-hmi",
        "installed": "/usr/bin/pump-hmi",
        "script": "deploy-pump-hmi.sh",
        "description": "Industrial RTU pump controller vertical-slice HMI (IR + runtime-core + LVGL/DRM)",
    },
}

CORES = {
    "snake-core": {"description": "Pure Snake logic (deterministic, unit-tested)"},
    "angry-core": {"description": "Pure Angry Birds physics/level logic (deterministic, unit-tested)"},
}

MCP_TOOLS = [
    {
        "name": "get_device_capabilities",
        "description": "Return EasyHMI RK3506 device capabilities (display 800x480 DRM, Goodix evdev touch, memory/CPU, constraints, toolchain, deploy pattern).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "target": {"type": "string", "default": "rk3506", "description": "Target id (currently rk3506)"}
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "list_components",
        "description": "List EasyHMI apps, deterministic cores, scenes, schemas, skills and LVGL components available for generating or remixing games.",
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": False},
    },
    {
        "name": "validate_ui",
        "description": "Validate an EasyHMI scene JSON (scenes/*.json) against required scene/physics/level/device constraints. Returns structured errors.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "scene": {"type": "string", "description": "Scene path relative to easyhmi root, e.g. scenes/angry_birds.json"}
            },
            "required": ["scene"],
            "additionalProperties": False,
        },
    },
    {
        "name": "inspect_ui",
        "description": "Inspect an EasyHMI scene JSON and summarize title, viewport, style, physics, levels, entities and controls.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "scene": {"type": "string", "description": "Scene path relative to easyhmi root"}
            },
            "required": ["scene"],
            "additionalProperties": False,
        },
    },
    {
        "name": "generate_ui",
        "description": "Scaffold a new EasyHMI game scene JSON DSL file (scenes/<id>.json) from a brief, then validate it.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "id": {"type": "string", "description": "Lowercase kebab-case scene id"},
                "title": {"type": "string"},
                "prompt": {"type": "string", "description": "Game brief / one-line idea"},
                "style": {"type": "string", "description": "Optional style description"},
                "overwrite": {"type": "boolean", "default": False},
            },
            "required": ["id", "title"],
            "additionalProperties": False,
        },
    },
    {
        "name": "build_ui",
        "description": "Build an EasyHMI app/core for RK3506 (ARMv7 release, stripped) or host using the configured Rust + LVGL/DRM toolchain.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "app": {"type": "string", "enum": ["neon-snake", "angry-birds", "easyhmi-launcher", "pump-hmi", "snake-core", "angry-core"]},
                "target": {"type": "string", "enum": ["rk3506", "host"], "default": "rk3506"},
                "release": {"type": "boolean", "default": True},
            },
            "required": ["app"],
            "additionalProperties": False,
        },
    },
    {
        "name": "run_simulator",
        "description": "Run deterministic host simulations/unit tests for an EasyHMI core (snake-core or angry-core) and return pass/fail counts.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "core": {"type": "string", "enum": ["snake-core", "angry-core"], "default": "angry-core"}
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "capture_screenshot",
        "description": "Capture a 800x480 LVGL snapshot from RK3506 via ADB (launcher / neon-snake / angry-birds / pump-hmi), save as PNG under generated/screenshots, restore launcher if it was running. For the launcher, optionally jump to a home page or mini app with view (page1, calendar, calculator, clock, weather, notes, music, settings, recorder, files, maps, ...).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "game": {"type": "string", "enum": ["easyhmi-launcher", "neon-snake", "angry-birds", "pump-hmi"], "default": "easyhmi-launcher"},
                "state": {"type": "string", "description": "Optional state: snake 'play'; birds 'drag' or 'flying'"},
                "view": {"type": "string", "description": "Launcher-only view: page0, page1, video, pump, studio, simlab, mcp, quickboot, scenarios, device, logic, fieldbus, system, docs, about, templates, projects, tests, deploy, bootlog, schemas, diagnostics (legacy mini-app views also retained)"},
                "qa_taps": {"type": "string", "description": "Launcher-only QA input replay before snapshot, e.g. tap,113,355;tap,304,355 or swipe,700,220,100,220"},
                "output": {"type": "string", "description": "Optional output path relative to easyhmi root"},
                "restore_panel": {"type": "boolean", "default": True},
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "run_ui_test",
        "description": "Run EasyHMI verification suites: deterministic core tests (core), pump project replay scenarios (project), Stage 2 Modbus/IO/sensor protocol reports and record/replay (protocol), PC vs RK3506 pump-hmi conformance (conformance), RK3506 hardware/DRM/evdev/process checks (hardware), or all.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "suite": {"type": "string", "enum": ["core", "project", "protocol", "conformance", "hardware", "all"], "default": "all"}
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "deploy_device",
        "description": "Build and deploy an EasyHMI app to RK3506 via ADB, restart it (stopping old DRM apps), verify process/log/memory.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "app": {"type": "string", "enum": ["easyhmi-launcher", "neon-snake", "angry-birds", "pump-hmi"], "default": "easyhmi-launcher"}
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "validate_project",
        "description": "Validate an EasyHMI device project directory (project.json + device.json + logic.json + scene.json): schema, references, conditions, bindings and actions.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "project": {"type": "string", "description": "Project directory relative to easyhmi root, e.g. examples/pump_rtu", "default": "examples/pump_rtu"}
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "compile_project",
        "description": "Compile an EasyHMI device project into platform-independent IR v1 (validates Device+Logic+Scene first).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "project": {"type": "string", "default": "examples/pump_rtu"},
                "out": {"type": "string", "description": "Optional output IR path relative to easyhmi root"}
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "run_behavior_sim",
        "description": "Run a deterministic behavior scenario for a compiled EasyHMI project (state machine, commands, alarms, timers, property expectations).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "project": {"type": "string", "default": "examples/pump_rtu"},
                "scenario": {"type": "string", "description": "Scenario path relative to project dir or easyhmi root, e.g. scenarios/start_stop.json"}
            },
            "required": ["scenario"],
            "additionalProperties": False,
        },
    },
    {
        "name": "run_replay_test",
        "description": "Run a behavior scenario twice and verify deterministic replay: identical inputs produce identical runtime snapshots/events.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "project": {"type": "string", "default": "examples/pump_rtu"},
                "scenario": {"type": "string", "description": "Scenario path relative to project dir or easyhmi root"}
            },
            "required": ["scenario"],
            "additionalProperties": False,
        },
    },
]


def log(*args):
    print("[easyhmi-mcp]", *args, file=sys.stderr, flush=True)


def run(cmd, cwd=None, timeout=600, env=None):
    try:
        p = subprocess.run(
            cmd,
            cwd=str(cwd or ROOT),
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            timeout=timeout,
            env=env,
        )
        return p.returncode, p.stdout
    except subprocess.TimeoutExpired as e:
        out = e.stdout.decode(errors="replace") if isinstance(e.stdout, bytes) else (e.stdout or "")
        return 124, out + f"\nTIMEOUT after {timeout}s"
    except FileNotFoundError as e:
        return 127, str(e)


def adb(*args, timeout=30):
    return run(["adb", *args], timeout=timeout)


def resolve_scene(scene: str) -> Path:
    p = Path(scene)
    if not p.is_absolute():
        p = ROOT / p
    p = p.resolve()
    try:
        p.relative_to(ROOT.resolve())
    except ValueError:
        raise ValueError("scene path must be inside easyhmi workspace")
    return p


def tool_get_device_capabilities(args):
    target = str(args.get("target", "rk3506")).lower()
    if target not in ("rk3506", "rk3506_iot_mipi_5inch", "default"):
        return {"ok": False, "error": f"unknown target {target!r}; only rk3506 is configured"}
    data = json.loads(DEVICE_CAP.read_text(encoding="utf-8"))
    return {"ok": True, "target": "rk3506", "capabilities": data}


def tool_list_components(_args):
    scenes = []
    if SCENES.is_dir():
        for p in sorted(SCENES.glob("*.json")):
            try:
                d = json.loads(p.read_text(encoding="utf-8"))
                scenes.append(
                    {
                        "path": str(p.relative_to(ROOT)),
                        "id": d.get("id"),
                        "title": d.get("title"),
                        "levels": len(d.get("levels", [])),
                    }
                )
            except Exception as e:
                scenes.append({"path": str(p.relative_to(ROOT)), "error": str(e)})
    skills = []
    sk_root = ROOT / "agents" / "skills"
    if sk_root.is_dir():
        for p in sorted(sk_root.glob("*/SKILL.md")):
            txt = p.read_text(encoding="utf-8", errors="replace")
            m = re.search(r"^description:\s*(.+)$", txt, re.M)
            skills.append({"id": p.parent.name, "path": str(p.relative_to(ROOT)), "description": (m.group(1).strip() if m else "")})
    projects = []
    examples = ROOT / "examples"
    if examples.is_dir():
        for p in sorted(examples.glob("*/project.json")):
            try:
                d = json.loads(p.read_text(encoding="utf-8"))
                projects.append({
                    "path": str(p.parent.relative_to(ROOT)),
                    "id": d.get("id"),
                    "name": d.get("name"),
                    "target": d.get("target"),
                    "scenarios": d.get("scenarios", []),
                })
            except Exception as e:
                projects.append({"path": str(p.parent.relative_to(ROOT)), "error": str(e)})
    return {
        "ok": True,
        "apps": [{"id": k, **{kk: v[kk] for kk in ("package", "installed", "script", "description")}} for k, v in APPS.items()],
        "cores": [{"id": k, **v} for k, v in CORES.items()],
        "projects": projects,
        "scenes": scenes,
        "schemas": [str(p.relative_to(ROOT)) for p in sorted(SCHEMAS.glob("*.json"))],
        "skills": skills,
        "lvgl_widgets": ["canvas", "label", "obj/button", "bar", "overlay", "canvas-xrgb8888"],
        "target_config": "targets/rk3506/device-capability.json",
    }


def _validate_scene_data(d: dict, path: Path):
    errors = []
    warnings = []
    req = ["schema_version", "id", "title", "target", "viewport", "style", "physics", "levels"]
    for k in req:
        if k not in d:
            errors.append(f"missing required field: {k}")
    if d.get("schema_version") != "1.0":
        errors.append("schema_version must be '1.0'")
    if not isinstance(d.get("id"), str) or not d.get("id"):
        errors.append("id must be a non-empty string")
    vp = d.get("viewport") or {}
    w = vp.get("width")
    h = vp.get("height")
    if not isinstance(w, int) or not isinstance(h, int) or w <= 0 or h <= 0:
        errors.append("viewport.width/height must be positive integers")
    else:
        if w > 800 or h > 480:
            errors.append(f"viewport {w}x{h} exceeds RK3506 display 800x480")
        pf = vp.get("playfield") or {}
        for k in ("x", "y", "width", "height"):
            if not isinstance(pf.get(k), (int, float)):
                errors.append(f"viewport.playfield.{k} missing/not number")
        if all(isinstance(pf.get(k), (int, float)) for k in ("x", "y", "width", "height")):
            if pf["x"] < 0 or pf["y"] < 0 or pf["x"] + pf["width"] > w or pf["y"] + pf["height"] > h:
                errors.append("playfield rectangle is outside viewport")
            if pf.get("inset_px", 0) < 8:
                warnings.append("playfield inset_px < 8 risks rounded-border clipping")
    style = d.get("style") or {}
    if not isinstance(style, dict) or "formula" not in style or "palette" not in style:
        errors.append("style must contain formula and palette")
    phys = d.get("physics") or {}
    for k in ("engine", "gravity", "fixed_dt_s"):
        if k not in phys:
            errors.append(f"physics.{k} missing")
    if isinstance(phys.get("fixed_dt_s"), (int, float)) and not (0 < phys["fixed_dt_s"] <= 0.05):
        warnings.append("physics.fixed_dt_s outside (0, 0.05] may be unstable/slow")
    levels = d.get("levels")
    if not isinstance(levels, list) or not levels:
        errors.append("levels must be a non-empty array")
    else:
        mats = {"Wood", "Ice", "Stone"}
        for i, lv in enumerate(levels):
            p = f"levels[{i}]"
            if not isinstance(lv, dict):
                errors.append(f"{p} must be object")
                continue
            for k in ("name", "subtitle", "birds", "blocks", "pigs"):
                if k not in lv:
                    errors.append(f"{p}.{k} missing")
            if not isinstance(lv.get("birds"), int) or lv.get("birds", 0) < 1:
                errors.append(f"{p}.birds must be >= 1")
            for j, b in enumerate(lv.get("blocks") or []):
                for k in ("x", "y", "w", "h", "mat"):
                    if k not in b:
                        errors.append(f"{p}.blocks[{j}].{k} missing")
                if b.get("mat") not in mats:
                    errors.append(f"{p}.blocks[{j}].mat must be Wood/Ice/Stone")
            for j, pig in enumerate(lv.get("pigs") or []):
                for k in ("x", "y", "r"):
                    if k not in pig:
                        errors.append(f"{p}.pigs[{j}].{k} missing")
            if not lv.get("pigs"):
                warnings.append(f"{p} has no pig targets")
    if d.get("target") and not (path.parent / d["target"]).resolve().is_file():
        warnings.append(f"target path not found locally: {d['target']}")
    return errors, warnings


def tool_validate_ui(args):
    scene = args.get("scene")
    if not scene:
        return {"ok": False, "error": "scene is required"}
    try:
        p = resolve_scene(scene)
        if not p.is_file():
            return {"ok": False, "valid": False, "errors": [f"scene not found: {scene}"]}
        d = json.loads(p.read_text(encoding="utf-8"))
    except Exception as e:
        return {"ok": False, "valid": False, "errors": [f"JSON parse error: {e}"]}
    errors, warnings = _validate_scene_data(d, p)
    return {
        "ok": len(errors) == 0,
        "valid": len(errors) == 0,
        "scene": str(p.relative_to(ROOT)),
        "errors": errors,
        "warnings": warnings,
    }


def tool_inspect_ui(args):
    scene = args.get("scene")
    if not scene:
        return {"ok": False, "error": "scene is required"}
    try:
        p = resolve_scene(scene)
        d = json.loads(p.read_text(encoding="utf-8"))
    except Exception as e:
        return {"ok": False, "error": str(e)}
    levels = []
    for lv in d.get("levels", []):
        blocks = lv.get("blocks", [])
        mat_counts = {}
        for b in blocks:
            mat_counts[b.get("mat", "?")] = mat_counts.get(b.get("mat", "?"), 0) + 1
        levels.append(
            {
                "name": lv.get("name"),
                "subtitle": lv.get("subtitle"),
                "birds": lv.get("birds"),
                "blocks": len(blocks),
                "materials": mat_counts,
                "pigs": len(lv.get("pigs", [])),
            }
        )
    return {
        "ok": True,
        "scene": str(p.relative_to(ROOT)),
        "id": d.get("id"),
        "title": d.get("title"),
        "subtitle": d.get("subtitle"),
        "orientation": d.get("orientation"),
        "target": d.get("target"),
        "viewport": d.get("viewport"),
        "style": d.get("style"),
        "physics": d.get("physics"),
        "states": d.get("states"),
        "controls": d.get("controls"),
        "levels": levels,
        "notes": d.get("notes"),
    }


def tool_generate_ui(args):
    sid = str(args.get("id", "")).strip()
    title = str(args.get("title", "")).strip()
    if not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", sid):
        return {"ok": False, "error": "id must be lowercase kebab-case"}
    if not title:
        return {"ok": False, "error": "title is required"}
    out = SCENES / f"{sid}.json"
    if out.exists() and not args.get("overwrite"):
        return {"ok": False, "error": f"scene already exists: {out.relative_to(ROOT)} (set overwrite=true)"}
    style = args.get("style") or "vivid illustrated arcade, high-contrast hero, clean HUD"
    prompt = args.get("prompt") or f"{title} mini-game for RK3506 touchscreen"
    ground = 356.0
    scene = {
        "$schema": "../schemas/game-scene-v1.schema.json",
        "schema_version": "1.0",
        "id": sid.replace("-", "_"),
        "title": title,
        "subtitle": "Generated by EasyHMI MCP",
        "target": "../targets/rk3506/device-capability.json",
        "orientation": "landscape",
        "style": {
            "formula": style,
            "palette": {
                "bg_top": "#0A1428",
                "bg_bottom": "#03060D",
                "accent": "#FFB703",
                "hero": "#E63946",
                "target": "#7CC576",
            },
            "font_family": "Montserrat",
        },
        "viewport": {
            "width": 800,
            "height": 480,
            "playfield": {"x": 22, "y": 36, "width": 600, "height": 408, "inset_px": 10, "panel": {"x": 12, "y": 26, "width": 620, "height": 428}},
            "hud": {"x": 644, "y": 26, "width": 144, "height": 428},
        },
        "physics": {
            "engine": "custom-v1",
            "gravity": 900.0,
            "fixed_dt_s": 0.008333333,
            "ground_y": ground,
            "slingshot_anchor": [92.0, 272.0],
            "max_drag_px": 64.0,
            "launch_power": 9.2,
        },
        "states": ["Intro", "Playing", "Paused", "LevelClear", "LevelFailed"],
        "controls": {
            "primary": "Touch / drag on playfield",
            "secondary": "Tap overlay or HUD buttons",
            "restart": "Sidebar RESTART button",
        },
        "levels": [
            {
                "name": "LEVEL 1",
                "subtitle": "FIRST STAGE",
                "birds": 3,
                "blocks": [
                    {"x": 372.0, "y": 320.0, "w": 16.0, "h": 72.0, "mat": "Wood"},
                    {"x": 476.0, "y": 320.0, "w": 16.0, "h": 72.0, "mat": "Wood"},
                    {"x": 424.0, "y": 276.0, "w": 124.0, "h": 16.0, "mat": "Wood"},
                ],
                "pigs": [{"x": 424.0, "y": 340.0, "r": 16.0}],
            }
        ],
        "notes": f"Generated from brief: {prompt}. Scene JSON is design/validation input; implement runtime Rust/LVGL code and encode levels AOT.",
    }
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(scene, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    valid = tool_validate_ui({"scene": str(out.relative_to(ROOT))})
    return {"ok": True, "path": str(out.relative_to(ROOT)), "scene": scene, "validation": valid}


def tool_build_ui(args):
    app = args.get("app")
    target = args.get("target", "rk3506")
    release = bool(args.get("release", True))
    if app not in APPS and app not in CORES:
        return {"ok": False, "error": f"unknown app/core: {app}"}
    package = APPS[app]["package"] if app in APPS else app
    if target == "host":
        if app not in CORES:
            return {"ok": False, "error": "host target build is currently supported for host-testable cores (snake-core, angry-core)"}
        cmd = f"source {HOST_ENV} && cargo build -p {package}"
    else:
        if app not in APPS and app not in CORES:
            return {"ok": False, "error": "unsupported target build"}
        rel = " --release" if release else ""
        cmd = f"source {RK_ENV} && cargo build -p {package}{rel} --target {TARGET}"
    rc, out = run(["bash", "-c", cmd], timeout=900)
    result = {"ok": rc == 0, "app": app, "package": package, "target": target, "exit_code": rc, "output_tail": out[-6000:]}
    if rc == 0 and target == "rk3506" and release and app in APPS:
        profile = "release"
        binary = ROOT / "target" / TARGET / profile / APPS[app]["binary"]
        strip_tool = "/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot/bin/arm-buildroot-linux-gnueabihf-strip"
        if binary.is_file() and Path(strip_tool).is_file():
            run([strip_tool, str(binary)], timeout=60)
        if binary.is_file():
            result["artifact"] = str(binary.relative_to(ROOT))
            result["size_bytes"] = binary.stat().st_size
    return result


def tool_run_simulator(args):
    core = args.get("core", "angry-core")
    if core not in CORES:
        return {"ok": False, "error": f"unknown core: {core}"}
    cmd = f"source {HOST_ENV} && cargo test -p {core}"
    rc, out = run(["bash", "-c", cmd], timeout=180)
    m = re.findall(r"test result:\s+(\w+)\.\s+(\d+) passed;\s+(\d+) failed", out)
    passed = sum(int(x[1]) for x in m)
    failed = sum(int(x[2]) for x in m)
    return {
        "ok": rc == 0 and failed == 0,
        "core": core,
        "exit_code": rc,
        "passed": passed,
        "failed": failed,
        "output_tail": out[-4000:],
    }


def _ppm_to_png(ppm_bytes: bytes, png_path: Path):
    # P6 header: P6\n<w> <h>\n255\n<rgb bytes>
    idx = ppm_bytes.find(b"255\n")
    if idx < 0:
        raise ValueError("unsupported PPM header")
    body = ppm_bytes[idx + 4 :]
    header = ppm_bytes[:idx].split()
    if len(header) < 3 or header[0] != b"P6":
        raise ValueError("not a P6 PPM")
    w, h = int(header[1]), int(header[2])
    if len(body) < w * h * 3:
        raise ValueError("PPM truncated")
    raw = b"".join(b"\x00" + body[y * w * 3 : (y + 1) * w * 3] for y in range(h))

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 7))
        + chunk(b"IEND", b"")
    )
    png_path.parent.mkdir(parents=True, exist_ok=True)
    png_path.write_bytes(png)
    return w, h, len(png)


def _device_connected() -> bool:
    rc, out = adb("get-state", timeout=10)
    return rc == 0 and out.strip() == "device"


def _kill_drm_apps():
    script = """
    for name in easyhmi-launcher neon-snake angry-birds snake-game easyhmi-video pump-hmi; do
      pid=$(pidof $name 2>/dev/null || true)
      [ -n "$pid" ] && kill $pid 2>/dev/null || true
    done
    sleep 0.5
    """
    adb("shell", script)


def tool_capture_screenshot(args):
    game = args.get("game", "easyhmi-launcher")
    if game not in APPS:
        return {"ok": False, "error": f"unknown game: {game}"}
    if not _device_connected():
        return {"ok": False, "error": "no ADB device connected"}
    state = str(args.get("state") or "")
    if game == "neon-snake" and state not in ("", "play", "intro"):
        return {"ok": False, "error": "neon-snake state must be play or intro"}
    if game == "angry-birds" and state not in ("", "drag", "flying", "intro"):
        return {"ok": False, "error": "angry-birds state must be drag, flying or intro"}
    view = str(args.get("view") or "").strip().lower()
    qa_taps = str(args.get("qa_taps") or "").strip()
    launcher_views = (
        "page0", "page1", "video",
        "pump", "pumphmi", "pump-hmi", "studio", "simlab", "sim-lab", "simulator",
        "mcp", "aimcp", "ai-mcp", "quickboot", "quick-boot", "boot", "scenarios",
        "device", "devicemodel", "device-model", "logic", "logicir", "logic-ir", "ir",
        "fieldbus", "system", "monitor", "docs", "doc", "about", "templates", "template",
        "projects", "project", "tests", "test", "deploy", "bootlog", "boot-log",
        "schemas", "schema", "diagnostics", "diag",
        # Legacy snapshot/debug views retained for compatibility
        "calendar", "calculator", "clock", "weather", "notes", "music", "settings",
        "recorder", "files", "maps", "playstore", "email", "contacts", "phone",
        "messages", "chrome", "camera", "gallery", "browser", "wallet", "translate",
        "radio", "compass", "fitness",
    )
    if view and game != "easyhmi-launcher":
        return {"ok": False, "error": "view is only supported for easyhmi-launcher"}
    if view and view not in launcher_views:
        return {"ok": False, "error": f"unknown launcher view: {view}"}
    if qa_taps and game != "easyhmi-launcher":
        return {"ok": False, "error": "qa_taps is only supported for easyhmi-launcher"}

    # Ensure binary exists locally.
    build = tool_build_ui({"app": game, "target": "rk3506", "release": True})
    if not build.get("ok"):
        return {"ok": False, "error": "build failed", "build": build}
    binary = ROOT / "target" / TARGET / "release" / APPS[game]["binary"]

    # Remember whether launcher panel was active, then free DRM Master.
    _, ps_out = adb("shell", "pidof easyhmi-launcher 2>/dev/null || true")
    had_panel = bool(ps_out.strip())
    _kill_drm_apps()

    remote_bin = "/root/.easyhmi-shot-bin"
    remote_ppm = "/root/.easyhmi-shot.ppm"
    rc, out = adb("push", str(binary), remote_bin, timeout=60)
    if rc != 0:
        return {"ok": False, "error": f"adb push failed: {out[-1000:]}"}

    envs = []
    if game == "easyhmi-launcher":
        envs = ["EASYHMI_SNAPSHOT=" + shlex.quote(remote_ppm)]
        if view:
            envs.append("EASYHMI_VIEW=" + shlex.quote(view))
        if qa_taps:
            envs.append("EASYHMI_QA_TAPS=" + shlex.quote(qa_taps))
    elif game == "neon-snake":
        envs = ["NEON_SNAKE_SNAPSHOT=" + remote_ppm]
        if state == "play":
            envs.append("NEON_SNAKE_STATE=play")
    elif game == "pump-hmi":
        envs = ["EASYHMI_SNAPSHOT=" + shlex.quote(remote_ppm)]
    else:
        envs = ["NEON_BIRDS_SNAPSHOT=" + remote_ppm]
        if state in ("drag", "flying"):
            envs.append("NEON_BIRDS_STATE=" + state)
    shell_cmd = "chmod +x {b} && {e} {b} 2>&1".format(b=remote_bin, e=" ".join(envs))
    rc, out = adb("shell", shell_cmd, timeout=60)

    tmp_dir = Path(tempfile.mkdtemp(prefix="easyhmi-shot-"))
    local_ppm = tmp_dir / "shot.ppm"
    rc_pull, pull_out = adb("pull", remote_ppm, str(local_ppm), timeout=60)
    if rc_pull != 0 or not local_ppm.is_file():
        return {"ok": False, "error": f"snapshot pull failed: {pull_out[-500:]}", "cmd_output": out[-1000:]}

    if args.get("output"):
        out_path = Path(args["output"])
        if not out_path.is_absolute():
            out_path = ROOT / out_path
        out_path = out_path.resolve()
        try:
            out_path.relative_to(ROOT.resolve())
        except ValueError:
            out_path = ROOT / "generated" / "screenshots" / f"{game}.png"
    else:
        suffix = f"-{state}" if state else ""
        if game == "easyhmi-launcher" and view and view != "page0":
            suffix = f"-{view}"
        out_path = ROOT / "generated" / "screenshots" / f"{game}{suffix}.png"
    w, h, nbytes = _ppm_to_png(local_ppm.read_bytes(), out_path)
    shutil.rmtree(tmp_dir, ignore_errors=True)
    adb("shell", f"rm -f {remote_bin} {remote_ppm}")

    restored = False
    if args.get("restore_panel", True) and (had_panel or game == "easyhmi-launcher"):
        if Path("/home/leon/workspace/rk3506/easyhmi/scripts/deploy-easyhmi-panel.sh").exists():
            adb("shell", "if [ -x /usr/bin/easyhmi-launcher ]; then nohup /usr/bin/easyhmi-launcher >/tmp/easyhmi-launcher.log 2>&1 & fi")
            restored = True
    return {
        "ok": True,
        "game": game,
        "state": state or "default",
        "width": w,
        "height": h,
        "png_bytes": nbytes,
        "path": str(out_path.relative_to(ROOT)) if out_path.is_relative_to(ROOT) else str(out_path),
        "panel_restored": restored,
        "cmd_output_tail": out[-400:],
    }


def _project_scenarios(project: str = "examples/pump_rtu") -> list[str]:
    manifest = ROOT / project / "project.json"
    try:
        return list(json.loads(manifest.read_text(encoding="utf-8")).get("scenarios", []))
    except Exception:
        return []


def _run_sim_cli(project: str, scenario: str, extra_args: list[str], timeout: int = 300):
    project_dir = _resolve_project(project)
    scenario_path = _resolve_scenario(project_dir, scenario)
    cmd = [
        "cargo", "run", "--quiet", "-p", "easyhmi-sim", "--",
        "--project", str(project_dir),
        "--scenario", str(scenario_path),
    ] + extra_args
    rc, out = _run_host_cargo(cmd, timeout=timeout)
    return rc, _extract_json_object(out), out


def _run_protocol_suite(project: str = "examples/pump_rtu") -> tuple[bool, list[dict]]:
    """Run Stage 2 protocol/IO/sensor reports and a recording round-trip via MCP."""
    results = []
    all_ok = True
    for scenario in (
        "scenarios/modbus_faults.json",
        "scenarios/local_io.json",
        "scenarios/sensor_noise.json",
        "scenarios/modbus_tcp_faults.json",
        "scenarios/can_bus.json",
        "scenarios/adc_pwm.json",
        "scenarios/watchdog_restart.json",
    ):
        name = Path(scenario).stem
        rc, report, out = _run_sim_cli(project, scenario, ["--report"])
        ok = rc == 0 and isinstance(report, dict) and report.get("ok") is True
        if ok:
            coverage = report.get("coverage") or {}
            detail = (
                f"transitions={len(coverage.get('transitions_visited', []))}/{coverage.get('transitions_total', 0)} "
                f"alarms={len(coverage.get('alarms_triggered', []))}/{coverage.get('alarms_total', 0)} "
                f"events={coverage.get('events_total', 0)}"
            )
        else:
            detail = (out or "")[-600:]
        results.append({"name": f"protocol:pump_rtu:{name}", "ok": ok, "detail": detail})
        all_ok = all_ok and ok

    # Record modbus_faults and replay the recording; a clean replay has zero diffs.
    tmp_dir = Path(tempfile.mkdtemp(prefix="easyhmi-rec-"))
    try:
        rec_path = tmp_dir / "modbus_faults.recording.json"
        rc_rec, rec_out, raw_rec = _run_sim_cli(
            project, "scenarios/modbus_faults.json", ["--record", str(rec_path)]
        )
        rec_ok = rc_rec == 0 and isinstance(rec_out, dict) and rec_out.get("recorded") is True and rec_path.is_file()
        if rec_ok:
            rc_rep, diff, raw_rep = _run_sim_cli(
                project, "scenarios/modbus_faults.json", ["--replay-recording", str(rec_path)]
            )
            rep_ok = rc_rep == 0 and isinstance(diff, dict) and diff.get("ok") is True and not diff.get("differences")
            detail = "recording replay identical (0 diffs)" if rep_ok else (raw_rep or "")[-600:]
        else:
            rep_ok = False
            detail = (raw_rec or "")[-600:]
        ok = rec_ok and rep_ok
        results.append({"name": "protocol:pump_rtu:record_replay", "ok": ok, "detail": detail})
        all_ok = all_ok and ok
    finally:
        shutil.rmtree(tmp_dir, ignore_errors=True)
    return all_ok, results


def _run_conformance_suite(project: str = "examples/pump_rtu") -> tuple[bool, list[dict]]:
    """Run identical scenarios in host easyhmi-sim and RK3506 pump-hmi self-test and compare results."""
    results = []
    if not _device_connected():
        return False, [{"name": "conformance:adb", "ok": False, "detail": "no ADB device connected"}]
    build = tool_build_ui({"app": "pump-hmi", "target": "rk3506", "release": True})
    if not build.get("ok"):
        return False, [{"name": "conformance:build", "ok": False, "detail": str(build.get("output_tail", ""))[-600:]}]
    binary = ROOT / "target" / TARGET / "release" / APPS["pump-hmi"]["binary"]
    remote_bin = "/root/.easyhmi-pump-conformance"
    rc, out = adb("push", str(binary), remote_bin, timeout=60)
    if rc != 0:
        return False, [{"name": "conformance:push", "ok": False, "detail": out[-600:]}]
    adb("shell", f"chmod +x {remote_bin}")
    all_ok = True
    tmp_dir = Path(tempfile.mkdtemp(prefix="easyhmi-board-rec-"))
    board_replay_total = 0
    board_replay_ok = 0
    board_replay_failures = []
    try:
        for scenario in _project_scenarios(project):
            name = Path(scenario).stem
            host = _run_scenario_tool({"project": project, "scenario": scenario}, replay=False)
            rc_dev, dev_out = adb(
                "shell",
                f"EASYHMI_SELF_TEST={shlex.quote(name)} {remote_bin} 2>/dev/null",
                timeout=60,
            )
            device = _extract_json_object(dev_out)
            if not isinstance(host, dict) or host.get("ok") is not True or device is None:
                ok = False
                detail = f"host_ok={host.get('ok') if isinstance(host, dict) else False} device_parse={device is not None} rc={rc_dev}"
            else:
                keys = ("ok", "scenario_id", "steps_run", "final_state", "active_alarms", "snapshot", "trace")
                mismatches = [k for k in keys if host.get(k) != device.get(k)]
                ok = rc_dev == 0 and not mismatches
                detail = "identical snapshot/events" if ok else f"mismatch={mismatches}"
            results.append({"name": f"conformance:pump_rtu:{name}", "ok": ok, "detail": detail})
            all_ok = all_ok and ok

            # Capture a recording produced on RK3506 and replay it on the PC simulator.
            board_replay_total += 1
            rc_rec, rec_out = adb(
                "shell",
                f"EASYHMI_RECORD={shlex.quote(name)} {remote_bin} 2>/dev/null",
                timeout=60,
            )
            recording = _extract_json_object(rec_out)
            if rc_rec != 0 or not isinstance(recording, dict):
                board_replay_failures.append(f"{name}:record_failed")
                continue
            rec_path = tmp_dir / f"{name}.recording.json"
            rec_path.write_text(json.dumps(recording, ensure_ascii=False) + "\n", encoding="utf-8")
            rc_rep, diff, _ = _run_sim_cli(project, scenario, ["--replay-recording", str(rec_path)])
            if rc_rep == 0 and isinstance(diff, dict) and diff.get("ok") is True and not diff.get("differences"):
                board_replay_ok += 1
            else:
                board_replay_failures.append(f"{name}:diff")
        replay_ok = board_replay_total > 0 and board_replay_ok == board_replay_total
        detail = (
            f"{board_replay_ok}/{board_replay_total} board recordings replayed on PC, 0 diffs"
            if replay_ok
            else f"failures={board_replay_failures}"
        )
        results.append({"name": "conformance:pump_rtu:board_capture_replay", "ok": replay_ok, "detail": detail})
        all_ok = all_ok and replay_ok
    finally:
        adb("shell", f"rm -f {remote_bin}")
        shutil.rmtree(tmp_dir, ignore_errors=True)
    return all_ok, results


def tool_run_ui_test(args):
    suite = args.get("suite", "all")
    results = []
    overall_ok = True
    if suite in ("core", "all"):
        for core in ("snake-core", "angry-core"):
            r = tool_run_simulator({"core": core})
            results.append({"name": f"core:{core}", "ok": r.get("ok", False), "detail": f"{r.get('passed')} passed / {r.get('failed')} failed"})
            overall_ok = overall_ok and r.get("ok", False)
    if suite in ("project", "all"):
        for scenario in _project_scenarios("examples/pump_rtu") or ("scenarios/start_stop.json", "scenarios/overpressure_fault.json"):
            r = tool_run_replay_test({"project": "examples/pump_rtu", "scenario": scenario})
            ok = bool(r.get("ok", False))
            results.append({
                "name": f"project:pump_rtu:{Path(scenario).stem}",
                "ok": ok,
                "detail": f"deterministic={r.get('deterministic', False)} {r.get('message', '')}",
            })
            overall_ok = overall_ok and ok
    if suite in ("protocol", "all"):
        ok, protocol_results = _run_protocol_suite("examples/pump_rtu")
        results.extend(protocol_results)
        overall_ok = overall_ok and ok
    if suite in ("conformance", "all"):
        ok, conformance_results = _run_conformance_suite("examples/pump_rtu")
        results.extend(conformance_results)
        overall_ok = overall_ok and ok
    if suite in ("hardware", "all"):
        if not _device_connected():
            results.append({"name": "hardware:adb", "ok": False, "detail": "no ADB device connected"})
            overall_ok = False
        else:
            rc, out = adb("shell", "cat /sys/class/drm/card0-DPI-1/status 2>/dev/null; cat /sys/class/drm/card0-DPI-1/modes 2>/dev/null | head -1; cat /proc/bus/input/devices 2>/dev/null | grep -E 'Name=|Handlers=' | head -4")
            cond = "connected" in out and "800x480" in out and "Goodix" in out and "event0" in out
            results.append({"name": "hardware:display+touch", "ok": cond, "detail": out.strip().replace("\n", " | ")[:400]})
            overall_ok = overall_ok and cond
            rc, ps = adb("shell", "pidof easyhmi-launcher neon-snake angry-birds pump-hmi 2>/dev/null || true")
            results.append({"name": "hardware:drm_process", "ok": bool(ps.strip()), "detail": f"running pids: {ps.strip() or 'none'}"})
            if not ps.strip():
                # Not a hard DRM failure, but useful info; mark false for UI test.
                overall_ok = False
            rc, log = adb("shell", "tail -n 5 /tmp/easyhmi-launcher.log /tmp/neon-snake.log /tmp/angry-birds.log 2>/dev/null || true")
            results.append({"name": "hardware:logs", "ok": "started" in log or "panel ready" in log or "EASYHMI" in log, "detail": log.strip()[-400:]})
    return {"ok": overall_ok, "suite": suite, "results": results}


def tool_deploy_device(args):
    app = args.get("app", "easyhmi-launcher")
    if app not in APPS:
        return {"ok": False, "error": f"unknown app: {app}"}
    if not _device_connected():
        return {"ok": False, "error": "no ADB device connected"}
    script = ROOT / "scripts" / APPS[app]["script"]
    if not script.is_file():
        return {"ok": False, "error": f"deploy script missing: {script}"}
    rc, out = run(["bash", str(script)], timeout=900)
    detail = out[-3000:]
    ok = rc == 0
    if ok:
        rc2, ps = adb("shell", f"pid=$(pidof {app} 2>/dev/null); echo pid=$pid; [ -n \"$pid\" ] && grep -E 'VmRSS|VmSize' /proc/$pid/status 2>/dev/null || true")
        detail += "\n--- device ---\n" + ps.strip()
        if "pid=" in ps and "pid=\n" in ps:
            ok = False
    return {"ok": ok, "app": app, "exit_code": rc, "output_tail": detail}



def _extract_json_object(text: str):
    """Extract the last JSON object printed by a CLI, ignoring compiler warnings."""
    decoder = json.JSONDecoder()
    obj = None
    for i, ch in enumerate(text):
        if ch != "{":
            continue
        if i > 0 and text[i - 1] not in "\n\r":
            # JSON CLI output is pretty-printed at line start; skip braces in warnings.
            if text[text.rfind("\n", 0, i) + 1 : i].strip():
                continue
        try:
            candidate, end = decoder.raw_decode(text, i)
        except Exception:
            continue
        if isinstance(candidate, dict) and text[end:].strip() == "":
            obj = candidate
            break
    return obj

def _resolve_project(project: str) -> Path:
    p = Path(project or "examples/pump_rtu")
    if not p.is_absolute():
        p = ROOT / p
    p = p.resolve()
    try:
        p.relative_to(ROOT.resolve())
    except ValueError:
        raise ValueError("project path must be inside easyhmi workspace")
    if not (p / "project.json").is_file():
        raise ValueError(f"project.json not found in {p}")
    return p


def _resolve_scenario(project_dir: Path, scenario: str) -> Path:
    p = Path(scenario)
    candidates = [p] if p.is_absolute() else [project_dir / p, ROOT / p]
    for c in candidates:
        if c.is_file():
            return c.resolve()
    raise ValueError(f"scenario not found: {scenario}")


def _run_host_cargo(args: list[str], timeout: int = 300):
    cmd = ["bash", "-c", f"source {shlex.quote(str(HOST_ENV))} && " + " ".join(shlex.quote(a) for a in args)]
    return run(cmd, timeout=timeout)


def tool_validate_project(args):
    try:
        project = _resolve_project(args.get("project", "examples/pump_rtu"))
    except Exception as e:
        return {"ok": False, "valid": False, "errors": [str(e)]}
    rc, out = _run_host_cargo(["cargo", "run", "--quiet", "-p", "easyhmi-compiler", "--", "validate", "--project", str(project)], timeout=300)
    # Extract the JSON object printed by the compiler.
    result = _extract_json_object(out)
    if result is not None:
        result["exit_code"] = rc
        result["project"] = str(project.relative_to(ROOT))
        return result
    return {"ok": rc == 0, "valid": rc == 0, "exit_code": rc, "output_tail": out[-3000:]}


def tool_compile_project(args):
    try:
        project = _resolve_project(args.get("project", "examples/pump_rtu"))
    except Exception as e:
        return {"ok": False, "error": str(e)}
    out_arg = args.get("out")
    if out_arg:
        out_path = Path(out_arg)
        if not out_path.is_absolute():
            out_path = ROOT / out_path
        out_path = out_path.resolve()
        try:
            out_path.relative_to(ROOT.resolve())
        except ValueError:
            return {"ok": False, "error": "out path must be inside easyhmi workspace"}
    else:
        manifest = json.loads((project / "project.json").read_text(encoding="utf-8"))
        out_path = project / "generated" / "ir.json"
    rc, out = _run_host_cargo(
        ["cargo", "run", "--quiet", "-p", "easyhmi-compiler", "--", "compile", "--project", str(project), "--out", str(out_path)],
        timeout=300,
    )
    result = _extract_json_object(out)
    if result is not None:
        result["exit_code"] = rc
        result["project"] = str(project.relative_to(ROOT))
        if out_path.is_file():
            result["ir_path"] = str(out_path.relative_to(ROOT))
        return result
    return {"ok": rc == 0, "exit_code": rc, "output_tail": out[-3000:]}


def _run_scenario_tool(args, replay: bool):
    try:
        project = _resolve_project(args.get("project", "examples/pump_rtu"))
        scenario = _resolve_scenario(project, str(args.get("scenario", "")))
    except Exception as e:
        return {"ok": False, "error": str(e)}
    cmd = ["cargo", "run", "--quiet", "-p", "easyhmi-sim", "--", "--project", str(project), "--scenario", str(scenario)]
    if replay:
        cmd.append("--replay")
    rc, out = _run_host_cargo(cmd, timeout=300)
    result = _extract_json_object(out)
    if result is not None:
        result["exit_code"] = rc
        result["project"] = str(project.relative_to(ROOT))
        result["scenario_file"] = str(scenario.relative_to(ROOT))
        return result
    return {"ok": rc == 0, "exit_code": rc, "output_tail": out[-3000:]}


def tool_run_behavior_sim(args):
    return _run_scenario_tool(args, replay=False)


def tool_run_replay_test(args):
    return _run_scenario_tool(args, replay=True)


HANDLERS = {
    "get_device_capabilities": tool_get_device_capabilities,
    "list_components": tool_list_components,
    "validate_ui": tool_validate_ui,
    "inspect_ui": tool_inspect_ui,
    "generate_ui": tool_generate_ui,
    "build_ui": tool_build_ui,
    "run_simulator": tool_run_simulator,
    "capture_screenshot": tool_capture_screenshot,
    "run_ui_test": tool_run_ui_test,
    "deploy_device": tool_deploy_device,
    "validate_project": tool_validate_project,
    "compile_project": tool_compile_project,
    "run_behavior_sim": tool_run_behavior_sim,
    "run_replay_test": tool_run_replay_test,
}


def read_message():
    line = sys.stdin.buffer.readline()
    if not line:
        return "EOF"
    stripped = line.strip()
    if stripped.lower().startswith(b"content-length:"):
        length = int(stripped.split(b":", 1)[1].strip())
        # consume headers
        while True:
            h = sys.stdin.buffer.readline()
            if not h or h in (b"\n", b"\r\n"):
                break
        body = sys.stdin.buffer.read(length)
        return json.loads(body.decode("utf-8"))
    if not stripped:
        return None
    return json.loads(stripped.decode("utf-8"))


def send_message(obj):
    data = json.dumps(obj, ensure_ascii=False) + "\n"
    sys.stdout.write(data)
    sys.stdout.flush()


def handle(msg):
    method = msg.get("method")
    mid = msg.get("id")
    params = msg.get("params") or {}
    if method == "initialize":
        proto = params.get("protocolVersion") or "2024-11-05"
        return {
            "jsonrpc": "2.0",
            "id": mid,
            "result": {
                "protocolVersion": proto,
                "capabilities": {"tools": {"listChanged": False}},
                "serverInfo": {"name": "easyhmi-mcp", "version": "0.1.0"},
            },
        }
    if method in ("notifications/initialized", "initialized"):
        return None
    if method == "ping":
        return {"jsonrpc": "2.0", "id": mid, "result": {}}
    if method == "tools/list":
        return {"jsonrpc": "2.0", "id": mid, "result": {"tools": MCP_TOOLS}}
    if method == "tools/call":
        name = params.get("name")
        arguments = params.get("arguments") or {}
        if name not in HANDLERS:
            return {
                "jsonrpc": "2.0",
                "id": mid,
                "result": {"content": [{"type": "text", "text": json.dumps({"ok": False, "error": f"unknown tool: {name}"})}], "isError": True},
            }
        try:
            result = HANDLERS[name](arguments)
        except Exception as e:
            log("tool error", name, repr(e))
            result = {"ok": False, "error": f"{type(e).__name__}: {e}"}
        return {
            "jsonrpc": "2.0",
            "id": mid,
            "result": {
                "content": [{"type": "text", "text": json.dumps(result, ensure_ascii=False)}],
                "isError": not bool(result.get("ok", False)),
            },
        }
    if method in ("resources/list",):
        return {"jsonrpc": "2.0", "id": mid, "result": {"resources": []}}
    if method in ("prompts/list",):
        return {"jsonrpc": "2.0", "id": mid, "result": {"prompts": []}}
    if mid is None:
        return None
    return {"jsonrpc": "2.0", "id": mid, "error": {"code": -32601, "message": f"Method not found: {method}"}}


def main():
    log("easyhmi-mcp server starting; root=", str(ROOT))
    while True:
        try:
            msg = read_message()
        except Exception as e:
            log("read error", repr(e))
            break
        if msg == "EOF":
            break
        if msg is None:
            continue
        try:
            resp = handle(msg)
        except Exception as e:
            log("handle error", repr(e))
            resp = {"jsonrpc": "2.0", "id": msg.get("id"), "error": {"code": -32603, "message": str(e)}}
        if resp is not None:
            send_message(resp)


if __name__ == "__main__":
    main()
