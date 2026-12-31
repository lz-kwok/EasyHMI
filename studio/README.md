# EasyHMI Studio MVP

```bash
python3 studio/studio_server.py --host 127.0.0.1 --port 8787
# open http://127.0.0.1:8787
```

- `studio_server.py`: stdlib HTTP API + transactional project editing + template creation + rename cascade + compile/sim/deploy wrappers
- `static/`: six-workspace browser UI (Project / Device / Scene / Logic / Simulator / Deploy)

Full user manual and zero-start walkthrough: `../docs/studio-mvp.md`.
Tests: `python3 -m unittest discover -s tests/studio -v`.
