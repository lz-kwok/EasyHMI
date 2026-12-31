# RK3506 视频播放验证记录（720P 软解 + RGA + DRM）

测试日期：2026-12-29  
目标：验证 RK3506 在无视频 VPU 的硬件条件下，播放 TF 卡中 720P 视频的可行方案与性能边界。  
原始数据：`docs/perf/rk3506-video-perf.json`

## 1. 硬件与系统条件

| 项目 | 实测结果 |
| --- | --- |
| SoC / CPU | RK3506G，3× Cortex-A7（ARMv7 rev5，NEON/VFPv4），最高 1.608GHz |
| 内存 | MemTotal 99,724 KiB，无 Swap；启动器运行时 MemAvailable ≈ 26MB，停止启动器后 ≈ 30.4MB |
| 视频硬解 | 无 VPU/VDEC/MPP：无 `/dev/video*`、`/dev/mpp*`、`/dev/media*`，dmesg/设备树无视频编解码节点 |
| 2D 加速 | `/dev/rga`（RGA2）+ `librga.so 2.1.0`，可做 YUV→RGB 与缩放；无 IOMMU，需 CMA/dma-buf 物理连续缓冲 |
| 显示 | DRM `/dev/dri/card0`，DPI-1 `800x480 @ 73.09Hz` |
| 存储 | TF 卡 `/dev/mmcblk0p1`，15,554,048 KiB（约 14.8GiB），FAT32，挂载 `/mnt/sdcard` |
| 音频 | 当前内核/设备树未注册声卡：`/proc/asound/cards` 为 `no soundcards`，`/dev/snd` 仅有 `timer`；本次只实现视频播放 |
| 根文件系统 | UBIFS，剩余约 58MB；FFmpeg 软解库已静态链接进播放器（约 1.95MB stripped） |

## 2. 实现方案

```text
TF 卡视频 (/mnt/sdcard/video/*.mp4|mkv|avi|mjpeg)
  → 最小静态 FFmpeg 6.1.2（仅 H.264 / MJPEG 软解，mov/matroska/avi/mjpeg/h264 解复用）
  → YUV420P 帧打包到 CMA dma-buf（/dev/dma_heap/linux,cma，RGA 需要物理连续内存）
  → RGA im2d：YUV420P → BGRA8888，1280×720 → 800×450 等比缩放，上下 15px 黑边
  → DRM/KMS dumb buffer 双缓冲 + 异步 Page Flip（上一帧翻页等待与下一帧解码重叠，73Hz 垂直同步）
```

- 独立应用：`/usr/bin/easyhmi-video`，源码 `native/video-player/main.c`。
- 接管 DRM：由启动器先 `lv_deinit()` 释放 DRM Master，再以子进程方式运行播放器；播放结束（EOF）或触摸退出后播放器恢复 CRTC 并退出，启动器重新初始化并**恢复到进入前的桌面页**（`return_page`）。
- 桌面入口：模拟 Android 桌面第 2 页（Tools & widgets）的 **Video** 图标（原 Podcast 图标位）→ 打开启动器内 **视频文件列表**（`Screen::VideoList`），显示文件名、相对路径、大小（每页 5 项，>5 项显示 `<` / `>` 翻页，空列表显示提示）；点击文件行后以绝对路径为参数启动 `/usr/bin/easyhmi-video <path>`；播放结束/退出后重新扫描并回到文件列表，返回键/Home 回到桌面。
- 文件列表扫描范围：`/mnt/sdcard/video` 递归（含 `test/` 子目录）+ `/mnt/sdcard` 根目录，扩展名 `.mp4/.m4v/.mov/.mkv/.avi/.mjpeg/.mjpg/.h264`。当前列表共 5 项：`video/qiaohuanxin_720p30.mp4`（13.9MB）与 `video/test/` 下 4 个测试片源。

