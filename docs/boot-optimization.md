# RK3506 开机到桌面耗时优化记录

测试日期：2026-12-31  
测试对象：RK3506 Buildroot 2024.02，`/usr/bin/easyhmi-launcher`，800×480 DRM/KMS

## 1. 优化前耗时

临时改造 `rcS` 对每个 `S??` 脚本记录 `/proc/uptime`，实测一次冷启动：

| 阶段 | 时间点 |
| --- | ---: |
| 内核启动 → 进入 init | 2.17s |
| 各 init 脚本串行执行 | 2.17 → 8.12s |
| 其中 `S36wifibt-init.sh` | 4.49 → 6.23s（阻塞 1.74s） |
| 其中 `S41dhcpcd` | 6.60 → 7.21s（0.61s） |
| 其中 `S50sshd` | 7.23 → 7.81s（0.58s） |
| `S99easyhmi-launcher` 拉起进程 | 8.12s |
| Launcher 输出 `Android-style home ready` | 9.05s |
| 首次 DRM modeset / 桌面显示 | 10.11s |

主要问题：

1. 桌面启动脚本 `S99easyhmi-launcher` 排在最后，所有无关服务先串行执行。
2. `S36wifibt-init.sh` 同步阻塞 1.74s（多次调用 `wifibt-util.sh`）。
3. 网络、DHCP、SSH、蓝牙、dbus、irqbalance 都在桌面之前启动。
4. WiFi AIC8800 驱动加载时约 290 行 `AICWFDBG` 内核日志经串口 console 输出，抢占 CPU。

## 2. 已实施的优化

### 2.1 桌面提前到 `S00`

- 新增软链接 `/etc/init.d/S00easyhmi-launcher -> S99easyhmi-launcher`
- `S99easyhmi-launcher` 启动 launcher 后通过 FIFO 阻塞等待首帧完成，零轮询开销，并带 5s 超时保护
- 保留原 `S99easyhmi-launcher` 的 `start/stop/restart` 管理接口，重复执行幂等

### 2.2 ADB 服务提前

- `/etc/init.d/S50usbdevice.sh` 迁移为 `/etc/init.d/S00usbdevice.sh`
- 桌面启动后立即配置 USB gadget/ADB，ADB 可用时间约 5.4s（优化前约 11.7s）

### 2.3 WiFi/BT 初始化后台化

- `S36wifibt-init.sh` 的 `start/restart` 改为后台执行，日志写入 `/tmp/wifibt-init.log`
- 消除启动路径上的 1.74s 同步阻塞，WiFi/BT 功能不变

### 2.4 降低串口 console 日志级别

- 新增 `/etc/sysctl.d/99-easyhmi-boot.conf`：`kernel.printk = 4 4 1 7`
- 抑制启动阶段 warning/info 级日志直接刷串口，仍保留在内核 ring buffer 与 syslog

### 2.5 回归检查

优化后重启两次验证：

- 桌面 `easyhmi-launcher` 正常运行，单线程、VmRSS 约 8.9 MiB
- 日志 `EASYHMI LAUNCHER Android-style home ready`
- `adbd`、`sshd`、`dhcpcd`、`bluetoothd`、`dbus-daemon`、`irqbalance`、`input-event-daemon` 均正常启动
- WiFi 驱动 `aic8800_fdrv` 加载成功，`wlan0` 创建成功

## 3. 优化后结果

| 指标 | 优化前 | 优化后 | 改善 |
| --- | ---: | ---: | ---: |
| 首次 DRM modeset / 桌面显示 | 10.113s | **3.264s / 3.279s** | **缩短约 6.85s（约 68%）** |
| ADB 可用时设备 uptime | 11.71s | **约 5.4s** | 缩短约 6.3s |
| 桌面就绪日志 | 正常 | 正常 | 无回归 |

> 时间均以设备内核时钟/`uptime` 计，不含上电到 U-Boot 阶段。

## 4. 复现部署

板端脚本与 sysctl 配置已保存在：

- `targets/rk3506/init.d/S99easyhmi-launcher`
- `targets/rk3506/init.d/S36wifibt-init.sh`
- `targets/rk3506/init.d/S00usbdevice.sh`
- `targets/rk3506/sysctl.d/99-easyhmi-boot.conf`

部署命令：

```bash
cd /home/leon/workspace/rk3506/easyhmi
./scripts/deploy-fast-boot.sh
adb reboot
```

## 5. 阶段 1 优化（2026-12-31 续）

### 5.1 内核启动参数静默

板端 `boot` 分区（`mtd4`）为 FIT 镜像（fdt + kernel），原 DTB `chosen/bootargs` 为：

