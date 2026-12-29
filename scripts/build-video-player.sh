#!/usr/bin/env bash
# 交叉编译 RK3506 视频播放器（FFmpeg 软解 + RGA 转换缩放 + DRM 输出）
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
source "$ROOT/scripts/env-rk3506.sh"

FFMPEG_PREFIX="${EASYHMI_FFMPEG_PREFIX:-$ROOT/target/ffmpeg-arm}"
if [ ! -f "$FFMPEG_PREFIX/lib/libavcodec.a" ]; then
    "$ROOT/scripts/build-ffmpeg-arm.sh"
fi

OUT_DIR="$ROOT/target/armv7-unknown-linux-gnueabihf/release"
mkdir -p "$OUT_DIR"
OUT="${1:-$OUT_DIR/easyhmi-video}"
CC="${CC_armv7_unknown_linux_gnueabihf:-$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-gcc}"

"$CC" -O2 -Wall -Wextra \
    -I"$FFMPEG_PREFIX/include" \
    "$ROOT/native/video-player/main.c" \
    -L"$FFMPEG_PREFIX/lib" -lavformat -lavcodec -lavutil \
    $(pkg-config --cflags --libs libdrm) \
    -lrga -lpthread -lm -latomic \
    -o "$OUT"

STRIP="$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-strip"
"$STRIP" "$OUT"
echo "built: $OUT ($(stat -c%s "$OUT") bytes)"
file "$OUT"
