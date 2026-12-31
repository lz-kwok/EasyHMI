#!/usr/bin/env bash
# 停止当前 DRM 应用并恢复 easyhmi-launcher 桌面
set -euo pipefail
adb shell '
  for name in easyhmi-launcher neon-snake angry-birds snake-game easyhmi-video pump-hmi; do
    pid=$(pidof $name 2>/dev/null || true)
    [ -n "$pid" ] && kill $pid 2>/dev/null || true
  done
  sleep 0.6
  nohup /usr/bin/easyhmi-launcher >/tmp/easyhmi-launcher.log 2>&1 &
  sleep 1
  pidof easyhmi-launcher
  tail -n 5 /tmp/easyhmi-launcher.log 2>/dev/null || true
'