```text
earlycon=uart8250,mmio32,0xff0a0000 console=ttyFIQ0 ubi.mtd=5 root=ubi0:rootfs rw rootfstype=ubifs rootwait snd_aloop.index=7 snd_aloop.use_raw_jiffies=1
```

已改为：

```text
console=ttyFIQ0 quiet loglevel=3 ubi.mtd=5 root=ubi0:rootfs rw rootfstype=ubifs rootwait snd_aloop.index=7 snd_aloop.use_raw_jiffies=1
```

同步更新源码：

- `kernel/arch/arm/boot/dts/rk3506-iot-v10.dtsi`
- `rk3506_linux6.1_bsp/vanxoak/iot/kernel/0001-rk3506-iot-dts-config-add.patch`

板端操作：备份原 `mtd4` 到 `/userdata/boot_mtd4.orig.bak`，用修改后的 DTB 重新打包 FIT 并写入 `mtd4`，写入后已校验 readback 一致。内核仍保留 `console=ttyFIQ0` 供串口调试，但 `quiet loglevel=3` 抑制启动阶段 info/warn 串口输出；内核日志仍保留在 ring buffer / `/var/log/messages`。

### 5.2 Launcher 两阶段渲染与首帧通知

- `crates/launcher/src/ui.rs`：`Ui::new()` 只渲染第 1 页；第 2 页与小应用画布按需首次使用时渲染（`ensure_page_ready()` / `refresh_app()`）
- `crates/launcher/src/main.rs`：构建完成后调用 `lv_refr_now()` 强制提交首帧，再通过 `EASYHMI_READY_FIFO` 通知启动脚本
- `targets/rk3506/init.d/S99easyhmi-launcher`：使用 FIFO + `timeout` 阻塞等待首帧，替换原先 `grep + sleep 0.01` 轮询及固定 `sleep 0.15`

验证：`EASYHMI_VIEW=page0/page1/calendar/calculator` 快照均正常；模拟滑动手势后截图与 page1 截图逐字节一致。

### 5.3 阶段 1 实测结果

两次重启实测：

| 指标 | 阶段 0 优化后 | 阶段 1 优化后 | 改善 |
| --- | ---: | ---: | ---: |
| 内核进入 init | 2.169s | **1.520s / 1.524s** | -0.65s |
| 首次 DRM modeset / 桌面显示 | 3.264s / 3.279s | **2.314s / 2.322s** | -0.97s |
| ADB 可用时设备 uptime | 约 5.4s | **约 4.9s** | -0.5s |

> 阶段 1 后内核剩余耗时主要在真实驱动初始化：双 GMAC probe 约 268ms、UBI scan 约 378ms、USB host 枚举约 198ms、Goodix probe 约 94ms，属于阶段 2 内核/驱动裁剪范围。

## 6. 阶段 2 优化（内核 6.1.99 裁剪与延迟加载）

### 6.1 内核与模块改动

基于独立内核源码 `kernel/`（6.1.99）按阶段 2 配置重编，并部署新内核到 `mtd4`、新模块到 `/lib/modules/6.1.99`：

- `CONFIG_USB_DWC2=m`：USB host/gadget 改为模块；`S00usbdevice.sh` 在桌面首帧后 `modprobe dwc2`，将 USB host 枚举移出内核启动路径
- `CONFIG_STMMAC_ETH=m` / `CONFIG_DWMAC_ROCKCHIP=m`：双 GMAC 改为模块
- `CONFIG_CAN_ROCKCHIP=m` / `CONFIG_CANFD_RK3576=m`：CAN 改为模块
- 禁用 Media/V4L2/摄像头、MIPI DSI、SII902X、多余触摸驱动和传感器
- 启用 `CONFIG_MTD_UBI_FASTMAP=y`、`CONFIG_ROCKCHIP_THUNDER_BOOT=y`、`CONFIG_ROCKCHIP_THUNDER_BOOT_DEFER_FREE_MEMBLOCK=y`、`CONFIG_INITCALL_ASYNC=y`
- AIC8800 WiFi/BT 模块按 `CONFIG_PLATFORM_ROCKCHIP=n CONFIG_PLATFORM_UBUNTU=y` 重建，保证固件路径为 `/lib/firmware/aic8800DC/...`

配置文件已整理为 `targets/rk3506/kernel-fastboot.config`。

### 6.2 重要注意事项

