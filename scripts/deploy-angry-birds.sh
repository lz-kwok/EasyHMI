#!/usr/bin/env bash
# 通过 ADB 将 ANGRY BIRDS 部署到 RK3506 并启动（需先释放 DRM Master）
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
"$ROOT/scripts/build-angry-birds.sh" >/dev/null
BIN="$ROOT/target/armv7-unknown-linux-gnueabihf/release/angry-birds"
echo "Deploying ANGRY BIRDS to RK3506 via ADB..."
adb push "$BIN" /usr/bin/angry-birds >/dev/null
adb shell '
  chmod +x /usr/bin/angry-birds
  for name in neon-snake angry-birds snake-game; do
    pid=$(pidof $name 2>/dev/null || true)
    [ -n "$pid" ] && kill $pid 2>/dev/null || true
  done
  sleep 0.6
  nohup /usr/bin/angry-birds >/tmp/angry-birds.log 2>&1 &
  sleep 1
  echo "--- process ---"
  ps | grep angry-birds | grep -v grep
  echo "--- log ---"
  cat /tmp/angry-birds.log
  pid=$(pidof angry-birds)
  if [ -n "$pid" ]; then
    echo "--- memory ---"
    grep -E "VmRSS|VmSize" /proc/$pid/status 2>/dev/null
  fi
'