![Video 文件列表](../generated/screenshots/easyhmi-video-list.png)
- 播放控制 OSD（触摸）：
  - 播放启动后自动显示底部控制条 3 秒；之后触摸屏幕任意位置先唤出控制条（不会误触按钮），3 秒无操作自动隐藏；暂停时控制条常驻。
  - 底部控制条：左侧 **BACK** 按钮（退出播放并返回上一层文件列表）；中央圆形 **暂停/继续** 按钮；顶部进度条与右侧 `当前时间 / 总时长`；暂停时顶部显示 `PAUSED` 徽标并定格当前画面，中心按钮变为播放三角。
  - 继续播放时将暂停时长累加到 PTS 时间线（`due = wall_start + (t - pts_base) + paused_total`），不会因暂停后追赶造成连锁丢帧。
  - 控制条/暂停状态截图：`generated/screenshots/video-controls.png`、`generated/screenshots/video-paused.png`。
  - 控制条左侧 **BACK** 返回启动器视频列表，**HOME** 直接返回桌面（播放器退出码 42，由启动器恢复 page 0）。
- 播放器 CLI：
  - 无参数：自动发现 `/mnt/sdcard/video` 或 `/mnt/sdcard` 下首个支持扩展名的视频（命令行兼容模式）。
  - `--loop` 循环播放（Back 按钮退出）；`--touch-exit` 旧行为：任意触摸立即退出（无 OSD 控制）；`--no-sync` 不限速吞吐测试；`--threads N` 解码线程数（默认 2）；`--frames N` 限制显示帧数；`--dump FILE.ppm` 导出干净首帧；`--dump-osd FILE.ppm` 导出带播放控制条首帧；`--dump-paused FILE.ppm` 导出暂停 OSD 帧；`--list` 列出首个视频。
- 保护限制：编码只启用 H.264/MJPEG；输入分辨率超过 `1280×720` 时在初始化解码/DRM 前直接拒绝并退出，避免在 97MB 内存板卡上触发 OOM。
- 构建脚本：
  - `scripts/build-ffmpeg-arm.sh`：下载并交叉编译最小 FFmpeg 6.1.2 → `target/ffmpeg-arm`
  - `scripts/build-video-player.sh`：编译并 strip `target/armv7-unknown-linux-gnueabihf/release/easyhmi-video`
  - `scripts/gen-video-test-assets.sh [--push]`：用主机 ffmpeg 生成 6 个 720P/1080P 测试片源并推送到 TF 卡
  - `scripts/deploy-video-player.sh [--install-only] [--loop] [视频路径]`
  - `scripts/deploy-easyhmi-panel.sh`：同时部署桌面、两个游戏、视频播放器

## 3. 测试片源

全部放在 TF 卡 `/mnt/sdcard/video/`（host ffmpeg `testsrc2` 生成，无音轨）：

| 文件 | 编码/Profile | 分辨率@帧率 | 码率 | 时长/大小 |
| --- | --- | --- | ---: | --- |
| `h264_baseline_720p30.mp4` | H.264 Constrained Baseline, Level 3.1, B 帧 0, refs 2 | 1280×720@30 | 1,523 kbps | 8s / 1.5MB |
| `h264_main_720p30.mp4` | H.264 Main, Level 3.1, B 帧 2, refs 3 | 1280×720@30 | 2,511 kbps | 8s / 2.4MB |
| `mjpeg_720p30.avi` | MJPEG, yuvj420p | 1280×720@30 | 9,811 kbps | 8s / 9.3MB |
| `h264_high_4m_720p30.mp4` | H.264 High, Level 3.1, B 帧 3, refs 4 | 1280×720@30 | ~4 Mbps | 8s / 3.8MB |
| `h264_high_4m_720p60.mp4` | H.264 High, Level 3.2, B 帧 2, refs 3 | 1280×720@60 | ~4 Mbps | 8s / 3.8MB |
| `h264_high_4m_1080p30.mp4` | H.264 High, Level 4.1, B 帧 3, refs 3 | 1920×1080@30 | ~4 Mbps | 6s / 2.9MB |

## 4. 同步播放验证（实时 30fps 节拍）

默认 `--threads 2`，按帧 PTS 对齐系统时钟，迟到超过 1.5 帧则丢弃；`RGA` 为转换+缩放耗时，`flip` 为 DRM Page Flip 等待垂直同步耗时：

