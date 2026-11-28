import type { UnityAsset, UnityCmdParamDef, UnityLiveCommandDef } from "@/types/unity";

export type CommandCategory =
  | "all"
  | "quick"
  | "scene"
  | "asset"
  | "anim"
  | "settings"
  | "custom";

export const COMMAND_CATEGORIES: Array<{ key: CommandCategory; label: string }> = [
  { key: "all", label: "全部" },
  { key: "quick", label: "常用直达" },
  { key: "scene", label: "场景物体" },
  { key: "asset", label: "资产预制" },
  { key: "anim", label: "动画渲染" },
  { key: "settings", label: "调试测试" },
  { key: "custom", label: "项目自建" },
];

const QUICK_NAMES = new Set([
  // Pipeline 1.0+
  "editor status",
  "editor focus",
  "editor save_all",
  "editor set_auto_tick",
  "editor invoke_menu",
  "editor.playmode start",
  "editor.playmode pause",
  "editor.playmode stop",
  "editor.playmode set_run_in_background",
  "scene list_open",
  "scene open",
  "scene save",
  "scene get_hierarchy",
  "gameobject create",
  "gameobject get_selection",
  "gameobject find",
  "console get",
  "console clear",
  "capture game_view",
  "capture scene_view",
  "diagnostics get_performance",
  "diagnostics run_audit",
  "settings.quality get",
  "settings.time get",
  "script recompile",
  "script eval",
  "test list",
  "test run",
  "package resolve",
  // Legacy Pipeline 0.6 - 0.8
  "editor_status",
  "editor_play",
  "editor_pause",
  "editor_stop",
  "editor_focus",
  "save_scene",
  "save_all",
  "open_scene",
  "list_open_scenes",
  "get_scene_hierarchy",
  "set_selection",
  "get_selection",
  "get_console_logs",
  "clear_console",
  "screenshot",
  "capture_game_view",
  "capture_scene_view",
  "get_performance_stats",
  "get_quality_settings",
  "get_time_settings",
  "recompile",
  "run_tests",
  "menu",
  "set_autotick",
]);

