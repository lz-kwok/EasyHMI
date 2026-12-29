# EasyHMI 授权模式与商业版规划

本文定义 EasyHMI 开源后的 **社区版（Community Edition, CE）**、**专业版（Pro）** 与 **企业版（Enterprise）** 的授权方式、模块边界和商业化路径。当前仓库按社区版 **Apache License 2.0** 发布；专业版/企业版模块独立开发、独立授权，不污染社区版核心。

> 说明：以下为产品与法务规划建议，最终商业条款需由项目所有者与法律顾问确认后生效。

## 1. 总体策略：Open-Core + 双授权

- **社区版 (CE)**：Apache-2.0，开源、可商用、可修改、可再分发；保证个人开发者、创客、教学和小型项目可完整跑通“场景 → 编译 → 仿真/截图 → RK3506 部署”闭环。
- **专业版 (Pro)**：面向独立开发者/小团队的商业订阅，提供高级编译器与可视化工具、工业协议连接器、云端 AI/验证额度、优先支持。
- **企业版 (Enterprise)**：面向 OEM/规模化设备厂商的商业授权，提供全模块、私有化部署、安全合规、设备集群管理、SLA、定制移植与再分发许可。
- **双授权选项**：希望在不承担 Apache-2.0 开源义务（如闭源衍生分发、专利/赔偿保障）的情况下集成核心代码的客户，可购买商业授权。为避免双授权冲突，贡献者需签署 CLA（或 DCO + 明确再授权条款），且商业版专有代码与社区版代码物理隔离。

## 2. 版本与商业模式

| 版本 | 目标用户 | 授权 | 收费方式建议 | 支持 |
| --- | --- | --- | --- | --- |
| **Community** | 个人开发者、学生、创客、小型评估 | Apache-2.0 免费 | 免费 | GitHub Issues / Discussions，社区支持 |
| **Pro** | 独立开发者、小型团队、方案商 | 商业订阅 | 按开发者席位/年订阅，含 AI 云额度；可加购设备席位 | 邮件支持、版本更新、商业模块 |
| **Enterprise** | 设备厂商、OEM、工业客户 | 商业年度授权 / OEM 再分发授权 | 平台年费 + 设备量阶梯 / OEM 授权费 | 专属支持、SLA、私有化、定制开发培训 |
| **Cloud / Usage** | 需要托管 Agent、云编译、设备云真机 | SaaS 计量 | 订阅 + token/构建/设备时长计量 | 按云服务等级 |

可选增值服务：板卡移植（新 SoC/屏幕/触摸/驱动）、性能优化、UI 设计服务、认证与合规咨询、企业培训、长期维护（LTS）。

## 3. 模块划分

### 3.1 社区版（Apache-2.0，开源）

社区版保持“可独立开发并部署到一块开发板”的完整价值：

| 模块 | 内容 |
| --- | --- |
| 核心运行时 | Rust + LVGL 9.6 适配、`lv_conf.h` 共享目标配置、软件像素渲染器/Widget 封装 |
| 硬件后端 | DRM/KMS（Dumb Buffer/Page Flip）、evdev 触摸、平台主循环、单 DRM Master 应用切换 |
| 纯逻辑框架/示例 | `snake-core`、`angry-core` 确定性逻辑示例（后续抽出通用 deterministic core 模板） |
| 示例应用 | `easyhmi-launcher`（模拟 Android 桌面启动器）、`neon-snake`、`angry-birds`、`easyhmi-video`（FFmpeg 软解 + RGA + DRM 独立视频播放器） |
| 声明式契约 | `device-capability.json`、`game-scene-v1` JSON DSL、JSON Schema、`validate_ui`/`inspect_ui`/`generate_ui` |
| UI Compiler 基础能力 | JSON DSL 解析/校验/基础 IR/基础代码生成（MVP，后续开源） |
| PC 仿真与工具链 | 主机 SDL2 仿真（规划/基础）、`env-host.sh`/`env-rk3506.sh`、构建/部署/硬件探针脚本 |
| MCP 工具基础版 | `easyhmi-mcp` 10 个本地工具（设备能力、组件、校验、生成、构建、仿真、截图、UI 测试、部署） |
| Agent Skill | `easyhmi-game`（简报/3C/Game Feel/视觉统一/验证门禁）、OpenGame 适配说明 |
| 文档与示例 | 架构图、硬件/性能/视频播放验证记录、游戏与面板文档、示例场景与素材（原创部分） |

### 3.2 专业版（Pro，商业模块）

面向提升开发效率和连接真实工业设备：

