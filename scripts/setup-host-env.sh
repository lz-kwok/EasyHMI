#!/usr/bin/env bash
# 在无 root 权限的情况下准备主机端 SDL2 / libdrm / libevdev / libclang 开发依赖。
# 默认安装到 ~/.local/opt/easyhmi-host-dev，可重复执行；--force 可强制重建。
set -euo pipefail

PREFIX="${EASYHMI_HOST_DEV:-$HOME/.local/opt/easyhmi-host-dev}"
MARKER="$PREFIX/.easyhmi-host-dev-ready"
FORCE=0
[ "${1:-}" = "--force" ] && FORCE=1

if [ -f "$MARKER" ] && [ "$FORCE" -eq 0 ]; then
    echo "Host dev prefix already prepared: $PREFIX"
    echo "Use --force to rebuild."
    exit 0
fi

if [ "$FORCE" -eq 1 ]; then
    rm -rf "$PREFIX"
fi
mkdir -p "$PREFIX"

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

cd "$TMPDIR"
echo "Downloading Debian dev packages (no root required)..."
apt-get download \
    libsdl2-dev \
    libdrm-dev \
    libevdev-dev \
    clang-18 \
    libclang-18-dev \
    libclang-common-18-dev

for deb in ./*.deb; do
    dpkg-deb -x "$deb" "$PREFIX"
done

LIBDIR="$PREFIX/usr/lib/x86_64-linux-gnu"
mkdir -p "$LIBDIR"

# 补齐 Debian 运行时库符号链接（开发包只提供 .so -> .so.N 链接）
if [ -e "$LIBDIR/libSDL2.so" ]; then
    SDL_TARGET="$(readlink "$LIBDIR/libSDL2.so")"
    ln -sfn /lib/x86_64-linux-gnu/libSDL2-2.0.so.0 "$LIBDIR/libSDL2-2.0.so.0"
    [ -n "$SDL_TARGET" ] && ln -sfn /lib/x86_64-linux-gnu/libSDL2-2.0.so.0 "$LIBDIR/$SDL_TARGET"
fi
if [ -e "$LIBDIR/libdrm.so" ]; then
    DRM_TARGET="$(readlink "$LIBDIR/libdrm.so")"
    [ -n "$DRM_TARGET" ] && ln -sfn /lib/x86_64-linux-gnu/libdrm.so.2 "$LIBDIR/$DRM_TARGET"
fi
if [ -e "$LIBDIR/libevdev.so" ]; then
    EVDEV_TARGET="$(readlink "$LIBDIR/libevdev.so")"
    if [ -n "$EVDEV_TARGET" ] && [ -e "/lib/x86_64-linux-gnu/$EVDEV_TARGET" ]; then
        ln -sfn "/lib/x86_64-linux-gnu/$EVDEV_TARGET" "$LIBDIR/$EVDEV_TARGET"
    fi
fi
if [ -e "$LIBDIR/libclang-18.so" ]; then
    CLANG_TARGET="$(readlink "$LIBDIR/libclang-18.so")"
    [ -n "$CLANG_TARGET" ] && ln -sfn /usr/lib/x86_64-linux-gnu/libclang-18.so.18 "$LIBDIR/$CLANG_TARGET"
fi
# 其它 libdrm_*.so 子库链接
for link in "$LIBDIR"/libdrm_*.so; do
    [ -L "$link" ] || continue
    target="$(readlink "$link")"
    if [ ! -e "$link" ] && [ -e "/lib/x86_64-linux-gnu/$target" ]; then
        ln -sfn "/lib/x86_64-linux-gnu/$target" "$link"
    fi
done

# Debian SDL_config.h 通过 <SDL2/_real_SDL_config.h> 间接引用多架构头文件
if [ -f "$PREFIX/usr/include/x86_64-linux-gnu/SDL2/_real_SDL_config.h" ]; then
    ln -sfn ../x86_64-linux-gnu/SDL2/_real_SDL_config.h \
        "$PREFIX/usr/include/SDL2/_real_SDL_config.h"
fi

# sdl2-config 包装：使 cc/bindgen 通过 fallback 也能找到本地前缀的包含目录和链接目录
cat > "$PREFIX/usr/bin/sdl2-config" <<'EOF'
#!/bin/sh
prefix="$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)"
case "${1:-}" in
  --cflags) echo "-I$prefix/usr/include -I$prefix/usr/include/SDL2 -D_REENTRANT" ;;
  --libs) echo "-L$prefix/usr/lib/x86_64-linux-gnu -lSDL2" ;;
  --version) echo "2.30.0" ;;
  --prefix) echo "$prefix" ;;
  *) exit 1 ;;
esac
EOF
chmod +x "$PREFIX/usr/bin/sdl2-config"

touch "$MARKER"
echo "Host dev prefix ready: $PREFIX"
