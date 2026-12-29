#!/usr/bin/env bash
# 为 RK3506 交叉编译最小静态 FFmpeg（仅 H.264/MJPEG 软解 + 文件/MP4/MKV/AVI/MJPEG 解复用）
# 产物安装到 target/ffmpeg-arm（默认），供 scripts/build-video-player.sh 链接。
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
source "$ROOT/scripts/env-rk3506.sh"

FFMPEG_VERSION="${FFMPEG_VERSION:-6.1.2}"
PREFIX="${EASYHMI_FFMPEG_PREFIX:-$ROOT/target/ffmpeg-arm}"

if [ -f "$PREFIX/lib/libavcodec.a" ] && [ -f "$PREFIX/include/libavcodec/avcodec.h" ]; then
    echo "FFmpeg already built: $PREFIX"
    exit 0
fi

mkdir -p "$ROOT/target"
SRC_DIR="$ROOT/target/ffmpeg-src"
TARBALL="$ROOT/target/ffmpeg-${FFMPEG_VERSION}.tar.xz"
if [ ! -d "$SRC_DIR" ]; then
    if [ ! -f "$TARBALL" ]; then
        echo "Downloading FFmpeg ${FFMPEG_VERSION}..."
        curl -L --max-time 180 -o "$TARBALL" "https://ffmpeg.org/releases/ffmpeg-${FFMPEG_VERSION}.tar.xz"
    fi
    mkdir -p "$SRC_DIR"
    tar -xJf "$TARBALL" -C "$SRC_DIR" --strip-components=1
fi

cd "$SRC_DIR"
CROSS="$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-"
./configure \
    --prefix="$PREFIX" \
    --arch=arm --cpu=cortex-a7 --target-os=linux \
    --enable-cross-compile --cross-prefix="$CROSS" --sysroot="$EASYHMI_SYSROOT" \
    --enable-static --disable-shared --disable-programs --disable-doc --disable-debug \
    --disable-everything --enable-avcodec --enable-avformat --enable-swscale \
    --enable-protocol=file,pipe \
    --enable-demuxer=mov,matroska,avi,mjpeg,h264,rawvideo \
    --enable-parser=h264,mjpeg \
    --enable-decoder=h264,mjpeg \
    --enable-pthreads --enable-neon --enable-asm --enable-inline-asm \
    --disable-iconv --disable-network --disable-autodetect \
    --extra-cflags='-O3' > "$ROOT/target/ffmpeg-configure.log" 2>&1
make -j"$(nproc)" > "$ROOT/target/ffmpeg-build.log" 2>&1
make install > "$ROOT/target/ffmpeg-install.log" 2>&1
echo "FFmpeg ${FFMPEG_VERSION} installed: $PREFIX"
ls -lh "$PREFIX/lib"/libav*.a "$PREFIX/lib"/libsw*.a