| 模块 | 说明 |
| --- | --- |
| **UI Compiler Pro** | 高级布局/自适应/响应式约束、动画时间线、IR 优化、AOT 代码混淆与体积优化、资源压缩/图集/字体子集化 |
| **Visual Studio / Designer** | 可视化场景编辑器、主题/设计系统管理、多页面/组件库预览、实时设备联调面板 |
| **Device Service Pro** | Modbus RTU/TCP、RS485、CAN、MQTT、OPC UA 等连接器；PLC/传感器设备模板与协议一致性测试 |
| **Cloud AI 额度** | 托管 MCP 网关、多模型素材/代码生成、云端截图/视觉回归额度 |
| **高级组件包** | 工业仪表盘/图表/表格/键盘/多语言/主题组件库（基础控件保持开源） |
| **团队协作** | 场景与编译器版本管理、共享组件/主题库、云端构建缓存（小团队） |

### 3.3 企业版（Enterprise，商业模块）

面向量产、设备集群、安全合规：

| 模块 | 说明 |
| --- | --- |
| **Fleet & OTA** | 设备管理后台、批量部署、签名 OTA、A/B 回滚、远程日志/诊断、设备分组与灰度发布 |
| **Security & Compliance** | 安全启动/Verity 集成、UI 资源与脚本加密、RBAC/SSO、操作审计、权限与安全联锁审批、合规报告 |
| **Enterprise Device Service** | 工业安全联锁、命令审计、权限/超时/限值校验、Device Service 模拟与硬件在环测试 |
| **Cloud Device Farm** | 多板卡远程真机池、自动截图/触摸注入/回归测试、性能与内存基线趋势 |
| **私有化部署** | 离线/内网 MCP、私有模型/素材网关、私有设备管理、私有制品库 |
| **定制与保障** | 新 SoC/屏幕/触摸/驱动适配、LVGL Binding 定制、性能优化、认证支持、SLA、培训 |
| **商业再分发授权** | 允许将 EasyHMI 核心/衍生作品嵌入闭源商业产品并按设备/产品线授权 |

### 3.4 模块许可矩阵

| 模块 | Community | Pro | Enterprise |
| --- | :---: | :---: | :---: |
| 核心运行时 / DRM / evdev / 示例应用 | Apache-2.0 | ✓ | ✓ |
| JSON DSL / Schema / 基础 UI Compiler | Apache-2.0 | ✓ | ✓ |
| `easyhmi-mcp` 本地 10 工具 | Apache-2.0 | ✓ | ✓ |
| `easyhmi-game` Skill / 示例文档 | Apache-2.0 | ✓ | ✓ |
| UI Compiler Pro / 可视化设计器 / 高级组件 | — | ✓ | ✓ |
| Device Service 基础 Mock/API | Apache-2.0 | ✓ | ✓ |
| Modbus/RS485/CAN/OPC UA 等协议包 | — | 选配 | ✓ |
| 安全合规 / SSO / RBAC / 审计 | — | — | ✓ |
| Fleet & OTA / 设备集群管理 | — | — | ✓ |
| Cloud AI 额度 / 云设备 Farm | 本地基础 | 含额度/可加购 | 私有化/包含 |
| SLA / 定制移植 / 培训 / 商业再分发 | — | 邮件支持 | ✓ |

## 4. 兼容与卫生原则

1. **核心保持完整可用**：社区版不得使用时间炸弹、功能阉割或强制联网；商业版通过新增企业能力、规模化管理与专业服务收费。
2. **接口隔离**：商业模块通过稳定接口/插件接入（如 Device Service trait、Compiler pass、MCP extension tool、Cloud adapter），社区版不依赖闭源模块也可构建运行。
3. **许可证隔离**：社区版仅包含 Apache-2.0/MIT/OFL 等兼容许可代码；商业模块独立仓库或独立目录，使用商业许可证。
4. **第三方合规**：保留 OpenGame (Apache-2.0) 借鉴归属、LVGL (MIT)、`rs_lvgl` (MIT)、字体 (OFL)、Rockchip/Buildroot 工具链等第三方声明，见 `THIRD_PARTY_NOTICES.md`。
5. **品牌与商标**：`EasyHMI` 名称与 Logo 由项目所有者管理；Apache-2.0 不授予商标权，分叉需遵守商标政策并避免假冒官方版本。
6. **贡献者协议**：社区贡献采用 Apache-2.0（DCO）；若未来需要商业双授权，要求贡献者签署 CLA 明确再授权许可。

## 5. 商业化落地建议

1. **第一阶段**：开源社区版 + 发布 1–2 个真机样板（当前 NEON SNAKE / ANGRY BIRDS 已具备展示价值），建立 GitHub 仓库、Issue/Discussion、贡献指南与发布流程。
2. **第二阶段**：推出 Pro 订阅，优先交付“可视化编辑器 + Device Service 协议包 + 编译器 Pro + 云 AI 额度”，形成持续订阅价值。
3. **第三阶段**：面向 RK3506/工业客户推出 Enterprise（Fleet/OTA/Security/私有化/SLA），按产品线或设备量授权。
4. **生态合作**：与板卡厂商/屏幕厂商/方案商合作预集成；对教育/创客提供免费社区版与教学素材，扩大品牌与开发者基础。
