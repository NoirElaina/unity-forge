# Unity Forge

面向 **AI 协同开发时代** 的 Unity 桌面伴侣工作台（基于 **Tauri v2 + Vue 3 + TypeScript + shadcn-vue + Rust**）。

定位核心：把重复的 C# 脚本编写、组件组装交给外部 AI Coding Agent（Claude Code、Cursor、Codex、Antigravity 等），开发者则在可视化工作台中专注 **策划与研发计划对齐、ScriptableObject 数值调优、视觉资产与 3D 模型微调、场景氛围与暗坑验收、以及 Unity Editor 实时联调排错**。

---

## 核心功能模块

### 1. 研发总览与活动热力图
- **工程全局快照**：统计工程资产分布、核心场景与 Build 配置、待推进任务焦点及资源异常告警。
- **研发节奏热力图**：结合近 20 周 Git 提交历史与磁盘工程文件更新事件（支持弹窗展开查看 26 周全视图与每日改动明细）。

![研发总览与活动热力图](docs/images/overview.png)

### 2. 外部 AI 计划桥接（Local REST + Streamable HTTP MCP）
- 应用启动时在本地回环地址 `127.0.0.1:17890–17910` 自动启动本地桥接服务：
  - **MCP 端点**：`POST /mcp`（暴露工具 `get_project_plan`、`create_plan_task`、`update_plan_task`、`delete_plan_task`、`get_project_summary`、`read_or_write_doc`）
  - **REST API**：`/api/health`、`/api/project`、`/api/plan`、`/api/plan/tasks`、`/api/plan/tasks/:id`、`/api/plan/markdown`、`/api/docs`、`/api/docs/read`、`/api/docs/write`
- 通过右上角 **「外部 AI 接口」** 可一键将 `.mcp.json` 与 `.devhub/AGENT_PLAN_GUIDE.md` 写入当前打开的 Unity 工程，外部 AI 即可直接读取/推进任务与文档。

### 3. Unity 编辑器实时控制与联调
- 自动探测内置或系统 Unity CLI 与目标工程 Pipeline 包状态（支持一键启动/关闭 Unity、Play/暂停/停止、保存全部场景、C# 重编译、运行倍速 `timeScale` 与画质档位实时切换）。
- **运维工具箱**：一键触发 Missing Script 扫描、相机/AudioListener 冲突检查、灯光/物理/UI 统计、性能统计、`EditMode / PlayMode` 测试、内存 GC 清理与 `Game / Scene` 视口抓拍。
- **Console 排错闭环**：筛选错误/警告与展开堆栈，一键 **「复制报错给外部 AI」** 或 **「记入计划」**。
- **按需活场景树 & 底层指令集**：切换至「活场景树」时按需拉取 Hierarchy 并支持点击在 Unity 中高亮选中；完整底层 CLI 指令与智能参数表单收纳于独立「底层指令集」页签。

![Unity 编辑器实时控制](docs/images/live-control.png)

### 4. 视觉资产浏览器与 3D 交互预览
- **图库网格 / 紧凑清单双视图**：支持工程目录树导航、**「仅项目核心 / Git 变动 / 全部 / 孤儿告警」** 过滤。
- **离线实时可视化**：
  - 贴图（PNG / JPG / WebP / GIF / SVG）：棋盘格透明预览 + 分辨率标注 + 纹理 `.meta` 导入参数批量统一；
  - 材质（`.mat`）：读取主色 Hex/Alpha/自发光/金属度/光滑度与主贴图并渲染材质球预览，支持微调与联动 Unity 定位；
  - 音频（WAV / MP3 / OGG）：内嵌点击试听；
  - **3D 模型（FBX / OBJ / GLB / GLTF）**：按需动态懒加载 Three.js WebGL 交互视口，支持拖拽旋转/缩放、素模与线框切换、三角面数与实际包围盒尺寸检查、内嵌骨骼动画 Clip 播放及大弹窗查看（带 12MB 自动预览阈值与 40MB 安全上限保护）。

| 贴图图库与导入参数微调 | `.fbx` 模型实时 3D 交互视口 |
| :---: | :---: |
| ![贴图图库与导入参数微调](docs/images/assets-textures.jpg) | ![FBX 模型实时 3D 交互视口](docs/images/assets-fbx-3d.jpg) |

### 5. 场景环境体检与视觉资产墙
- **核心场景过滤与 Build 关联**：默认聚焦核心工程场景（隐藏第三方插件 Demo 场景，可随时切回全部）。
- **光影氛围与暗坑排雷**：直接流式解析 `.unity` YAML 提取主方向光色值/强度、环境光 Ambient、Fog 雾色与密度、Skybox 天空盒材质、Camera / AudioListener / Canvas / Collider / Particle / Terrain 构成；离线排查多激活 `AudioListener` 冲突、Build 未启用或未加入构建、异常引用等。
- **场景视觉资产墙 & 关系图**：按 Prefab / 材质球 / 贴图 / 音频与 SO 分类展示场景内资产（替代纯文字路径），并支持一键在 Unity 中打开、加入/移出 Build 与场景依赖关系图放大查看。

