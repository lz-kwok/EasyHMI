import importlib.util
import json
import os
import shutil
import threading
import unittest
import urllib.request
from http.server import ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("studio_server", ROOT / "studio" / "studio_server.py")
STUDIO = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(STUDIO)


class StudioServerTest(unittest.TestCase):
    def test_templates_and_existing_project_load(self):
        templates = STUDIO.list_templates()
        self.assertTrue(templates["ok"])
        self.assertTrue(any(t["id"] == "pump_rtu" for t in templates["templates"]))
        payload = STUDIO.get_project("examples/pump_rtu")
        self.assertTrue(payload["ok"])
        self.assertTrue(payload["validation"]["valid"])
        self.assertIn("pressure", payload["device"]["properties"])
        self.assertGreaterEqual(len(payload["manifest"]["scenarios"]), 12)

    def test_new_project_edit_rename_validate_compile_simulate(self):
        project_id = f"studio_test_{os.getpid()}"
        project_rel = f"projects/{project_id}"
        project_dir = ROOT / project_rel
        shutil.rmtree(project_dir, ignore_errors=True)
        try:
            created = STUDIO.new_project({
                "template": "pump_rtu",
                "id": project_id,
                "name": "Studio Test Pump",
                "target": "rk3506_linux",
            })
            self.assertTrue(created["ok"], created)
            self.assertEqual(created["manifest"]["id"], project_id)
            self.assertEqual(created["device"]["id"], f"{project_id}_controller")
            self.assertTrue(created["validation"]["valid"])
            self.assertTrue((project_dir / "generated" / "ir.json").is_file())

            # Invalid edit (deleting a referenced property) must rollback and report errors.
            device = json.loads(json.dumps(created["device"]))
            del device["properties"]["pressure"]
            failed = STUDIO.save_section({"path": project_rel, "section": "device", "data": device})
            self.assertFalse(failed["ok"])
            self.assertTrue(failed["errors"])
            current = STUDIO.get_project(project_rel)
            self.assertIn("pressure", current["device"]["properties"])

            # Valid edit of device property metadata.
            device = json.loads(json.dumps(current["device"]))
            device["properties"]["pressure"]["description"] = "Studio edited pressure"
            saved = STUDIO.save_section({"path": project_rel, "section": "device", "data": device})
            self.assertTrue(saved["ok"], saved)
            self.assertEqual(saved["device"]["properties"]["pressure"]["description"], "Studio edited pressure")

            # Scene edit (title and unit) persists and compiles.
            scene = json.loads(json.dumps(saved["scene"]))
            scene["title"] = "Studio Scene"
            for page in scene["pages"]:
                for widget in page["widgets"]:
                    if widget.get("binding") == "property.pressure":
                        widget["unit"] = "MPaX"
            saved_scene = STUDIO.save_section({"path": project_rel, "section": "scene", "data": scene})
            self.assertTrue(saved_scene["ok"], saved_scene)
            self.assertEqual(saved_scene["scene"]["title"], "Studio Scene")

            # Cascade rename must update device/logic/scene/simulation/scenarios together.
            renamed = STUDIO.rename_property({"path": project_rel, "from": "pressure", "to": "pressure_mpa"})
            self.assertTrue(renamed["ok"], renamed)
            self.assertIn("pressure_mpa", renamed["device"]["properties"])
            self.assertNotIn("pressure", renamed["device"]["properties"])
            self.assertIn("pressure_mpa", renamed["device"]["alarms"]["over_pressure"]["condition"]["property"])
            self.assertIn("pressure_mpa", renamed["simulation"]["sensors"])
            self.assertTrue(any(w.get("binding") == "property.pressure_mpa" for w in renamed["scene"]["pages"][0]["widgets"]))
            self.assertEqual(renamed["device"]["properties"]["pressure_mpa"]["description"], "Studio edited pressure")
            param = json.loads((project_dir / "scenarios" / "parameter_limits.json").read_text())
            self.assertTrue(any(step.get("name") == "pressure_mpa" for step in param["steps"]))
            ir = json.loads((project_dir / "generated" / "ir.json").read_text())
            self.assertIn("pressure_mpa", ir["device"]["properties"])
            self.assertTrue(any(w.get("binding") == "property.pressure_mpa" for w in ir["ui"]["pages"][0]["widgets"]))

            # Simulate a scenario after edits; renamed property scenario should still pass.
            report = STUDIO.simulate_project({
                "path": project_rel,
                "scenario": "scenarios/parameter_limits.json",
                "mode": "report",
            })
            self.assertTrue(report["ok"], report)
            self.assertIn("pressure_mpa", report["result"]["snapshot"]["properties"])
            replay = STUDIO.simulate_project({
                "path": project_rel,
                "scenario": "scenarios/parameter_limits.json",
                "mode": "replay",
            })
            self.assertTrue(replay["ok"] and replay["deterministic"], replay)
        finally:
            shutil.rmtree(project_dir, ignore_errors=True)
            try:
                (ROOT / "projects").rmdir()
            except OSError:
                pass

    def test_http_static_and_api(self):
        server = ThreadingHTTPServer(("127.0.0.1", 0), STUDIO.StudioHandler)
        port = server.server_address[1]
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            base = f"http://127.0.0.1:{port}"
            with urllib.request.urlopen(base + "/api/health", timeout=10) as resp:
                health = json.loads(resp.read().decode())
            self.assertTrue(health["ok"])
            with urllib.request.urlopen(base + "/", timeout=10) as resp:
                html = resp.read().decode()
            self.assertIn("EasyHMI Studio", html)
            with urllib.request.urlopen(base + "/static/app.js", timeout=10) as resp:
                js = resp.read().decode()
            self.assertIn("/api/project/save", js)
            with urllib.request.urlopen(base + "/api/project?path=examples/pump_rtu", timeout=30) as resp:
                payload = json.loads(resp.read().decode())
            self.assertTrue(payload["ok"])
            self.assertTrue(payload["validation"]["valid"])
        finally:
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    unittest.main()