const ZH_TITLE_MAP: Record<string, string> = {
  // ===== Pipeline 1.0+ Editor & Playmode =====
  "editor status": "获取编辑器状态",
  "editor focus": "置顶 Unity 窗口",
  "editor save_all": "保存全部未存场景",
  "editor quit": "退出 Unity 编辑器",
  "editor search": "全局 Search 检索",
  "editor invoke_menu": "执行 Unity 菜单项",
  "editor set_auto_tick": "后台持续 Tick 开关",
  "editor.playmode start": "进入 Play 试玩",
  "editor.playmode pause": "暂停 / 恢复试玩",
  "editor.playmode stop": "停止退出 Play",
  "editor.playmode list_instances": "列出联调 Play 实例",
  "editor.playmode set_run_in_background": "后台运行保活开关",

  // ===== Pipeline 1.0+ Scene & GameObject & Component =====
  "scene create": "新建场景文件",
  "scene open": "打开 / 切换场景",
  "scene save": "保存当前场景",
  "scene set_active": "设为激活主场景",
  "scene list_open": "读取已打开场景",
  "scene get_hierarchy": "读取活场景物体树",
  "scene add_to_build": "加入 Build 构建列表",
  "scene remove_from_build": "移出 Build 构建列表",
  "gameobject create": "新建场景物体 / 基础几何体",
  "gameobject create_many": "批量创建物体阵列",
  "gameobject delete": "删除场景物体",
  "gameobject rename": "重命名场景物体",
  "gameobject find": "按名称/Tag 查找物体",
  "gameobject set_parent": "修改父子节点层级",
  "gameobject set_active": "切换物体激活显隐",
  "gameobject set_layer": "修改物体 Layer 层",
  "gameobject set_tag": "修改物体 Tag 标签",
  "gameobject set_transform": "修改位置旋转缩放",
  "gameobject get_selection": "获取当前选中对象",
  "gameobject set_selection": "在 Hierarchy 中选中",
  "component add": "给物体挂载组件",
  "component remove": "从物体移除组件",
  "component get_properties": "读取组件序列化属性",
  "component set_properties": "修改组件属性",
  "component get_fields": "读取组件底层字段",
  "component set_field": "修改组件字段",

  // ===== Pipeline 1.0+ Asset & Prefab & Authoring =====
  "asset find": "搜索工程资产",
  "asset create": "新建 SO / 资产文件",
  "asset create_folder": "创建工程目录",
  "asset copy": "复制工程资产",
  "asset move": "移动资产路径",
  "asset rename": "重命名资产",
  "asset delete": "删除工程资产",
  "asset import": "导入 / 重导指定资产",
  "asset get_import_settings": "读取资产导入设置",
  "asset set_import_settings": "修改资产导入设置",
  "asset read_text": "读取文本资产内容",
  "asset write_text": "写入文本资产内容",
  "prefab create": "保存为 Prefab 资产",
  "prefab create_variant": "创建 Prefab 变体",
  "prefab instantiate": "在场景生成 Prefab",
  "prefab apply_overrides": "应用 Prefab 实例覆盖",
  "prefab revert_overrides": "还原 Prefab 覆盖",
  "prefab save_contents": "保存 Prefab 内部修改",
  "prefab unpack": "解包拆散 Prefab 实例",
  "authoring get_root": "读取资源创作根目录",
  "authoring set_root": "设置资源创作根目录",

  // ===== Pipeline 1.0+ Console / Capture / Diagnostics / Settings =====
  "console get": "读取 Console 日志",
  "console clear": "清空 Console 日志",
  "console status": "获取 Console 计数状态",
  "console write": "向 Console 写入日志",
  "capture game_view": "捕获 Game 视图画面",
  "capture scene_view": "捕获 Scene 视图画面",
  "capture editor_window": "捕获指定编辑器窗口",
  "diagnostics get_performance": "读取 FPS / 内存与渲染耗时",
  "diagnostics run_audit": "运行官方工程体检扫描",
  "diagnostics audit_status": "查询工程体检进度",
  "diagnostics memory_snapshot": "抓取内存快照",
  "diagnostics memory_snapshot_status": "查询内存快照状态",
  "diagnostics report_evals": "生成高频 API 报告",
  "diagnostics profiler_targets": "列出 Profiler 采样目标",
  "diagnostics profiler_record": "开始 Profiler 采样录制",
  "diagnostics profiler_record_stop": "停止 Profiler 录制",
  "diagnostics profiler_summary": "读取 Profiler 耗时摘要",
  "settings.time get": "读取时间与倍速设置",
  "settings.time set": "修改时间与倍速设置",
  "settings.quality get": "读取全局画质档位",
  "settings.quality set": "修改全局画质档位",
  "settings.physics get": "读取 3D 物理设置",
  "settings.physics set": "修改 3D 物理设置",
  "settings.player get": "读取 Player 打包配置",
  "settings.player set": "修改 Player 打包配置",
  "settings.graphics get": "读取 Graphics 管线设置",
  "settings.graphics set": "修改 Graphics 管线设置",
  "settings.audio get": "读取音频全局设置",
  "settings.audio set": "修改音频全局设置",
  "settings.input get": "读取输入系统设置",
  "settings.input set": "修改输入系统设置",
  "settings.tags_layers get": "读取 Tag / Layer 列表",
  "settings.tags_layers set": "修改 Tag / Layer 列表",
  "settings.runtime_pipeline get": "读取运行时 Pipeline 配置",
  "settings.runtime_pipeline set": "修改运行时 Pipeline 配置",

  // ===== Pipeline 1.0+ Script / Test / Build / Package / Animation =====
  "script eval": "执行 C# Live Eval",
  "script run": "运行指定 C# 方法",
  "script recompile": "触发 C# 脚本重编译",
  "script recompile_status": "查看编译状态与报错",
  "script create": "生成 C# 脚本并附着",
  "script attach": "挂载脚本到物体",
  "test list": "列出全部自动化测试",
  "test run": "运行 Edit/PlayMode 测试",
  "test status": "查询异步测试进度结果",
  "test cancel": "取消正在运行的测试",
  "build get_settings": "读取 Build 打包设置",
  "build set_settings": "修改 Build 打包设置",
  "build list_platforms": "列出可用构建平台",
  "build list_profiles": "列出 Build Profile 配置",
  "build create_profile": "新建 Build Profile",
  "build set_profile": "更新 Build Profile",
  "build run": "触发项目构建打包",
  "build status": "查看打包构建进度",
  "build.target list": "列出支持的目标平台",
  "build.target switch": "切换当前构建目标平台",
  "build.target switch_status": "查询切平台状态",
  "package list": "列出已安装 UPM 包",
  "package add": "安装指定 UPM 包",
  "package remove": "卸载 UPM 包",
  "package resolve": "重新解析 UPM 包依赖",
  "package search": "搜索 UPM 官方包源",
  "package status": "读取包管理器状态",
  "pipeline list_commands": "列出全部 RPC 指令列表",
  "pipeline progress": "读取异步任务进度",
  "animation.animator create_controller": "创建 Animator 控制器",
  "animation.animator get_controller": "读取 Animator 状态机",
  "animation.animator add_parameter": "添加 Animator 参数",
  "animation.animator add_layer": "添加 Animator 图层",
  "animation.animator add_state": "添加动画状态节点",
  "animation.animator add_transition": "添加状态切换连线",
  "animation.clip create": "新建 AnimationClip 剪辑",
  "animation.clip get": "读取动画曲线数据",
  "animation.clip set_curve": "写入动画关键帧曲线",
  "animation.clip remove_curve": "移除动画关键帧曲线",
  "animation.timeline create": "新建 Timeline 时间轴",
  "animation.timeline get": "读取 Timeline 轨道结构",
  "animation.timeline add_track": "添加 Timeline 轨道",
  "animation.timeline add_clip": "添加 Timeline 片段",
  "material list_shaders": "列出工程可用 Shader",
  "material get_properties": "读取材质球属性",
  "material set_properties": "修改材质球属性",
  "material get_shader_properties": "查看 Shader 参数清单",
  "lighting get_settings": "读取场景光照设置",
  "lighting set_settings": "修改场景光照设置",
  "lighting bake": "开始异步光照烘焙",
  "lighting bake_status": "查看光照烘焙进度",
  "lighting cancel_bake": "取消光照烘焙",
  "lighting clear_bake": "清理烘焙光照贴图",
  "navmesh get_settings": "读取寻路网格设置",
  "navmesh set_settings": "修改寻路网格设置",
  "navmesh bake": "烘焙 NavMesh 寻路网格",
  "navmesh bake_surfaces": "烘焙场景 NavMeshSurface",
  "navmesh bake_status": "查询寻路烘焙进度",
  "navmesh cancel_bake": "取消寻路烘焙",
  "navmesh clear_bake": "清理寻路烘焙数据",
  "occlusion bake": "烘焙遮挡剔除 (Occlusion)",
  "occlusion bake_status": "查询遮挡烘焙进度",
  "occlusion cancel_bake": "取消遮挡烘焙",
  "occlusion clear_bake": "清理遮挡烘焙数据",

  // ===== Legacy Pipeline 0.6 - 0.8 =====
  editor_status: "获取编辑器状态",
  editor_play: "进入 Play 试玩",
  editor_pause: "暂停 / 恢复试玩",
  editor_stop: "停止退出 Play",
  editor_focus: "置顶 Unity 窗口",
  save_scene: "保存当前场景",
  save_all: "保存全部未存场景",
  open_scene: "打开切换场景",
  create_scene: "新建场景",
  set_active_scene: "设为激活场景",
  list_open_scenes: "列出已打开场景",
  get_scene_hierarchy: "读取活场景物体树",
  add_scene_to_build: "加入 Build 列表",
  remove_scene_from_build: "移出 Build 列表",
  create_gameobject: "新建 GameObject",
  create_gameobjects: "批量创建物体",
  delete_gameobject: "删除场景物体",
  rename_gameobject: "重命名物体",
  set_parent: "设置父子层级",
  set_active: "切换激活显隐",
  set_transform: "设置位置旋转缩放",
  find_gameobjects: "查找场景物体",
  set_selection: "在 Hierarchy 选中",
  get_selection: "获取当前选中对象",
  add_component: "挂载组件",
  remove_component: "移除组件",
  get_component_properties: "读取组件属性",
  set_component_properties: "修改组件属性",
  instantiate_prefab: "生成 Prefab 实例",
  create_prefab: "生成 Prefab 资产",
  apply_prefab_overrides: "应用 Prefab 覆盖",
  revert_prefab_overrides: "还原 Prefab 覆盖",
  get_console_logs: "读取 Console 日志",
  clear_console: "清空 Console",
  console: "读取 Console 流",
  screenshot: "截取编辑器画面",
  capture_game_view: "捕获 Game 视角",
  capture_scene_view: "捕获 Scene 视角",
  get_performance_stats: "读取性能与内存",
  get_quality_settings: "读取画质设置",
  set_quality_settings: "修改画质设置",
  get_time_settings: "读取时间倍速设置",
  set_time_settings: "修改时间倍速设置",
  get_build_settings: "读取打包构建设置",
  set_build_settings: "修改构建设置",
  get_tags_layers: "读取 Tag 与 Layer",
  recompile: "触发脚本重编译",
  recompile_status: "查看重编译状态",
  run_tests: "运行自动化测试",
  list_tests: "列出全部测试用例",
  set_autotick: "后台保活 Tick 开关",
  menu: "触发 Unity 菜单项",
  eval: "执行 C# Live Eval",
  run_script: "运行外部 C# 脚本",
  find_assets: "搜索工程资产",
  create_asset: "新建 SO / 材质资产",
  package_list: "列出已安装 UPM 包",
};

