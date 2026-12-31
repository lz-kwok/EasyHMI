# EasyHMI Studio MVP 使用手册与零起点演示

日期：2026-12-31  
定位：阶段 3 最小可用 Studio —— 无需手写 DSL 即可完成“模板新建 → 设备/场景/逻辑编辑 → 校验/编译 → 仿真 → RK3506 部署 → 恢复桌面”的完整闭环。实现保持开放 JSON 工程文件，CLI / MCP / AI 工具可同时读写。

## 1. 启动 Studio

Studio 仅使用 Python 标准库，无额外安装：

```bash
cd /home/leon/workspace/rk3506/easyhmi
python3 studio/studio_server.py --host 127.0.0.1 --port 8787
# 浏览器打开 http://127.0.0.1:8787
```

可选参数：`--host`、`--port`。默认加载 `examples/pump_rtu`，也可从顶部下拉框切换工程。

## 2. 六个工作区

| 工作区 | 功能 |
| --- | --- |
| **Project** | 查看/编辑工程名称与目标平台；从 `templates/pump_rtu` 模板新建独立工程（自动复制 Device/Logic/Scene/Simulation/12 个场景并重写 ID/名称） |
| **Device** | 表单编辑设备身份与属性（类型/单位/初始值/访问/范围/描述）；添加/删除属性；**级联重命名属性**；报警阈值速览 |
| **Scene** | 编辑场景 ID/标题/页面/viewport；表格编辑 label/value/status/button/alarm_list 控件的文本、绑定、单位与动作 |
| **Logic** | 编辑初始状态与状态迁移（from/to/on/after_ms/condition/actions），事件包括 `command.*`、`alarm.*`、`property.*`、`timer`、`command.*.timeout` |
| **Simulator** | 选择场景一键运行报告（结果/失败/覆盖率/逐步骤 trace/事件）或确定性回放；直接复用 `easyhmi-sim` |
| **Deploy** | 校验工程、编译 IR、基于当前工程 IR 构建并部署 `pump-hmi` 到 RK3506、查看真机状态、恢复桌面 |

顶部实时显示 Schema/引用校验状态；保存操作由服务端执行“校验 → 失败则事务回滚 → 编译 IR”，避免写入断裂引用。

## 3. 零起点创建工程演示

以下流程对应本次实际验证的演示工程 `projects/pump_demo`：

1. **Project → 从模板新建工程**
   - 模板：`pump_rtu`
   - 新工程 ID：`pump_demo`
   - 显示名称：`Studio Demo Pump`
   - 点击“创建并打开”；服务端复制模板、更新 `project.json/device.json/logic.json/scene.json` 并编译 `generated/ir.json`
2. **Scene → 修改场景**
   - 将 title 改为 `Studio Demo Pump`
   - 将 label 文本改为 `STUDIO DEMO PUMP`
   - 保存场景（校验与编译通过）
3. **Device → 查看/修改设备**
   - 可修改属性单位/范围/描述，或使用“级联重命名属性”将 `pressure` 改为 `pressure_mpa`；服务端同步更新报警条件、命令、协议绑定、Logic、Scene 绑定、仿真映射和场景文件
4. **Simulator → 选择 `scenarios/start_stop.json`**
   - 点击“运行报告”：查看 `state=stopped`、覆盖率与 trace
   - 点击“确定性回放”：验证 `deterministic=true`
5. **Deploy → 3. 部署到 RK3506**
   - 自动编译当前工程 IR（通过 `EASYHMI_IR_PATH` 嵌入 `pump-hmi`），交叉构建并部署 `/usr/bin/pump-hmi`
   - 演示验证：真机进程运行，VmRSS 约 5.3 MiB；800×480 快照显示 `STUDIO DEMO PUMP`，见 `generated/screenshots/studio-demo.png`
6. **Deploy → 恢复桌面**
   - 停止 `pump-hmi` 并重新启动 `easyhmi-launcher`

## 4. 开放 API

Studio 服务端同时提供 JSON API，可被脚本/AI/MCP 调用（均限制在 workspace 内）：

| 方法/路径 | 作用 |
| --- | --- |
| `GET /api/health` | 服务状态 |
| `GET /api/templates` | 模板列表 |
| `GET /api/projects` | 示例与 `projects/` 工程列表 |
| `GET /api/project?path=...` | 读取工程各 JSON、校验报告 |
| `POST /api/project/new` | `{template, id, name, target, path?}` 从模板新建并编译 |
| `POST /api/project/save` | `{path, section, data}` 保存 `project/device/logic/scene/simulation`，校验失败自动回滚 |
| `POST /api/project/rename_property` | `{path, from, to}` 级联重命名并验证/编译 |
| `POST /api/validate` | 调用编译器校验 |
| `POST /api/compile` | 编译生成 `generated/ir.json` |
| `POST /api/simulate` | `{path, scenario, mode: report/replay/run}` |
| `POST /api/deploy` | `{path, action: deploy/restore/status}` |

## 5. 关键实现

- `studio/studio_server.py`：Python 标准库 HTTP 服务 + 事务编辑 + 模板/级联重命名 + 调用现有 MCP/编译器/仿真器
- `studio/static/index.html` / `app.js` / `style.css`：六工作区本地 UI，无外部前端依赖
- `templates/pump_rtu/`：可复制工业 RTU 泵控制器模板（Device/Logic/Scene/Simulation + 12 场景）
- `projects/pump_demo/`：从模板创建并修改场景标题/单位后的演示工程
- `crates/pump-hmi/build.rs` / `src/main.rs`：支持 `EASYHMI_IR_PATH` 嵌入任意工程 IR；UI 由 IR 场景 widget（label/value/status/alarm_list/button）驱动，属性绑定/单位/按钮命令来自工程文件
- `scripts/deploy-studio-project.sh`：编译当前 Studio 工程 IR，交叉构建并部署到 RK3506
- `scripts/restore-desktop.sh`：停止当前 DRM 应用并恢复桌面

## 6. 验收与验证

- Studio 自动化测试：`python3 -m unittest discover -s tests/studio -v` → 3/3 通过
  - 模板/示例加载
  - 新建工程 → 无效编辑回滚 → 有效设备/场景编辑 → 属性级联重命名 → 校验/编译 → 仿真报告/回放
  - HTTP 静态资源与 API
- 真机演示：`projects/pump_demo` 通过 Studio API 部署到 RK3506，截图确认场景标题由工程 IR 驱动；之后恢复 `easyhmi-launcher`
- 既有阶段 1/2 回归：`run_ui_test suite=all` 全部通过（含 12 场景 PC/真机一致性、真机录制回放、显示/触摸/进程日志）
- 演示证据：`generated/screenshots/studio-demo.png`

## 7. 已知边界（G3 后续增强）

- 当前是表单/表格工作流，不是复杂拖拽画布；Scene 布局位置由 pump-hmi 按控件顺序映射
- Logic 的 condition/actions 高级字段以 JSON 文本编辑，常见状态迁移可表格化修改；后续可提供条件/动作构建器
- `pump-hmi` 作为 RK3506 垂直切片模板渲染器，支持当前模板控件类型；其他行业模板需扩展控件/布局或渲染器
- Deploy 仅面向当前 RK3506 `pump-hmi` 目标；真机部署前建议先在 Simulator 跑全部场景
