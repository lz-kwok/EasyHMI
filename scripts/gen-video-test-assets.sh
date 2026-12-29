#!/usr/bin/env bash
# 生成 RK3506 720P 视频播放验证片源（主机端 ffmpeg 生成 testsrc2 测试图，H.264/MJPEG）
# 用法：scripts/gen-video-test-assets.sh [--push]
# 产物：target/video-test/；--push 时复制到 TF 卡 /mnt/sdcard/video/
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/target/video-test"
mkdir -p "$OUT"

if [ ! -f "$OUT/h264_baseline_720p30.mp4" ]; then
    ffmpeg -v error -y -f lavfi -i testsrc2=size=1280x720:rate=30:duration=8 \
        -c:v libx264 -profile:v baseline -level 3.1 -preset veryfast \
        -b:v 1500k -maxrate 1800k -bufsize 3000k -g 30 -bf 0 -refs 2 \
        -pix_fmt yuv420p -an "$OUT/h264_baseline_720p30.mp4"
fi
if [ ! -f "$OUT/h264_main_720p30.mp4" ]; then
    ffmpeg -v error -y -f lavfi -i testsrc2=size=1280x720:rate=30:duration=8 \
        -c:v libx264 -profile:v main -level 3.1 -preset veryfast \
        -b:v 2500k -maxrate 3000k -bufsize 4000k -g 30 -bf 2 -refs 3 \
        -pix_fmt yuv420p -an "$OUT/h264_main_720p30.mp4"
fi
if [ ! -f "$OUT/mjpeg_720p30.avi" ]; then
    ffmpeg -v error -y -f lavfi -i testsrc2=size=1280x720:rate=30:duration=8 \
        -c:v mjpeg -q:v 7 -pix_fmt yuvj420p -an "$OUT/mjpeg_720p30.avi"
fi
if [ ! -f "$OUT/h264_high_4m_720p30.mp4" ]; then
    ffmpeg -v error -y -f lavfi -i testsrc2=size=1280x720:rate=30:duration=8 \
        -c:v libx264 -profile:v high -level 3.1 -preset veryfast \
        -b:v 4000k -maxrate 5000k -bufsize 8000k -g 30 -bf 3 -refs 4 \
        -pix_fmt yuv420p -an "$OUT/h264_high_4m_720p30.mp4"
fi
if [ ! -f "$OUT/h264_high_4m_720p60.mp4" ]; then
    ffmpeg -v error -y -f lavfi -i testsrc2=size=1280x720:rate=60:duration=8 \
        -c:v libx264 -profile:v high -level 3.2 -preset veryfast \
        -b:v 4000k -maxrate 6000k -bufsize 8000k -g 60 -bf 2 -refs 3 \
        -pix_fmt yuv420p -an "$OUT/h264_high_4m_720p60.mp4"
fi
if [ ! -f "$OUT/h264_high_4m_1080p30.mp4" ]; then
    ffmpeg -v error -y -f lavfi -i testsrc2=size=1920x1080:rate=30:duration=6 \
        -c:v libx264 -profile:v high -level 4.1 -preset veryfast \
        -b:v 4000k -maxrate 5000k -bufsize 8000k -g 30 -bf 3 -refs 3 \
        -pix_fmt yuv420p -an "$OUT/h264_high_4m_1080p30.mp4"
fi

ls -lh "$OUT"

if [ "${1:-}" = "--push" ]; then
    adb shell 'mkdir -p /mnt/sdcard/video'
    for f in "$OUT"/*.mp4 "$OUT"/*.avi; do
        [ -f "$f" ] || continue
        adb push "$f" "/mnt/sdcard/video/$(basename "$f")" >/dev/null
    done
    adb shell 'sync; ls -lh /mnt/sdcard/video'
fi