export function getCommandZhTitle(cmd: UnityLiveCommandDef): string {
  return ZH_TITLE_MAP[cmd.name] || cmd.name;
}

export function classifyCommandCategory(cmd: UnityLiveCommandDef): CommandCategory {
  if (cmd.is_custom) return "custom";
  const g = (cmd.group || "").toLowerCase();
  if (g === "scene" || g === "gameobject" || g === "component") return "scene";
  if (g === "asset" || g === "prefab" || g === "authoring") return "asset";
  if (
    g.startsWith("animation") ||
    g === "material" ||
    g === "lighting" ||
    g === "navmesh" ||
    g === "occlusion"
  ) {
    return "anim";
  }
  if (
    g.startsWith("editor") ||
    g === "console" ||
    g === "capture" ||
    g === "diagnostics" ||
    g.startsWith("settings") ||
    g.startsWith("script") ||
    g === "test" ||
    g.startsWith("build") ||
    g === "package" ||
    g === "pipeline" ||
    g === "runtime" ||
    g === "job"
  ) {
    return "settings";
  }

  const n = cmd.name.toLowerCase();
  const m = cmd.method_name.toLowerCase();
  if (
    m.includes(".scenes.") ||
    m.includes(".gameobjects.") ||
    n.includes("scene") ||
    n.includes("gameobject") ||
    n.includes("component") ||
    n.includes("transform") ||
    n.includes("parent") ||
    n.includes("selection")
  ) {
    return "scene";
  }
  if (m.includes(".prefabs.") || m.includes(".authoring.") || n.includes("prefab") || n.includes("asset") || n.includes("folder")) {
    return "asset";
  }
  if (
    m.includes(".animation.") ||
    m.includes(".materials.") ||
    m.includes(".navigation.") ||
    m.includes(".baking.") ||
    n.includes("animator") ||
    n.includes("timeline") ||
    n.includes("animation") ||
    n.includes("material") ||
    n.includes("shader") ||
    n.includes("lighting") ||
    n.includes("navmesh")
  ) {
    return "anim";
  }
  return "settings";
}

