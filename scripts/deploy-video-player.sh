#!/usr/bin/env bash
# 构建并部署独立视频播放器 /usr/bin/easyhmi-video 到 RK3506。
# 用法：
#   scripts/deploy-video-player.sh [--install-only] [--loop] [视频路径]
# 无视频路径时播放器自动发现 /mnt/sdcard/video 或 /mnt/sdcard 下的首个视频。
# 播放结束（或触摸退出）后进程自动退出并释放 DRM；面板部署脚本会接管回桌面。
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
"$ROOT/scripts/build-video-player.sh" >/dev/null
BIN="$ROOT/target/armv7-unknown-linux-gnueabihf/release/easyhmi-video"

INSTALL_ONLY=0
ARGS=()
for a in "$@"; do
    case "$a" in
        --install-only) INSTALL_ONLY=1 ;;
        *) ARGS+=("$a") ;;
    esac
done

echo "Deploying easyhmi-video to RK3506 via ADB..."
adb push "$BIN" /usr/bin/easyhmi-video >/dev/null
adb shell 'chmod +x /usr/bin/easyhmi-video'
if [ "$INSTALL_ONLY" = "1" ]; then
    echo "installed: /usr/bin/easyhmi-video"
    exit 0
fi

adb shell '
  for name in easyhmi-launcher neon-snake angry-birds snake-game easyhmi-video; do
    pid=$(pidof $name 2>/dev/null || true)
    [ -n "$pid" ] && kill $pid 2>/dev/null || true
  done
  sleep 0.7
'
echo "Running /usr/bin/easyhmi-video ${ARGS[*]:-} ..."
CMD="/usr/bin/easyhmi-video"
if [ "${#ARGS[@]}" -gt 0 ]; then
    CMD="$CMD ${ARGS[*]}"
fi
adb shell "$CMD" 2>&1