| 片源 | 解码/显示/丢帧 | 实际耗时 | 平均显示 fps | RGA 平均/最大 | Page Flip 平均/最大 | 结论 |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| H.264 Baseline 720P30 1.5M | 240 / 240 / **0** | 8017 ms | 29.94 | 1.73 / 1.93 ms | 7.07 / 13.91 ms | ✅ 通过 |
| H.264 Main 720P30 2.5M | 240 / 240 / **0** | 8044 ms | 29.83 | 1.73 / 1.88 ms | 7.34 / 14.12 ms | ✅ 通过 |
| MJPEG 720P30 9.8M | 240 / 240 / **0** | 8003 ms | 29.99 | 1.68 / 1.87 ms | 7.02 / 13.89 ms | ✅ 通过 |
| H.264 High 720P30 4M | 240 / 240 / **0** | 8044 ms | 29.83 | 1.76 / 2.01 ms | 6.79 / 13.89 ms | ✅ 通过（余量较小） |
| H.264 High 720P60 4M（`--threads 3`） | 480 / 5 / **475** | 9613 ms | — | 1.87 / 2.02 ms | 9.49 / 13.75 ms | ❌ 实时失败（大量丢帧） |
| H.264 High 1080P30 4M | 首帧 RGA 返回 `-1` | — | — | — | — | ❌ 不支持（RGA 处理失败；已加 >720P 拒绝保护） |

> 1080P 补充说明：同步模式下 RGA `improcess` 返回失败（`status=-1`）并退出；随后用 `--no-sync --threads 3` 做 1080P 压力测试时板端 ADB/USB 失联（高度怀疑软解 1080P 帧缓冲导致 97MB 内存耗尽/OOM，需断电重启）。因此播放器随后加入 **`>1280×720` 直接拒绝** 的保护；1080P 不在本方案支持范围。

### 4.1 不限速吞吐（`--no-sync`，解码 + RGA + DRM 全程）

| 片源 | 2 线程吞吐 | 3 线程吞吐 | 相对 30/60fps 余量 |
| --- | ---: | ---: | --- |
| H.264 Baseline 720P30 | 48.33 fps | 61.56 fps | 30fps 余量充足 |
| H.264 Main 720P30 | 31.90 fps | 43.00 fps | 2 线程仅略高于 30fps；3 线程较稳 |
| MJPEG 720P30 | 36.55 fps | — | 满足 30fps |
| H.264 High 720P30 4M | 32.67 fps | 40.80 fps | 2 线程余量约 9%，3 线程约 36% |
| H.264 High 720P60 4M | — | 42.17 fps | 远低于 60fps，720P60 不可行 |

- RGA 单帧转换+缩放仅约 **1.7–2.0ms**（720P→800×450），约占 30fps 帧预算（33ms）的 5%–6%，不是瓶颈；瓶颈在 H.264 软解。
- DRM Page Flip 平均约 7ms，受 73.09Hz 屏幕垂直同步节拍限制，30fps 播放无压力。

### 4.2 异步 Page Flip 优化与真实视频验证

- 问题发现：用第一版同步 Page Flip 播放器（每帧解码后阻塞等待约 7–8ms 垂直同步）播放真实转码视频（1280×720 Main 1.86Mbps，75.07s）时：`decoded=2252 displayed=1639 dropped=613 avg_fps=21.79`，无法流畅播放。
- 播放器优化：将 `drmModePageFlip` 改为异步提交，在下一帧完成解码/打包后再等待上一帧翻页完成（`drm_wait_pending`），把 vblank 等待与解码重叠；同时把真实视频转码为解码更轻量的 **H.264 Constrained Baseline**（无 B 帧、refs 2）。
- 真实片源转换：
  - 输入：`qiaohuanxin-2137766029053010377-01.mp4`，1920×1080@30fps High 2.15Mbps + AAC 128kbps，时长 75.08s，21.5MB
  - 输出：TF 卡 `/mnt/sdcard/video/qiaohuanxin_720p30.mp4`，1280×720@30fps **H.264 Constrained Baseline**，1.55Mbps，yuv420p，无音轨（板端无声卡），时长 75.07s，14.5MB
  - 原 4 个测试片源已移至 `/mnt/sdcard/video/test/` 子目录；`/mnt/sdcard/video` 顶层仅保留该视频，Video 应用自动发现并播放