![场景环境体检与视觉资产墙](docs/images/scenes.jpg)

### 6. SO 数值工坊、工作流看板与文档中心
- **ScriptableObject 数值工坊**：解析 C# 源码中的字段、`[Header]`、`[Tooltip]`、`[Range]` 与枚举定义，提供表单与表格视图编辑 `.asset` 参数并实时对比。
- **工作流与文档中心**：基于 `.devhub/ROADMAP.md` 与 `.devhub/docs/` 管理任务看板和策划文档，支持 `@` 引用工程资产、双向反向链接、`Ctrl / Cmd + K` 全局快速跳转及 Git Diff / Unity SmartMerge 状态检查。

![SO 数据工坊](docs/images/so-studio.png)

| 工作流任务看板 | 研发文档与大纲引用 |
| :---: | :---: |
| ![工作流任务看板](docs/images/workflow.png) | ![研发文档与大纲引用](docs/images/docs.jpg) |

---

## 目录结构概览

```text
unity-forge/
├── docs/images/           # README 功能预览截图
├── src/
│   ├── components/
│   │   ├── assets/        # 资产浏览条目、微调面板、Three.js 3D 视口预览
│   │   ├── live/          # Unity 实时控制状态头、工具箱、Console、Hierarchy、命令目录
│   │   ├── overview/      # 研发活动热力图
│   │   ├── scenes/        # 场景目录、光影氛围头、视觉资产墙、体检与脚本面板
│   │   ├── so/            # ScriptableObject 表格与资产引用选择器
│   │   ├── ui/            # shadcn-vue 基础组件
│   │   └── views/         # 各顶层工作台视图与 App.vue 壳层
│   ├── composables/       # useWorkbench、useAgentBridge、useVisualAssetCache 等状态编排
│   ├── lib/               # 路径过滤、场景健康分析、3D 模型辅助工具、资产主题色
│   └── types/             # 前后端共享 TypeScript 数据模型
└── src-tauri/
    ├── binaries/          # Windows 平台 Unity CLI Sidecar 二进制
    ├── src/
    │   ├── agent_bridge.rs    # 本地 HTTP + MCP 外部 AI 桥接服务
    │   ├── asmdef_analyzer.rs # C# 程序集定义 (.asmdef) 依赖分析
    │   ├── unity_cli.rs       # Unity 编辑器实例探测与 CLI 执行器
    │   ├── unity_scanner.rs   # 工程资产、场景、SO、Git 与活动日志扫描器
    │   ├── yaml_semantic.rs   # UnityYAML 语义树解析、AI 清洗与 Git Diff
    │   └── lib.rs             # Tauri Commands 注册与二进制/图像/材质读取接口
    └── tauri.conf.json
```

---

## 本地开发与验证

### 环境依赖
- **Node.js**（含 npm）
- **Rust 工具链**（`cargo` / `rustc`，需支持 Tauri v2 桌面编译环境）
- 可选：**Unity 编辑器**（如需使用实时控制联动，推荐在工程内配合兼容的 Pipeline 包与 Windows Sidecar CLI）

### 常用命令

```bash
# 安装前端依赖
npm install

# 启动桌面端开发模式（Vite + Tauri）
npm run tauri dev

# 仅验证前端 TypeScript 类型检查与生产构建
npm run build

# 运行 Rust 后端单元测试
cd src-tauri && cargo test
```

---

## 已知限制（诚实说明）

- **平台相关性**：`reveal_in_explorer`（定位到文件夹）目前仅实现了 Windows `explorer /select`，且 `src-tauri/binaries/` 下内置的是 Windows x86_64 Unity CLI Sidecar；macOS / Linux 运行桌面构建需自行处理对应平台 CLI 或适配命令。
- **3D FBX 材质展示限制**：纯离线 WebGL 预览主要适配标准二进制 FBX 7.x / OBJ / GLB / GLTF；若 `.fbx` 未内嵌贴图（仅通过 Unity `.meta` 关联外部 `.mat/.png`），模型会以中性/灰白素模呈现造型、面数与尺寸。
- **构建与测试范围**：当前具备前端 `vue-tsc` + `vite build` 及 Rust 后端单元测试（`cargo test`），尚无自动化端到端 GUI / E2E 测试套件；部分视图文件体积仍然偏大（如资产页、工作流看板与后台扫描器），后续可继续按子功能解耦。