- 设备最终启动使用的是原始设备 DTB + quiet bootargs 的版本，已保存在 `targets/rk3506/rk3506g-iot-v10-quiet.dtb`；直接使用独立内核源码树重新编译出的另一版 DTB 会导致设备启动异常，因此本次未采用该 DTB。
- `CONFIG_INITCALL_ASYNC` 已编入内核，但**不要传 `initcall_nr_threads=-1`**：实测可出现偶发启动失败，收益仅约 70ms，不划算。
- 启用 `MTD_UBI_FASTMAP` 后由于 rootfs UBI 无可用 PEB 且未启用 `fm_autoconvert`，启动仍走全量 UBI scan（约 390ms），尚未实际获得加速。
- AIC8800 模块加载前根文件系统 `/vendor/etc/firmware` 符号链接保持原样；固件实际由 `/lib/firmware/aic8800DC` 提供，实测 `wlan0` 正常创建。

### 6.3 阶段 2 实测结果

两次稳定重启实测（不启用 `initcall_nr_threads`）：

| 指标 | 阶段 1 后 | 阶段 2 后 | 改善 |
| --- | ---: | ---: | ---: |
| 内核进入 init | 1.520s / 1.524s | **1.182s / 1.186s / 1.189s** | 约 -0.34s |
| 首次 DRM modeset / 桌面显示 | 2.314s / 2.322s | **1.957s / 1.965s / 1.964s** | 约 -0.35s |
| 相对最初基线 | 10.113s | **约 1.96s** | **约 -8.15s** |

阶段 2 后剩余主要耗时：

- 内核早期启动 + 镜像解压等约 0.48s
- UBI rootfs 全量 scan 约 0.39s
- Goodix 触摸 probe 约 0.09s
- 用户态 init → launcher 首帧显示约 0.78s

当前设备运行：内核 `6.1.99`，`easyhmi-launcher` 单线程正常，ADB、`wlan0`、`eth0/eth1`、`can0/can1`、启动脚本服务均已验证正常。

### 6.4 用户态启动顺序进一步提前（inittab）

在阶段 2 基础上继续优化 `/etc/inittab`（已保存到 `targets/rk3506/inittab`）：

- 提前挂载 `/proc`，避免早期脚本/工具因 `/proc` 尚未挂载而失效
- 提前挂载 `/tmp`，使 launcher 的日志与 FIFO 立即可用
- 将 `/etc/init.d/S00easyhmi-launcher start` 从 `rcS` 内部提前到 `inittab` 的 sysinit 阶段，在挂载 `/var/log`、`/run`、`rcS.early`、symlink、hostname 和完整 `rcS` 之前执行
- 桌面首帧显示后再继续其余系统服务

实测结果：

| 指标 | 阶段 2 后 | inittab 提前后 | 改善 |
| --- | ---: | ---: | ---: |
| 内核进入 init | 1.182–1.189s | **1.187–1.199s** | 持平 |
| 首次 DRM modeset / 桌面显示 | 1.957–1.965s | **1.854–1.867s** | 约 -0.10s |
| 相对最初 10.113s 基线 | - | **约 1.85s** | 缩短约 8.25s |

验证：重启后 `easyhmi-launcher`、ADB、`wlan0`、`eth0/eth1`、`can0/can1` 均正常，桌面日志正常。

### 6.5 UBI fastmap 实装（继续优化）

阶段 2 内核已启用 `CONFIG_MTD_UBI_FASTMAP=y`，但原 rootfs UBI 的 `available PEBs = 0`（36 个 PEB 被预留作坏块处理），无法为 fastmap 分配 PEB，且未开启 `fm_autoconvert`，因此此前启动仍走全量 UBI scan（约 0.39s）。

本次调整 bootargs：

```text
ubi.mtd=5,0,4 ubi.fm_autoconvert=1
```

- `max_beb_per1024=4`：将坏块预留从 34 降到 4，释放约 30 个可用 PEB 供 UBI WL/fastmap 使用
- `ubi.fm_autoconvert=1`：首次启动全量扫描并生成 fastmap，后续启动直接从 fastmap attach
- 已更新 `targets/rk3506/rk3506g-iot-v10-quiet.dtb` 与板端 boot 分区

实测 fastmap 生效后的启动日志：

```text
[    0.763] ubi0: attaching mtd5
[    0.821] ubi0: attached by fastmap
[    0.822] ubi0: fastmap pool size: 60
[    0.823] ubi0: fastmap WL pool size: 30
[    0.827] ubi0: attached mtd5 (name "rootfs", size 160 MiB)
[    0.863] Run /sbin/init as init process
[    1.549] rockchip-vop ff600000.vop: [drm:vop_crtc_atomic_enable] Update mode to 800x480p73, type: 17
```

