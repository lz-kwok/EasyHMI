#!/usr/bin/env python3
"""EasyHMI Studio MVP local server (stdlib only).

Provides a small browser UI and JSON API for the six workspaces:
Project / Device / Scene / Logic / Simulator / Deploy.

The server reuses the existing EasyHMI compiler/simulator/MCP handlers so
Studio edits, CLI and AI tools operate on the same open project files.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STUDIO_DIR = Path(__file__).resolve().parent
STATIC_DIR = STUDIO_DIR / "static"
TEMPLATES_DIR = ROOT / "templates"
PROJECTS_DIR = ROOT / "projects"

SECTION_FILES = {
    "project": "project.json",
    "device": "device.json",
    "logic": "logic.json",
    "scene": "scene.json",
    "simulation": "simulation.json",
}
ID_RE = re.compile(r"^[a-z][a-z0-9_]*$")


def _load_mcp():
    path = ROOT / "mcp" / "easyhmi_mcp.py"
    spec = importlib.util.spec_from_file_location("easyhmi_mcp_for_studio", path)
    mod = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(mod)
    return mod


MCP = _load_mcp()


def _run(cmd: list[str], timeout: int = 900, env=None):
    try:
        p = subprocess.run(
            cmd,
            cwd=str(ROOT),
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


def _rel(path: Path) -> str:
    return str(path.resolve().relative_to(ROOT.resolve()))


def _safe_project(rel: str, must_exist: bool = True) -> Path:
    if not rel or not isinstance(rel, str):
        raise ValueError("project path is required")
    p = Path(rel)
    if not p.is_absolute():
        p = ROOT / p
    p = p.resolve()
    try:
        p.relative_to(ROOT.resolve())
    except ValueError:
        raise ValueError("project path must be inside easyhmi workspace")
    if must_exist and not (p / "project.json").is_file():
        raise ValueError(f"project.json not found in {rel}")
    return p


def _read_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def _write_json(path: Path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".studio.tmp")
    tmp.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    os.replace(tmp, path)


def _project_payload(project_dir: Path, validation=None, extra=None):
    rel = _rel(project_dir)
    if validation is None:
        validation = MCP.tool_validate_project({"project": rel})
    payload = {
        "ok": True,
        "path": rel,
        "manifest": _read_json(project_dir / "project.json"),
        "device": _read_json(project_dir / "device.json"),
        "logic": _read_json(project_dir / "logic.json"),
        "scene": _read_json(project_dir / "scene.json"),
        "simulation": _read_json(project_dir / "simulation.json")
        if (project_dir / "simulation.json").is_file()
        else None,
        "validation": validation,
    }
    if extra:
        payload.update(extra)
    return payload


def _write_and_validate(project_dir: Path, updates: dict[Path, dict], compile_ir: bool = True):
    """Atomically write files, validate project, rollback on failure, then compile IR."""
    backups: dict[Path, bytes | None] = {
        p: (p.read_bytes() if p.exists() else None) for p in updates
    }
    restored = False

    def rollback():
        nonlocal restored
        if restored:
            return
        restored = True
        for p, content in backups.items():
            if content is None:
                if p.exists():
                    p.unlink()
            else:
                p.write_bytes(content)

    try:
        for p, data in updates.items():
            _write_json(p, data)
        rel = _rel(project_dir)
        validation = MCP.tool_validate_project({"project": rel})
        if not validation.get("valid"):
            rollback()
            return {
                "ok": False,
                "valid": False,
                "errors": validation.get("errors", []),
                "warnings": validation.get("warnings", []),
                "validation": validation,
            }
        compiled = None
        if compile_ir:
            compiled = MCP.tool_compile_project({"project": rel})
            if not compiled.get("ok"):
                rollback()
                validation = MCP.tool_validate_project({"project": rel})
                return {
                    "ok": False,
                    "valid": False,
                    "errors": compiled.get("errors", ["compile failed"]),
                    "warnings": compiled.get("warnings", []),
                    "validation": validation,
                    "compile": compiled,
                }
        return {
            "ok": True,
            "valid": True,
            "validation": validation,
            "compile": compiled,
        }
    except Exception:
        rollback()
        raise


def list_templates():
    templates = []
    if TEMPLATES_DIR.is_dir():
        for d in sorted(TEMPLATES_DIR.iterdir()):
            if not (d / "project.json").is_file():
                continue
            try:
                manifest = _read_json(d / "project.json")
            except Exception as e:
                templates.append({"id": d.name, "name": d.name, "error": str(e)})
                continue
            templates.append(
                {
                    "id": d.name,
                    "name": manifest.get("name", d.name),
                    "target": manifest.get("target"),
                    "path": _rel(d),
                    "description": "工业 RTU 泵控制器：Device/Logic/Scene/Simulation + 12 个确定性场景",
                }
            )
    return {"ok": True, "templates": templates}


def list_projects():
    projects = []
    for base in (ROOT / "examples", PROJECTS_DIR):
        if not base.is_dir():
            continue
        for p in sorted(base.glob("*/project.json")):
            try:
                manifest = _read_json(p)
                projects.append(
                    {
                        "path": _rel(p.parent),
                        "id": manifest.get("id"),
                        "name": manifest.get("name"),
                        "target": manifest.get("target"),
                        "source": "example" if base.name == "examples" else "project",
                    }
                )
            except Exception as e:
                projects.append({"path": _rel(p.parent), "error": str(e)})
    return {"ok": True, "projects": projects}


def get_project(path: str):
    project_dir = _safe_project(path)
    return _project_payload(project_dir)


def new_project(body: dict):
    template_id = str(body.get("template") or "pump_rtu")
    if not ID_RE.match(template_id):
        return {"ok": False, "error": "invalid template id"}
    template_dir = (TEMPLATES_DIR / template_id).resolve()
    try:
        template_dir.relative_to(TEMPLATES_DIR.resolve())
    except ValueError:
        return {"ok": False, "error": "template must be inside templates/"}
    if not (template_dir / "project.json").is_file():
        return {"ok": False, "error": f"template not found: {template_id}"}
    project_id = str(body.get("id") or "").strip()
    if not ID_RE.match(project_id):
        return {"ok": False, "error": "id must match ^[a-z][a-z0-9_]*$"}
    name = str(body.get("name") or project_id).strip()
    target = str(body.get("target") or "rk3506_linux").strip()
    rel = str(body.get("path") or f"projects/{project_id}")
    project_dir = _safe_project(rel, must_exist=False)
    if project_dir.exists() and any(project_dir.iterdir()):
        return {"ok": False, "error": f"target directory already exists and is not empty: {rel}"}
    try:
        project_dir.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(template_dir, project_dir, dirs_exist_ok=True)
        manifest = _read_json(project_dir / "project.json")
        device = _read_json(project_dir / "device.json")
        logic = _read_json(project_dir / "logic.json")
        scene = _read_json(project_dir / "scene.json")
        device_id = f"{project_id}_controller"
        manifest.update({"id": project_id, "name": name, "target": target})
        device.update({"id": device_id, "name": name})
        logic.update({"id": f"{project_id}_logic", "device_id": device_id})
        scene.update({"id": f"{project_id}_overview", "title": name})
        _write_json(project_dir / "project.json", manifest)
        _write_json(project_dir / "device.json", device)
        _write_json(project_dir / "logic.json", logic)
        _write_json(project_dir / "scene.json", scene)
        result = _write_and_validate(
            project_dir,
            {
                p: _read_json(p)
                for p in (
                    project_dir / "project.json",
                    project_dir / "device.json",
                    project_dir / "logic.json",
                    project_dir / "scene.json",
                )
            },
            compile_ir=True,
        )
        if not result.get("ok"):
            shutil.rmtree(project_dir, ignore_errors=True)
            return result
        return _project_payload(
            project_dir,
            validation=result["validation"],
            extra={"compile": result.get("compile")},
        )
    except Exception as e:
        shutil.rmtree(project_dir, ignore_errors=True)
        return {"ok": False, "error": str(e)}


def save_section(body: dict):
    project_dir = _safe_project(str(body.get("path") or ""))
    section = str(body.get("section") or "")
    if section not in SECTION_FILES:
        return {"ok": False, "error": f"unknown section: {section}"}
    data = body.get("data")
    if not isinstance(data, dict):
        return {"ok": False, "error": "data must be a JSON object"}
    result = _write_and_validate(project_dir, {project_dir / SECTION_FILES[section]: data})
    if not result.get("ok"):
        return result
    return _project_payload(project_dir, validation=result["validation"], extra={"compile": result.get("compile")})


def _rename_condition(node, old: str, new: str):
    if isinstance(node, dict):
        if node.get("property") == old:
            node["property"] = new
        for value in node.values():
            _rename_condition(value, old, new)
    elif isinstance(node, list):
        for item in node:
            _rename_condition(item, old, new)


def rename_property(body: dict):
    project_dir = _safe_project(str(body.get("path") or ""))
    old = str(body.get("from") or "")
    new = str(body.get("to") or "")
    if not ID_RE.match(old) or not ID_RE.match(new):
        return {"ok": False, "error": "from/to must match ^[a-z][a-z0-9_]*$"}
    if old == new:
        return {"ok": False, "error": "from and to are identical"}
    files = {name: _read_json(project_dir / file) for name, file in SECTION_FILES.items() if (project_dir / file).is_file()}
    device = files["device"]
    properties = device.get("properties") or {}
    if old not in properties:
        return {"ok": False, "error": f"property not found: {old}"}
    if new in properties:
        return {"ok": False, "error": f"property already exists: {new}"}
    properties[new] = properties.pop(old)
    # Device commands/alarms/constraints/protocol bindings.
    for cmd in (device.get("commands") or {}).values():
        _rename_condition(cmd.get("preconditions", []), old, new)
    for alarm in (device.get("alarms") or {}).values():
        _rename_condition(alarm.get("condition", {}), old, new)
    _rename_condition(device.get("constraints", {}), old, new)
    for proto in (device.get("protocols") or {}).values():
        for binding in proto.get("bindings", []):
            if binding.get("property") == old:
                binding["property"] = new
    # Logic conditions/actions.
    logic = files["logic"]
    for transition in logic.get("transitions", []):
        if transition.get("condition"):
            _rename_condition(transition["condition"], old, new)
        for action in transition.get("actions", []):
            if action.get("type") == "set_property" and action.get("property") == old:
                action["property"] = new
    # Scene property bindings.
    scene = files["scene"]
    for page in scene.get("pages", []):
        for widget in page.get("widgets", []):
            if widget.get("binding") == f"property.{old}":
                widget["binding"] = f"property.{new}"
    # Simulation mappings.
    sim = files.get("simulation")
    if isinstance(sim, dict):
        sensors = sim.get("sensors")
        if isinstance(sensors, dict) and old in sensors:
            sensors[new] = sensors.pop(old)
        for item in (sim.get("io") or {}).get("di", []):
            if item.get("property") == old:
                item["property"] = new
        for item in (sim.get("io") or {}).get("do", []):
            if item.get("property") == old:
                item["property"] = new
        for key in ("adc", "pwm"):
            for item in sim.get(key, []):
                if item.get("property") == old:
                    item["property"] = new
    updates: dict[Path, dict] = {
        project_dir / SECTION_FILES[name]: data for name, data in files.items()
    }
    # Update scenario property/name references.
    for scenario_rel in _read_json(project_dir / "project.json").get("scenarios", []):
        sp = project_dir / scenario_rel
        if not sp.is_file():
            continue
        scenario = _read_json(sp)
        changed = False
        for step in scenario.get("steps", []):
            if step.get("action") in ("set_property", "expect_property", "sensor_noise") and step.get("name") == old:
                step["name"] = new
                changed = True
        if changed:
            updates[sp] = scenario
    result = _write_and_validate(project_dir, updates)
    if not result.get("ok"):
        return result
    return _project_payload(
        project_dir,
        validation=result["validation"],
        extra={"compile": result.get("compile"), "renamed": {"from": old, "to": new}},
    )


def validate_project(path: str):
    project_dir = _safe_project(path)
    return MCP.tool_validate_project({"project": _rel(project_dir)})


def compile_project(path: str):
    project_dir = _safe_project(path)
    return MCP.tool_compile_project({"project": _rel(project_dir)})


def simulate_project(body: dict):
    project_dir = _safe_project(str(body.get("path") or ""))
    scenario = str(body.get("scenario") or "")
    mode = str(body.get("mode") or "report")
    if not scenario:
        return {"ok": False, "error": "scenario is required"}
    rel = _rel(project_dir)
    if mode == "replay":
        return MCP.tool_run_replay_test({"project": rel, "scenario": scenario})
    if mode == "run":
        return MCP.tool_run_behavior_sim({"project": rel, "scenario": scenario})
    if mode == "report":
        rc, report, out = MCP._run_sim_cli(rel, scenario, ["--report"])
        if isinstance(report, dict):
            report["exit_code"] = rc
            return report
        return {"ok": False, "exit_code": rc, "output_tail": out[-3000:]}
    return {"ok": False, "error": f"unknown simulate mode: {mode}"}


def deploy_project(body: dict):
    project_dir = _safe_project(str(body.get("path") or ""))
    action = str(body.get("action") or "deploy")
    if action == "status":
        rc, out = _run(["adb", "shell", "pidof easyhmi-launcher; pidof pump-hmi; cat /proc/uptime"], timeout=20)
        return {"ok": rc == 0, "output": out.strip()}
    if action == "restore":
        rc, out = _run(["bash", str(ROOT / "scripts" / "restore-desktop.sh")], timeout=60)
        return {"ok": rc == 0, "action": action, "exit_code": rc, "output": out[-2000:]}
    if action == "deploy":
        rc, out = _run(
            ["bash", str(ROOT / "scripts" / "deploy-studio-project.sh"), _rel(project_dir)],
            timeout=900,
        )
        return {"ok": rc == 0, "action": action, "project": _rel(project_dir), "exit_code": rc, "output": out[-4000:]}
    return {"ok": False, "error": f"unknown deploy action: {action}"}


def handle_get(path: str, query: dict):
    if path == "/api/health":
        return {"ok": True, "name": "easyhmi-studio-mvp", "root": str(ROOT)}
    if path == "/api/templates":
        return list_templates()
    if path == "/api/projects":
        return list_projects()
    if path == "/api/project":
        return get_project(query.get("path", ""))
    return {"ok": False, "error": f"unknown endpoint: {path}"}


def handle_post(path: str, body: dict):
    if path == "/api/project/new":
        return new_project(body)
    if path == "/api/project/save":
        return save_section(body)
    if path == "/api/project/rename_property":
        return rename_property(body)
    if path == "/api/validate":
        return validate_project(str(body.get("path") or ""))
    if path == "/api/compile":
        return compile_project(str(body.get("path") or ""))
    if path == "/api/simulate":
        return simulate_project(body)
    if path == "/api/deploy":
        return deploy_project(body)
    return {"ok": False, "error": f"unknown endpoint: {path}"}


class StudioHandler(BaseHTTPRequestHandler):
    server_version = "EasyHMIStudio/0.1"

    def log_message(self, fmt, *args):
        sys.stderr.write("[studio] " + fmt % args + "\n")

    def _send_json(self, obj, status=200):
        data = json.dumps(obj, ensure_ascii=False).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def _send_file(self, path: Path):
        if not path.is_file():
            self.send_error(404)
            return
        ctype = {
            ".html": "text/html; charset=utf-8",
            ".js": "application/javascript; charset=utf-8",
            ".css": "text/css; charset=utf-8",
            ".json": "application/json; charset=utf-8",
        }.get(path.suffix, "application/octet-stream")
        data = path.read_bytes()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path
        if path == "/" or path == "/index.html":
            self._send_file(STATIC_DIR / "index.html")
            return
        if path.startswith("/static/"):
            rel = path[len("/static/"):]
            target = (STATIC_DIR / rel).resolve()
            try:
                target.relative_to(STATIC_DIR.resolve())
            except ValueError:
                self.send_error(403)
                return
            self._send_file(target)
            return
        if path.startswith("/api/"):
            query = {k: v[0] for k, v in urllib.parse.parse_qs(parsed.query).items()}
            try:
                self._send_json(handle_get(path, query))
            except Exception as e:
                self._send_json({"ok": False, "error": str(e)}, status=400)
            return
        self.send_error(404)

    def do_POST(self):
        parsed = urllib.parse.urlparse(self.path)
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length) if length else b"{}"
        try:
            body = json.loads(raw.decode("utf-8") or "{}")
            if not isinstance(body, dict):
                raise ValueError("request body must be an object")
            result = handle_post(parsed.path, body)
            status = 200 if result.get("ok", False) or result.get("valid", False) else 200
            self._send_json(result, status=status)
        except Exception as e:
            self._send_json({"ok": False, "error": str(e)}, status=400)


def main():
    parser = argparse.ArgumentParser(description="EasyHMI Studio MVP local server")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8787)
    args = parser.parse_args()
    server = ThreadingHTTPServer((args.host, args.port), StudioHandler)
    print(f"EasyHMI Studio MVP: http://{args.host}:{args.port}  (root={ROOT})", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
