#!/usr/bin/env bash
# RK3506（armv7-unknown-linux-gnueabihf）交叉编译环境变量
# 用法：source scripts/env-rk3506.sh

EASYHMI_TOOLCHAIN="${EASYHMI_TOOLCHAIN:-/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot}"
EASYHMI_HOST_DEV="${EASYHMI_HOST_DEV:-$HOME/.local/opt/easyhmi-host-dev}"
EASYHMI_SYSROOT="$EASYHMI_TOOLCHAIN/arm-buildroot-linux-gnueabihf/sysroot"
export EASYHMI_TOOLCHAIN EASYHMI_HOST_DEV EASYHMI_SYSROOT

# 2) Buildroot 交叉工具链（GCC 12.4，sysroot glibc 2.38）
case ":$PATH:" in
    *":$EASYHMI_TOOLCHAIN/bin:"*) ;;
    *) export PATH="$EASYHMI_TOOLCHAIN/bin:$PATH" ;;
esac

# 3) 交叉编译 pkg-config 指向 RK3506 sysroot
export PKG_CONFIG_SYSROOT_DIR="$EASYHMI_SYSROOT"
export PKG_CONFIG_LIBDIR="$EASYHMI_SYSROOT/usr/lib/pkgconfig:$EASYHMI_SYSROOT/usr/share/pkgconfig"
export PKG_CONFIG_PATH="$EASYHMI_SYSROOT/usr/lib/pkgconfig:$EASYHMI_SYSROOT/usr/share/pkgconfig"

# 4) cc-rs / Cargo 交叉编译配置
export CC_armv7_unknown_linux_gnueabihf="$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-gcc"
export CXX_armv7_unknown_linux_gnueabihf="$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-g++"
export AR_armv7_unknown_linux_gnueabihf="$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-ar"
export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER="$EASYHMI_TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-gcc"
# libdrm 头文件在 sysroot/usr/include/libdrm 下（<xf86drm.h> 会 include <drm.h>）
export CFLAGS_armv7_unknown_linux_gnueabihf="-I$EASYHMI_SYSROOT/usr/include/libdrm"

# 5) bindgen：使用主机 libclang，同时提供 ARM target sysroot 和 clang 资源头文件
export LIBCLANG_PATH="$EASYHMI_HOST_DEV/usr/lib/x86_64-linux-gnu"
unset BINDGEN_EXTRA_CLANG_ARGS
export BINDGEN_EXTRA_CLANG_ARGS_armv7_unknown_linux_gnueabihf="--sysroot=$EASYHMI_SYSROOT -resource-dir=$EASYHMI_HOST_DEV/usr/lib/llvm-18/lib/clang/18 -isystem $EASYHMI_SYSROOT/usr/include -isystem $EASYHMI_SYSROOT/usr/include/arm-buildroot-linux-gnueabihf"

# 6) 不要使用 sysroot 里的 LVGL 8.4；统一使用 rs_lvgl 内置的 LVGL 9.6
unset LVGL_SYSROOT

# 始终确保 rustup 安装的 1.101+ 工具链位于 PATH 最前（覆盖 Buildroot 自带旧 cargo/rustc）
if [ -d "$HOME/.cargo/bin" ]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