- 优化后实测：
  - `--no-sync --frames 300`（2 线程）：**38.47 fps**（异步翻页前同片源 Main 1.86M 为 25.89fps，Baseline 1.55M 同步翻页版本约 31–32fps）
  - 同步播放 600 帧（2 线程）：600/600 帧，**0 丢帧**，avg 29.92fps
  - 桌面 Video 图标启动完整播放 75.07s：**decoded=2252 displayed=2252 dropped=0 elapsed=75125ms avg_fps=29.98**；`rga_avg=1.71ms rga_max=1.94ms`；`flip_wait_avg=0.03ms flip_wait_max=0.06ms`（vblank 等待已被解码重叠掩盖）；EOF 后播放器退出并输出 `EASYHMI LAUNCHER restored page 1`，返回桌面第 2 页。

## 5. 播放时 CPU / 内存 / 温度负荷（板端 `/proc` 采样，200ms 间隔）

| 场景 | 进程 CPU 均值* | P95* | 峰值* | 整机 3 核 busy | VmRSS 均值/峰值 | 播放期间 MemAvailable | SoC 温度 起始→最高→结束 |
| --- | ---: | ---: | ---: | ---: | --- | ---: | --- |
| H.264 Baseline 720P30（2 线程，循环） | **85.67%** | 98.09% | 103.12% | 31.67% | 20,218 / 21,512 KiB | 13.1 → 12.9 MiB | 45.6 → 47.9 → 44.5°C |
| H.264 High 720P30 4M（2 线程，循环） | **142.17%** | 161.52% | 167.66% | 51.07% | 24,521 / 26,648 KiB | 7.4 → 7.5 MiB（含采样辅助进程） | 最高 47.9°C |
| H.264 High 720P30 4M（3 线程，循环） | 154.60% | 206.54% | 323.27% | 56.08% | 28,231 / 30,352 KiB | 4.4 → 3.8 MiB | 47.3 → 49.0 → 46.8°C |

\* CPU% 以单个 Cortex-A7 核心为 100%；播放器为单进程多线程（1 主线程 + 1–3 个 `av:h264:df*` 解码线程）。

- **2 线程为默认推荐**：Baseline 720P30 约 0.86 核、High 4M 约 1.42 核，保留约 1.5–2 核余量；3 线程吞吐更高但 High 4M 的 VmRSS 峰值可达 30MB，97MB 板卡可用内存仅剩约 4MB，风险过高。
- 播放 High 4M 时 3 个核心都参与解码（Per-core busy ≈ 39% / 46% / 68%），CPU 频率保持在约 1.5–1.6GHz；温度最高 47.9–49.0°C，无过热降频。
- 停止启动器后系统可用内存约 30.4MB；Baseline 720P30 播放时仍有约 13MB MemAvailable，High 4M 约 7–12MB（取决于是否同时运行采样工具）。播放器峰值 VmRSS 约 20–27MB（2 线程）。
- 与桌面/游戏相同，同一时刻只允许一个 DRM Master：播放期间启动器已释放 DRM 并被阻塞等待，不占用显示与 CPU。

## 6. 端到端验证（模拟 Android 桌面 → Video 图标 → DRM 接管 → 返回桌面）

实测流程（ADB 注入 `/dev/input/event0` 触摸）：

