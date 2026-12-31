#!/usr/bin/env bash
# 构建并部署模拟 Android 桌面、NEON SNAKE、ANGRY BIRDS、视频播放器到 RK3506，启动桌面
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
source "$ROOT/scripts/env-rk3506.sh"
cargo build --release --target armv7-unknown-linux-gnueabihf --manifest-path "$ROOT/Cargo.toml" >/dev/null
"$ROOT/scripts/build-video-player.sh" >/dev/null
STRIP="$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-strip"
REL="$ROOT/target/armv7-unknown-linux-gnueabihf/release"
cp "$REL/easyhmi-launcher" /tmp/easyhmi-launcher
cp "$REL/snake-game" /tmp/neon-snake
cp "$REL/angry-birds" /tmp/angry-birds
cp "$REL/easyhmi-video" /tmp/easyhmi-video
cp "$REL/pump-hmi" /tmp/pump-hmi
"$STRIP" /tmp/easyhmi-launcher /tmp/neon-snake /tmp/angry-birds /tmp/easyhmi-video /tmp/pump-hmi
echo "Deploying EasyHMI desktop + games + video player to RK3506 via ADB..."
adb push /tmp/easyhmi-launcher /usr/bin/easyhmi-launcher >/dev/null
adb push /tmp/neon-snake /usr/bin/neon-snake >/dev/null
adb push /tmp/angry-birds /usr/bin/angry-birds >/dev/null
adb push /tmp/easyhmi-video /usr/bin/easyhmi-video >/dev/null
adb push /tmp/pump-hmi /usr/bin/pump-hmi >/dev/null
adb shell '
  chmod +x /usr/bin/easyhmi-launcher /usr/bin/neon-snake /usr/bin/angry-birds /usr/bin/easyhmi-video /usr/bin/pump-hmi
  for name in easyhmi-launcher neon-snake angry-birds snake-game easyhmi-video pump-hmi; do
    pid=$(pidof $name 2>/dev/null || true)
    [ -n "$pid" ] && kill $pid 2>/dev/null || true
  done
  sleep 0.6
  nohup /usr/bin/easyhmi-launcher >/tmp/easyhmi-launcher.log 2>&1 &
  sleep 1
  echo "--- process ---"
  ps | grep easyhmi-launcher | grep -v grep
  echo "--- log ---"
  cat /tmp/easyhmi-launcher.log
  pid=$(pidof easyhmi-launcher)
  if [ -n "$pid" ]; then
    echo "--- memory ---"
    grep -E "VmRSS|VmSize" /proc/$pid/status 2>/dev/null
  fi
'
