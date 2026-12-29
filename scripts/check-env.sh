#!/usr/bin/env bash
# 检查 EasyHMI 主机端 / RK3506 交叉编译基础环境
set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
RK3506_ROOT="$(cd "$ROOT/.." && pwd)"
FAIL=0

# 先加载主机端环境，确保使用 ~/.cargo 下的新版 Rust 和本地开发依赖
source "$ROOT/scripts/env-host.sh"

ok()   { printf '[ OK ] %s\n' "$*"; }
fail() { printf '[FAIL] %s\n' "$*"; FAIL=1; }
info() { printf '[INFO] %s\n' "$*"; }

echo "== Rust toolchain =="
if RUSTC="$(command -v rustc 2>/dev/null || true)" && [ -n "$RUSTC" ]; then
    RUST_VER="$(rustc --version)"
    ok "$RUSTC -> $RUST_VER"
    if printf '%s\n' "$RUST_VER" | grep -qE 'rustc 1\.(10[1-9]|1[1-9][0-9])'; then
        ok "Rust >= 1.101 (rs_lvgl 0.19.1 要求)"
    else
        fail "Rust 版本过低，需要 >= 1.101（请 source scripts/env-host.sh）"
    fi
else
    fail "rustc 未找到（请 source scripts/env-host.sh）"
fi
if command -v rustup >/dev/null 2>&1; then
    if rustup target list --installed 2>/dev/null | grep -qx 'armv7-unknown-linux-gnueabihf'; then
        ok "rustup target armv7-unknown-linux-gnueabihf 已安装"
    else
        fail "缺少 rustup target armv7-unknown-linux-gnueabihf"
    fi
else
    fail "rustup 未找到（Rust 交叉编译标准库不可用）"
fi

echo "== Host dev prefix =="
(
    source "$ROOT/scripts/env-host.sh"
    for f in \
        "$EASYHMI_HOST_DEV/usr/include/SDL2/SDL.h" \
        "$EASYHMI_HOST_DEV/usr/include/xf86drm.h" \
        "$EASYHMI_HOST_DEV/usr/include/libevdev-1.0/libevdev/libevdev.h" \
        "$EASYHMI_HOST_DEV/usr/lib/llvm-18/lib/clang/18/include/stddef.h"; do
        [ -f "$f" ] && ok "头文件: $f" || fail "缺少头文件: $f"
    done
    for p in sdl2 libdrm libevdev; do
        if v="$(pkg-config --modversion "$p" 2>/dev/null)"; then
            ok "pkg-config $p = $v"
        else
            fail "pkg-config 无法找到 $p"
        fi
    done
) || true

echo "== RK3506 cross toolchain =="
TOOLCHAIN="${EASYHMI_TOOLCHAIN:-/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot}"
SYSROOT="$TOOLCHAIN/arm-buildroot-linux-gnueabihf/sysroot"
if [ -x "$TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-gcc" ]; then
    ok "$("$TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-gcc" --version | head -1)"
else
    fail "未找到 Buildroot 交叉工具链: $TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-gcc"
fi
for f in \
    "$SYSROOT/usr/include/xf86drm.h" \
    "$SYSROOT/usr/include/drm/drm.h" \
    "$SYSROOT/usr/include/libevdev-1.0/libevdev/libevdev.h" \
    "$SYSROOT/usr/lib/libdrm.so" \
    "$SYSROOT/usr/lib/libevdev.so"; do
    [ -e "$f" ] && ok "sysroot: $f" || fail "sysroot 缺少: $f"
done
if [ -f "$SYSROOT/usr/include/lvgl/lvgl.h" ]; then
    LVGL_MAJOR="$(grep -oE 'LVGL_VERSION_MAJOR [0-9]+' "$SYSROOT/usr/include/lvgl/lvgl.h" | awk '{print $2}')"
    info "SDK sysroot 自带 LVGL ${LVGL_MAJOR}.x（EasyHMI 要求 LVGL 9，使用 rs_lvgl 内置 LVGL 9.6）"
fi

echo "== Kernel display/input support =="
KCONFIG="$RK3506_ROOT/kernel/.config"
if [ -f "$KCONFIG" ]; then
    for opt in CONFIG_DRM_ROCKCHIP CONFIG_ROCKCHIP_VOP CONFIG_DRM_DW_MIPI_DSI CONFIG_DRM_PANEL_SIMPLE CONFIG_INPUT_EVDEV CONFIG_TOUCHSCREEN_GOODIX; do
        grep -q "^${opt}=y" "$KCONFIG" && ok "$opt=y" || fail "内核未启用 $opt"
    done
else
    fail "未找到内核配置: $KCONFIG"
fi

echo "== Hardware link (optional) =="
if lsusb 2>/dev/null | grep -qi 'Rockchip'; then
    info "检测到 Rockchip USB 设备（可能处于 loader/maskrom 模式，需启动系统后验证 DRM/evdev）"
else
    info "当前未检测到 Rockchip USB 设备"
fi

exit "$FAIL"
