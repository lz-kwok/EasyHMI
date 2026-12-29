# RK3506 硬件基础验证记录（5 寸屏 + ADB）

日期：2026-12-29  
连接方式：ADB（`adb devices` 显示 `53e97d44f9a979d4 device`）  
验证目标：Display（DRM/KMS + Dumb Buffer + Modeset + Page Flip）与触摸（evdev / Goodix）

## 1. 设备与系统信息

通过 `adb shell` 读取：

| 项 | 实测结果 |
| --- | --- |
| 板卡/设备树 | `Rockchip RK3506G(QFN128) Module V10 Board` |
| 内核 | `Linux rk3506-buildroot 6.1.118 #4 SMP PREEMPT Fri Jul 4 11:52:04 CST 2025 armv7l` |
| 用户态 | Buildroot 2024.02（`linux-6.1-stan-rkr4.3-dirty`） |
| CPU | ARMv7 Processor rev 5（v7l），3 核（`nproc=3`） |
| 内存 | MemTotal 97 MB，当前可用约 27 MB，无 Swap |
| ADB 权限 | `uid=0(root)` |
| 存储/启动 | SPI NAND + UBI 根文件系统 |

> 注意：板端运行的是 **6.1.118**，而当前工作区 `kernel/` 源码为 **6.1.99**；后续重新编译内核/驱动时需确认版本对齐。  
> 97 MB 内存对 LVGL 9 + Rust 来说较紧张，后续需控制帧缓冲和资源占用，并实测常驻/峰值内存。

## 2. 显示子系统验证

### 2.1 DRM 信息

- 设备节点：
  - `/dev/dri/card0`（`crw-rw---- root:video`）
  - `/dev/dri/renderD128`（`crw-rw-rw- root:video`）
- 无 `/dev/fb*`，确认应走 DRM/KMS 路径。
- `/sys/class/backlight/backlight/brightness = 200`，`max_brightness = 255`。

`modetest -M rockchip` 结果：

| 项 | 结果 |
| --- | --- |
| Connector | `id=75`，`DPI-1`，`connected`，modes=1 |
| 模式 | **800x480 @ 73.09Hz**，preferred/driver，pixel clock=30000 |
| 参数 | hdisp=800 hss=806 hse=811 htot=816；vdisp=480 vss=485 vse=493 vtot=503 |
| Encoder | `id=74`，类型 `DPI` |
| CRTC | `id=72` |
| Plane | Primary plane `id=58`，支持格式：`XR24 AR24 XB24 AB24 RG24 BG24 RG16 BG16` |
| CRTC 属性 | 含 `VRR_ENABLED`、`ACLK`、`BACKGROUND`、`GAMMA_LUT` 等 |

实际屏幕为 **800x480**（5 寸屏），与预编译固件包名中的 `MIPI-1024x600` 不同；后续 UI 设计与场景默认分辨率应以实测的 **800x480** 为准。

### 2.2 Dumb Buffer / Modeset / Page Flip 实测

自研探针：`easyhmi/tests/hardware/drm_evdev_probe.c`  
交叉编译与部署脚本：`easyhmi/scripts/build-hw-probe.sh`、`easyhmi/scripts/run-hw-probe.sh`

验证内容：
1. 打开 `/dev/dri/card0`，枚举 connector/encoder/crtc，选择 `DPI-1` 的 800x480 preferred mode。
2. 创建两个 800x480 XRGB8888 Dumb Buffer（`pitch=3200`，每个 `size=1,536,000` 字节），映射内存并 `AddFB`。
3. `drmModeSetCrtc` 完成 Modeset。
4. 双缓冲交替绘制并调用 `drmModePageFlip(..., DRM_MODE_PAGE_FLIP_EVENT, ...)`，等待 `DRM_EVENT_FLIP_COMPLETE`，统计帧率。
5. 结束恢复/清理 DRM 状态。

运行命令：

```bash
cd /home/leon/workspace/rk3506/easyhmi
./scripts/run-hw-probe.sh 45
```

45 秒交互测试实测结果：

```text
DRM connector: id=75 type=17 status=connected modes=1
DRM mode: 800x480@73Hz name="800x480" clock=30000
DRM crtc: id=72
DRM dumb buffer: handle=1 fb=77 pitch=3200 size=1536000
DRM dumb buffer: handle=2 fb=78 pitch=3200 size=1536000
DRM modeset OK: 800x480, dumb buffer + modeset active
SUMMARY: flip_frames=3286 touch_downs=17 touch_reports=200 elapsed=45002ms fps=73.0
```

- **Modeset 成功**
- **Page Flip 成功**：3286 帧 / 45002ms = **73.0 fps**，与 73.09Hz 刷新率匹配
- 画面视觉确认（用户现场确认）：8 色竖条、四角红/绿/蓝/白方向色块、底部移动白色方块均正常显示