| 指标 | inittab 优化后 | UBI fastmap 后 | 改善 |
| --- | ---: | ---: | ---: |
| 内核进入 init | 1.187–1.199s | **0.863s** | 约 -0.32s（UBI attach 由约 0.39s 降至约 0.06s） |
| 首次 DRM modeset / 桌面显示 | 1.854–1.867s | **约 1.55s** | 约 -0.31s |
| 相对最初 10.113s 基线 | - | **约 1.55s** | **缩短约 8.56s** |

验证：重启后 `easyhmi-launcher`、ADB、`wlan0`、`eth0/eth1`、`can0/can1` 均正常，UBI fastmap 在后续启动中稳定命中。

### 6.6 Launcher 首屏预渲染资源与 C 启动助手

进一步分析 Launcher 内部启动时间（`EASYHMI_TIMING=1` 临时计时）发现：

- `lv_linux_drm_set_file` + evdev：约 30ms
- `Ui::new()`：约 250ms，其中 `render_home_page(page 0)` 约 **221ms**
- `build_home_labels(page 0)` 约 3ms
- 首次 `lv_refr_now()` 约 20ms

优化：

1. **首页预渲染压缩资源**
   - 使用当前 `render_home_page(..., 0)` 在主机侧生成 800×480 XRGB8888 像素缓冲（1,536,000 字节）
   - 用 zlib 压缩为约 119KB 的 `crates/launcher/src/home_page0.z`
   - 编译时通过 `include_bytes!` 内嵌，并静态链接 sysroot 的 `libz.a`
   - 启动时直接 `uncompress()` 到页面缓冲，避免 221ms 的软件光栅化
   - 第 2 页和小应用仍保持按需实时渲染
   - 资源生成脚本：`scripts/gen-home-page-asset.sh`
   - 回归验证：`page0` 快照与优化前逐字节一致，`page1` 快照也逐字节一致

2. **C 启动助手 `/usr/bin/easyhmi-boot`**
   - 替代 inittab 中通过 shell 脚本 + `pidof`/`timeout`/`sh`/`nohup` 拉起 launcher 的路径
   - 直接 `fork + execv` 启动 `/usr/bin/easyhmi-launcher`，通过 FIFO + `poll()` 等待首帧
   - 源码：`native/easyhmi-boot/easyhmi-boot.c`
   - 部署脚本会交叉编译并推送该助手

实测结果：

| 指标 | UBI fastmap 后 | 本轮优化后 | 改善 |
| --- | ---: | ---: | ---: |
| 内核进入 init | 0.863s | **0.865s** | 持平 |
| 首次 DRM modeset / 桌面显示 | 约 1.55s | **1.196s** | 约 -0.35s |
| 相对最初 10.113s 基线 | - | **约 1.20s** | **缩短约 8.92s** |

其中 Launcher 冷启动（`EASYHMI_TIMING=1`）由约 317ms 降到约 99ms；用户态 init → 首帧显示约 **0.33s**。重启后 ADB、`wlan0`、`eth0/eth1`、`can0/can1`、`easyhmi-launcher` 均正常。

### 6.7 进一步禁用音频子系统与时间基准确认

- 关闭 `CONFIG_SOUND` / `CONFIG_SND`（板卡无声卡），内核 Image 约 6.0MB → 5.7MB，zImage 约 4.2MB → 4.0MB
- 重启实测：`Run /sbin/init` 0.858s，首次 DRM modeset 1.189s（约 1.19s）
- **重要确认**：内核配置 `CONFIG_PRINTK_TIME_FROM_ARM_ARCH_TIMER=y`，printk 时间戳直接读取 ARM 通用定时器计数器（从复位上电开始计数）。板端读取 CNTVCT 对比 `/proc/uptime`：`counter_s - uptime = 0.49s`，证明 printk 时间戳包含 SPL/U-Boot/内核加载解压的全部上电时间。
  - 因此当前 **上电到桌面首次显示约 1.19s**，而非“内核启动后 1.19s”
  - 原先记录的 10.113s 基线同样是上电到桌面时间；累计缩短约 **8.92s**

验证：设备当前运行正常，`easyhmi-launcher`、ADB、`wlan0`、`eth0/eth1`、`can0/can1` 均正常。

## 7. 后续可继续优化方向

- 进一步压缩上电早期（0.49s）中的 SPL/U-Boot 部分或内核解压阶段
- 继续裁剪内核驱动/镜像体积，缩短加载与解压时间
- 评估进一步降低用户态 init → launcher 首帧约 0.33s 的空间