1. 桌面左滑到第 2 页（Tools & widgets），点击 **Video** 图标 (248,284)；启动器进入视频文件列表，此时不会启动播放器进程。
2. 列表显示 5 个文件（文件名 + 相对路径 + 大小）：第 1 行 `qiaohuanxin_720p30.mp4`（`video/qiaohuanxin_720p30.mp4 | 13.9 MB`），后续为 `test/` 下 4 个测试片源；列表截图见 `../generated/screenshots/easyhmi-video-list.png`。
3. 点击第 1 行 (400,152)：日志输出 `VIDEO_LIST: selected /mnt/sdcard/video/qiaohuanxin_720p30.mp4` 与 `Launching VIDEO PLAYER (/usr/bin/easyhmi-video) from page 1 file=/mnt/sdcard/video/qiaohuanxin_720p30.mp4`；启动器释放 DRM 后子进程带文件路径启动。
4. 播放器输出 `PLAYER_START: file=/mnt/sdcard/video/qiaohuanxin_720p30.mp4 ...`；完整 75.07s 播放：`decoded=2252 displayed=2252 dropped=0 elapsed_ms=75111.5 avg_fps=29.98 rga_avg_ms=1.70 flip_avg_ms=0.03`。
5. EOF 后播放器退出并恢复 CRTC；启动器重新初始化并输出 `EASYHMI LAUNCHER restored page 1`、`EASYHMI LAUNCHER restored video list`，回到文件列表。
6. 点击列表第 2 行 (400,208) 的 `test/h264_baseline_720p30.mp4`：启动并 240/240 帧、0 丢帧播放，EOF 后再次回到文件列表；点击第 3 行 `test/h264_high_4m_720p30.mp4` 同样 240/240 帧、0 丢帧并返回列表。
7. 点击列表返回箭头 (40,56) 回到第 2 页桌面；再次点击 Video 图标可重新进入列表并选择文件（已实测）。
8. 断电重启后部署最终版本（含 >720P 拒绝保护）复测：1080P 片源在初始化 DRM/解码资源前被拒绝，输出 `unsupported resolution 1920x1080: this RK3506 build supports up to 720P (1280x720)`、返回码 1，板卡保持正常；720P30 验证流程在桌面 Video 入口两次 0 丢帧通过。
9. 带播放控制层（OSD）版本的完整播放复测（不触摸，控制条 3 秒后自动隐藏）：`decoded=2252 displayed=2252 dropped=0 elapsed_ms=75125.0 avg_fps=29.98`，EOF 后 `restored video list`，确认控制层不引入额外丢帧。
10. 播放控制真机验证（桌面 → Video 列表 → 第 1 行用户视频）：播放 2s 后点击中央按钮暂停；保持暂停约 3.4s（播放器进程存活、画面定格）；再次点击继续；2s 后点击 BACK（此时控制条仍可见）→ 播放器立即退出并恢复 CRTC；日志：`PLAYER_SUMMARY: ... decoded=144 displayed=142 dropped=1 elapsed_ms=8277.2 ... paused_ms=3403`，随后 `EASYHMI LAUNCHER restored page 1` / `restored video list`，回到视频文件列表。暂停状态由 `--dump-osd` / `--dump-paused` 导出的画面确认（见上方截图与 `video-controls.png` / `video-paused.png`）。

解码首帧截图（经 RGA 缩放为 800×450 并上下加黑边，写入 800×480 DRM 帧缓冲）：

![720P H.264 首帧解码输出](../generated/screenshots/video-720p.png)

## 7. 结论与建议

1. **当前 RK3506 板卡在补齐软件解码栈后，可以满足 720P@30fps 视频播放**：
   - **推荐**：H.264 Baseline/Main（≤2.5Mbps）或 MJPEG 720P30 → 通过，0 丢帧，CPU 约 0.86–1.4 核，余量可控；
   - **可用但余量较小**：H.264 High 720P30 4Mbps → 2 线程同步播放 0 丢帧，但吞吐余量仅约 9%（3 线程约 36%，内存代价高）。
2. **不满足**：720P60（最高约 42fps，大量丢帧）、1080P（RGA 处理失败 + 内存/降级风险，已主动拒绝）、H.265/HEVC（未启用软解，无硬解，A7 软解不现实）。
3. **当前仅视频**：板端无声卡（`no soundcards`），音频输出需要先在 kernel/设备树启用 codec + ALSA，再接入 AAC/MP3 软解与音频时钟同步。
4. 播放时应作为独立应用接管 DRM，并停掉桌面/游戏以释放约 9MB 内存与全部 CPU；默认解码线程数保持 2，不建议在 97MB 版本上使用 3 线程播放高码率片源。
5. 若产品需要 720P60、1080P、HEVC 或多任务（视频+UI 同时跑），应选择带硬件视频解码 VPU 的 SoC，而不是 RK3506。