### 2.3 重要发现：首次 PageFlip 时序

探针在 Modeset 后**立即**调用 `drmModePageFlip` 会返回 `EINVAL`（`Invalid argument`）；在 Modeset 后加入约 **120ms** 等待（让首次 modeset/vblank 生效）后，Page Flip 稳定工作。

后续自研 DRM 后端或 LVGL DRM 适配必须考虑：
- `drmModeSetCrtc` 后不要立刻首次 flip，等待至少一个 vblank/短暂延时；
- 处理 `DRM_EVENT_FLIP_COMPLETE` 事件，确认帧完成后再复用 buffer。

## 3. 触摸输入验证

### 3.1 设备信息

`/proc/bus/input/devices` 与 `evtest` 输出：

| 项 | 结果 |
| --- | --- |
| 设备名 | `Goodix Capacitive TouchScreen` |
| 总线/ID | bus 0x18, vendor 0x416, product 0x38f |
| sysfs | `/devices/platform/ff040000.i2c/i2c-0/0-005d/input/input0` |
| 节点 | `/dev/input/event0` |
| EV_ABS | `ABS_X` 0..799，`ABS_Y` 0..479，`ABS_MT_SLOT` 0..4，`ABS_MT_POSITION_X/Y` 0..799/0..479，`ABS_MT_TOUCH_MAJOR` 0..255，`ABS_MT_TRACKING_ID` 0..65535 |
| EV_KEY | `BTN_TOUCH` (330) |
| 属性 | `INPUT_PROP_DIRECT` |
| 其它工具 | 板端有 `evtest`、`modetest`，无 `libinput`/`weston` |

### 3.2 触摸事件实测

同一次 45 秒探针测试中，用户触摸/滑动屏幕，探针读取 `/dev/input/event0` 并实时在画面上绘制黄色十字光标：

- 捕获 **17 次按下（TOUCH down）**、**200 条触摸上报（含 move）**
- 原始坐标范围与屏幕 1:1 对应：`ABS_X 0..799` → `screen_x 0..799`，`ABS_Y 0..479` → `screen_y 0..479`
- 示例：

```text
TOUCH down raw=(356,299) screen=(356,299)
TOUCH down raw=(311,268) screen=(311,268)
TOUCH down raw=(296,471) screen=(296,471)
TOUCH move raw=(613,458) screen=(613,458)
TOUCH down raw=(187,252) screen=(187,252)
TOUCH move raw=(102,270) screen=(102,270)
TOUCH up   raw=(464,358)
```

- 触摸、抬起、连续滑动事件均正常上报；画面十字光标随触摸位置变化（用户现场确认显示与触摸正常）。

## 4. 验证结论与状态

| 方案阶段 0 验收项 | 状态 |
| --- | --- |
| 检查 RK3506 DRM 驱动、Connector、显示模式 | 通过：DPI-1，800x480@73.09Hz |
| Dumb Buffer 分配、Modeset、Page Flip | 通过：双缓冲 800x480，73.0fps |
| evdev 触摸输入 | 通过：Goodix，event0，0..799/0..479，按下/移动/抬起完整 |
| PC SDL2 编译运行 | 通过（前面已记录） |
| ARM Linux 交叉编译链路 | 通过（前面已记录） |
| LVGL 9 + Rust DRM 后端真机页面 | 待下一步接入（本次为 C 探针，验证底层显示/输入可用） |

## 5. 复现方式

```bash
cd /home/leon/workspace/rk3506/easyhmi

# 构建并推送运行（默认 15 秒，可传秒数）
./scripts/build-hw-probe.sh
./scripts/run-hw-probe.sh 45

# 或手动
adb push tests/hardware/drm_evdev_probe /tmp/drm_evdev_probe
adb shell chmod +x /tmp/drm_evdev_probe
adb shell /tmp/drm_evdev_probe 30
```

> 说明：探针退出时会尝试恢复原 CRTC；若原 CRTC 没有保留的 framebuffer（当前板端无 compositor），会禁用 CRTC，屏幕可能变黑。重新运行探针/`modetest -s 75@72:800x480` 或后续 EasyHMI 应用会重新点亮屏幕；重启板卡可恢复启动状态。

## 6. 下一步

1. 在现有 `rs_lvgl` 交叉编译基础上，准备 RK3506 自定义 `lv_conf.h`（启用 Linux DRM + evdev），接通 `libdrm`/`libevdev` 链接，实现最小 LVGL 9 真机页面。
2. 验证页面创建/销毁、触摸事件驱动 LVGL 输入、渲染帧率与内存占用（当前板卡仅 97MB 内存）。
3. 将本次探针的 DRM 初始化与首帧延时经验落实到 `ui-lvgl-adapter` 或 `targets/rk3506` 适配层。
4. 后续如重新编译内核，确认内核版本与板端 6.1.118 的差异，避免驱动/DTS 回归。
