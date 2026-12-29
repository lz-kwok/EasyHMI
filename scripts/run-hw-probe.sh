#!/usr/bin/env bash
# 交叉编译并通过 ADB 在 RK3506 上运行硬件探针
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DURATION="${1:-15}"
"$ROOT/scripts/build-hw-probe.sh" >/dev/null
adb push "$ROOT/tests/hardware/drm_evdev_probe" /tmp/drm_evdev_probe >/dev/null
adb shell "chmod +x /tmp/drm_evdev_probe && /tmp/drm_evdev_probe $DURATION"
