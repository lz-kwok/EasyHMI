#!/usr/bin/env bash
# 交叉编译 RK3506 硬件探针
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
source "$ROOT/scripts/env-rk3506.sh"
OUT="${1:-$ROOT/tests/hardware/drm_evdev_probe}"
"$CC_armv7_unknown_linux_gnueabihf" -O2 -Wall -Wextra \
    "$ROOT/tests/hardware/drm_evdev_probe.c" \
    $(pkg-config --cflags --libs libdrm) \
    -o "$OUT"
echo "built: $OUT"
file "$OUT"
