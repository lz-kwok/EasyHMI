#!/usr/bin/env bash
# 部署 RK3506 快速启动优化：
# 1) 提前到 S00 启动 easyhmi-launcher，并等待 UI ready 后再继续其他服务
# 2) ADB 的 usbdevice 服务提前到 S00，桌面显示后尽快可用
# 3) wifibt-init 整体后台化，消除启动路径上的 1.7s 阻塞
# 4) 降低启动阶段串口 console loglevel，减少 AICWF 日志刷屏开销
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
INIT_SRC="$ROOT/targets/rk3506/init.d"

if [ -z "$(adb devices | awk 'NR>1 && $2=="device" {print $1; exit}')" ]; then
    echo "No ADB device connected" >&2
    exit 1
fi

TOOLCHAIN="${EASYHMI_TOOLCHAIN:-/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot}"
CC="$TOOLCHAIN/bin/arm-buildroot-linux-gnueabihf-gcc"
echo "Building easyhmi-boot helper..."
"$CC" -O2 -s -o /tmp/easyhmi-boot "$ROOT/native/easyhmi-boot/easyhmi-boot.c"

echo "Deploying RK3506 fast-boot init scripts via ADB..."
adb push /tmp/easyhmi-boot /usr/bin/easyhmi-boot >/dev/null
adb push "$INIT_SRC/S99easyhmi-launcher" /etc/init.d/S99easyhmi-launcher >/dev/null
adb push "$INIT_SRC/S36wifibt-init.sh" /etc/init.d/S36wifibt-init.sh >/dev/null
adb push "$INIT_SRC/S00usbdevice.sh" /etc/init.d/S00usbdevice.sh >/dev/null
adb push "$ROOT/targets/rk3506/sysctl.d/99-easyhmi-boot.conf" /etc/sysctl.d/99-easyhmi-boot.conf >/dev/null
adb push "$ROOT/targets/rk3506/inittab" /etc/inittab >/dev/null

adb shell '
  set -e
  chmod +x /usr/bin/easyhmi-boot /etc/init.d/S99easyhmi-launcher /etc/init.d/S36wifibt-init.sh /etc/init.d/S00usbdevice.sh
  rm -f /etc/init.d/S50usbdevice.sh
  ln -sf S99easyhmi-launcher /etc/init.d/S00easyhmi-launcher
  mkdir -p /etc/sysctl.d
  sync
  ls -la /usr/bin/easyhmi-boot /etc/init.d/S00easyhmi-launcher /etc/init.d/S00usbdevice.sh \
         /etc/init.d/S36wifibt-init.sh /etc/init.d/S99easyhmi-launcher \
         /etc/sysctl.d/99-easyhmi-boot.conf
'
echo "Done. Reboot the device to apply: adb reboot"
