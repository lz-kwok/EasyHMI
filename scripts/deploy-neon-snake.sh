#!/usr/bin/env bash
# 通过 ADB 将 NEON SNAKE 部署到 RK3506 并启动
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
"$ROOT/scripts/build-neon-snake.sh" >/dev/null
BIN="$ROOT/target/armv7-unknown-linux-gnueabihf/release/snake-game"
echo "Deploying to RK3506 via ADB..."
adb push "$BIN" /usr/bin/neon-snake >/dev/null
adb shell '
  chmod +x /usr/bin/neon-snake
  kill $(pidof neon-snake) 2>/dev/null || true
  kill $(pidof snake-game) 2>/dev/null || true
  sleep 0.5
  nohup /usr/bin/neon-snake >/tmp/neon-snake.log 2>&1 &
  sleep 1
  echo "--- process ---"
  ps | grep neon-snake | grep -v grep
  echo "--- log ---"
  cat /tmp/neon-snake.log
  pid=$(pidof neon-snake)
  if [ -n "$pid" ]; then
    echo "--- memory ---"
    grep -E "VmRSS|VmSize" /proc/$pid/status 2>/dev/null
  fi
'
