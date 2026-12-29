#!/usr/bin/env bash
# 主机端（PC Simulator）开发环境变量
# 用法：source scripts/env-host.sh

EASYHMI_HOST_DEV="${EASYHMI_HOST_DEV:-$HOME/.local/opt/easyhmi-host-dev}"
EASYHMI_BUILDROOT_TOOLCHAIN="${EASYHMI_BUILDROOT_TOOLCHAIN:-/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot}"
export EASYHMI_HOST_DEV EASYHMI_BUILDROOT_TOOLCHAIN

# 2) 主机端开发依赖（用户级本地前缀）及工具
case ":$PATH:" in
    *":$EASYHMI_HOST_DEV/usr/bin:"*) ;;
    *) export PATH="$EASYHMI_HOST_DEV/usr/bin:$PATH" ;;
esac
if [ -d "$EASYHMI_BUILDROOT_TOOLCHAIN/bin" ]; then
    case ":$PATH:" in
        *":$EASYHMI_BUILDROOT_TOOLCHAIN/bin:"*) ;;
        *) export PATH="$EASYHMI_BUILDROOT_TOOLCHAIN/bin:$PATH" ;;
    esac
fi

# 3) pkg-config 指向主机端本地 sysroot（SDL2 / libdrm / libevdev 开发包）
export PKG_CONFIG_PATH="$EASYHMI_HOST_DEV/usr/lib/x86_64-linux-gnu/pkgconfig"
export PKG_CONFIG_LIBDIR="$EASYHMI_HOST_DEV/usr/lib/x86_64-linux-gnu/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR="$EASYHMI_HOST_DEV"

# 4) bindgen / libclang（libclang-18 + clang 资源头文件在本地前缀中）
export LIBCLANG_PATH="$EASYHMI_HOST_DEV/usr/lib/x86_64-linux-gnu"
export BINDGEN_EXTRA_CLANG_ARGS="-resource-dir=$EASYHMI_HOST_DEV/usr/lib/llvm-18/lib/clang/18"

# 5) 清理可能残留的交叉编译环境，避免污染 PC 构建
unset CC_armv7_unknown_linux_gnueabihf
unset CXX_armv7_unknown_linux_gnueabihf
unset AR_armv7_unknown_linux_gnueabihf
unset CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER
unset BINDGEN_EXTRA_CLANG_ARGS_armv7_unknown_linux_gnueabihf
unset LVGL_SYSROOT

# 始终确保 rustup 安装的 1.101+ 工具链位于 PATH 最前（覆盖 Buildroot 自带旧 cargo/rustc）
if [ -d "$HOME/.cargo/bin" ]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
