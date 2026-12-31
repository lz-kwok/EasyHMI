#!/usr/bin/env bash
# 构建并部署工业 RTU 泵控制器垂直切片 HMI 到 RK3506
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
source "$ROOT/scripts/env-rk3506.sh"
cargo build --release --target armv7-unknown-linux-gnueabihf -p pump-hmi >/dev/null
STRIP="$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-strip"
BIN="$ROOT/target/armv7-unknown-linux-gnueabihf/release/pump-hmi"
cp "$BIN" /tmp/pump-hmi
"$STRIP" /tmp/pump-hmi
echo "Deploying pump-hmi to RK3506 via ADB..."
adb push /tmp/pump-hmi /usr/bin/pump-hmi >/dev/null
adb shell '
  chmod +x /usr/bin/pump-hmi
  for name in easyhmi-launcher neon-snake angry-birds snake-game easyhmi-video pump-hmi; do
    pid=$(pidof $name 2>/dev/null || true)
    [ -n "$pid" ] && kill $pid 2>/dev/null || true
  done
  sleep 0.6
  nohup /usr/bin/pump-hmi >/tmp/pump-hmi.log 2>&1 &
  sleep 1
  echo "--- process ---"
  ps | grep pump-hmi | grep -v grep
  echo "--- log ---"
  cat /tmp/pump-hmi.log
  pid=$(pidof pump-hmi)
  if [ -n "$pid" ]; then
    echo "--- memory ---"
    grep -E "VmRSS|VmSize" /proc/$pid/status 2>/dev/null
  fi
'