export function isQuickCommand(cmd: UnityLiveCommandDef): boolean {
  return QUICK_NAMES.has(cmd.name);
}

/** Extracts `OptionA | OptionB | OptionC` choices from a parameter description if present. */
export function extractChoicesFromDescription(desc: string): string[] {
  const pipeMatch = desc.match(/([A-Za-z0-9_.-]+(?:\s*\|\s*[A-Za-z0-9_.-]+)+)/);
  if (pipeMatch) {
    return pipeMatch[1]
      .split("|")
      .map((s) => s.trim())
      .filter(Boolean);
  }
  return [];
}

/** Suggests matching assets from the scanned project for file/ObjectRef parameters. */
export function getSuggestedAssetsForParam(param: UnityCmdParamDef, assets: UnityAsset[]): UnityAsset[] {
  const n = param.name.toLowerCase();
  const d = param.description.toLowerCase();
  const t = param.param_type.toLowerCase();
  const isAssetLike =
    t === "objectref" ||
    ["path", "scene_path", "prefab", "base", "asset", "destination", "controller", "clip", "timeline", "material", "script", "shader", "file"].includes(n);
  if (!isAssetLike) return [];

  let filtered = assets;
  if (n.includes("scene")) {
    filtered = assets.filter((a) => a.asset_type === "Scene");
  } else if (n === "prefab" || n === "base" || d.includes("prefab")) {
    filtered = assets.filter((a) => a.asset_type === "Prefab");
  } else if (n === "controller" || d.includes("animatorcontroller")) {
    filtered = assets.filter((a) => a.rel_path.toLowerCase().endsWith(".controller"));
  } else if (n === "clip" || d.includes("animationclip")) {
    filtered = assets.filter((a) => a.rel_path.toLowerCase().endsWith(".anim"));
  } else if (n === "material" || d.includes("material")) {
    filtered = assets.filter((a) => a.asset_type === "Material");
  } else if (n === "script") {
    filtered = assets.filter((a) => a.asset_type === "Script");
  } else if (n === "timeline") {
    filtered = assets.filter((a) => a.rel_path.toLowerCase().endsWith(".playable"));
  }
  return (filtered.length ? filtered : assets).slice(0, 80);
}

export function isSceneTargetParam(param: UnityCmdParamDef): boolean {
  const n = param.name.toLowerCase();
  const d = param.description.toLowerCase();
  const t = param.param_type.toLowerCase();
  return (
    n === "target" ||
    n === "parent" ||
    n === "source" ||
    n === "instance" ||
    n === "instance_ids" ||
    n === "instance-ids" ||
    t === "objectid" ||
    t === "objectid[]" ||
    d.includes("gameobject")
  );
}
