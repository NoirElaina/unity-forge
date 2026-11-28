<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { CameraIcon } from "@lucide/vue";
import ExpandPreviewDialog from "@/components/ExpandPreviewDialog.vue";
import LiveAdvancedDialog from "@/components/live/LiveAdvancedDialog.vue";
import LiveCommandCatalogPanel from "@/components/live/LiveCommandCatalogPanel.vue";
import LiveConsolePanel from "@/components/live/LiveConsolePanel.vue";
import LiveHierarchyPanel from "@/components/live/LiveHierarchyPanel.vue";
import LiveOpsToolbox from "@/components/live/LiveOpsToolbox.vue";
import LiveStatusHeader from "@/components/live/LiveStatusHeader.vue";
import {
  EVAL_PRESETS,
  extractEvalString,
  parseTabAuditOutput,
  type LiveConsoleEntry,
  type LiveHierarchyNode,
} from "@/components/live/livePresets";
import { getCommandZhTitle } from "@/components/live/unityCommandHelper";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  resetLiveControlSnapshotForProject,
  useLiveControlStore,
} from "@/composables/useLiveControlStore";
import { useWorkbench } from "@/composables/useWorkbench";
import type { UnityCliExecResult } from "@/types/unity";

const {
  project,
  activeView,
  openProjectPath,
  refreshProject,
  saveRoadmap,
  cliDetectUnityEnv,
  cliListLiveCommands,
  cliExecLiveCommand,
  cliOpenUnityProject,
  cliCloseUnityProject,
  cliManagePipelinePkg,
  cliRecompileUnity,
  cliRunUnityTests,
  readLocalImageDataUrl,
  notify,
} = useWorkbench();

const {
  loadedProjectKey,
  targetPath,
  envReport,
  catalog,
  openScenesInfo,
  currentTimeScale,
  qualityLevels,
  currentQualityIdx,
  consoleLogs,
  consoleCounts,
  liveHierarchy,
  rightTab,
  selectedCmdName,
  auditTitle,
  auditRows,
  toolTextReport,
  lastResult,
  lastScreenshotUrl,
  screenshotLabel,
} = useLiveControlStore();

const detecting = ref(false);
const syncing = ref(false);
const hierarchyLoading = ref(false);
const busyAction = ref<string | null>(null);
const advancedOpen = ref(false);
const expandOutputOpen = ref(false);
const expandOutputKind = ref<"report" | "receipt">("report");
const logFilter = ref<"all" | "error" | "warning">("all");

const effectiveProjectPath = computed(() => targetPath.value || project.value?.root_path || "");
const isConnected = computed(() => Boolean(envReport.value?.can_execute_live_commands));

function hasCmd(name: string): boolean {
  return Boolean(catalog.value?.commands.some((c) => c.name === name));
}

const isPipelineV1 = computed(() => {
  if (hasCmd("editor.playmode start") || hasCmd("scene list_open") || hasCmd("script eval")) return true;
  const ver = envReport.value?.active_instance?.pipeline_version || envReport.value?.pipeline_in_manifest || "";
  if (!ver) return true;
  return !ver.trim().startsWith("0.");
});

function pickCmd(v1Name: string, legacyName: string): string {
  if (hasCmd(v1Name)) return v1Name;
  if (hasCmd(legacyName)) return legacyName;
  return isPipelineV1.value ? v1Name : legacyName;
}

const customZeroParamCommands = computed(() =>
  (catalog.value?.commands ?? []).filter((c) => c.is_custom && c.parameters.every((p) => !p.required)),
);

const activeSceneLabel = computed(() => {
  const active = openScenesInfo.value.find((s) => s.isActive) ?? openScenesInfo.value[0];
  return active ? `${active.name}${active.isDirty ? " *" : ""}` : "未同步";
});

const consoleSummary = computed(() => {
  let errors = 0;
  let warnings = 0;
  for (const item of consoleLogs.value) {
    const s = (item.level || item.logType || item.severity || item.type || "").toLowerCase();
    if (s.includes("err") || s.includes("exc") || s.includes("assert")) errors++;
    else if (s.includes("warn")) warnings++;
  }
  const c = consoleCounts.value;
  return {
    errors: Math.max(errors, c?.error ?? 0),
    warnings: Math.max(warnings, c?.warn ?? 0),
    total: consoleLogs.value.length,
  };
});

const openScenePathSet = computed(() => new Set(openScenesInfo.value.map((s) => s.path)));

function formattedLastResult(): string {
  const r = lastResult.value;
  if (!r) return "";
  if (r.data !== null && r.data !== undefined) {
    try {
      return JSON.stringify(r.data, null, 2);
    } catch {
      return String(r.data);
    }
  }
  return r.raw_stdout || r.raw_stderr || "";
}

async function execQuietCommand(
  cmdName: string,
  params: Array<{ name: string; value: string }> = [],
): Promise<UnityCliExecResult | null> {
  const pPath = effectiveProjectPath.value;
  if (!pPath || !envReport.value?.can_execute_live_commands) return null;
  try {
    return await cliExecLiveCommand(cmdName, params, pPath);
  } catch {
    return null;
  }
}

async function syncHierarchy() {
  if (!envReport.value?.can_execute_live_commands || hierarchyLoading.value) return;
  hierarchyLoading.value = true;
  try {
    const res = await execQuietCommand(pickCmd("scene get_hierarchy", "get_scene_hierarchy"));
    if (res?.success && res.data && typeof res.data === "object") {
      const d = res.data as Record<string, unknown>;
      const roots = (d.roots || d.rootGameObjects || d.hierarchy || d.nodes || (Array.isArray(d) ? d : [])) as LiveHierarchyNode[];
      liveHierarchy.value = Array.isArray(roots) ? roots : [];
    }
  } finally {
    hierarchyLoading.value = false;
  }
}

async function syncGlobalSnapshot() {
  if (!envReport.value?.can_execute_live_commands || syncing.value) return;
  syncing.value = true;
  try {
    const scenesCmd = pickCmd("scene list_open", "list_open_scenes");
    const timeCmd = pickCmd("settings.time get", "get_time_settings");
    const qualityCmd = pickCmd("settings.quality get", "get_quality_settings");
    const consoleCmd = pickCmd("console get", "get_console_logs");

    const consoleParams =
      consoleCmd === "console get"
        ? [{ name: "tail", value: "100" }, { name: "level", value: "log" }]
        : [{ name: "severity", value: "all" }, { name: "limit", value: "100" }];

    const [scenesRes, timeRes, qualityRes, logsRes] = await Promise.all([
      execQuietCommand(scenesCmd),
      execQuietCommand(timeCmd),
      execQuietCommand(qualityCmd),
      execQuietCommand(consoleCmd, consoleParams),
    ]);

    if (scenesRes?.success && scenesRes.data && typeof scenesRes.data === "object") {
      const d = scenesRes.data as Record<string, unknown>;
      let list: Array<Record<string, unknown>> = [];
      if (Array.isArray(d)) list = d as Array<Record<string, unknown>>;
      else if (Array.isArray(d.scenes)) list = d.scenes as Array<Record<string, unknown>>;
      else if (Array.isArray(d.items)) list = d.items as Array<Record<string, unknown>>;
      else if (typeof d.path === "string" || typeof d.name === "string") list = [d];
      openScenesInfo.value = list.map((s) => ({
        name: String(s.name || String(s.path || "").split("/").pop()?.replace(/\.unity$/i, "") || "Scene"),
        path: String(s.path || ""),
        isDirty: Boolean(s.isDirty),
        isActive: Boolean(s.isActive ?? true),
      }));
    }

    if (timeRes?.success && timeRes.data && typeof timeRes.data === "object") {
      const td = timeRes.data as Record<string, unknown>;
      const vals = (td.values && typeof td.values === "object" ? td.values : td) as Record<string, unknown>;
      const ts = Number(vals["time-scale"] ?? vals.timeScale);
      if (Number.isFinite(ts)) currentTimeScale.value = ts;
    }

    if (qualityRes?.success && qualityRes.data && typeof qualityRes.data === "object") {
      const qd = qualityRes.data as Record<string, unknown>;
      const vals = (qd.values && typeof qd.values === "object" ? qd.values : qd) as Record<string, unknown>;
      const namesRaw = vals["level-names"] ?? vals.levelNames;
      if (Array.isArray(namesRaw)) qualityLevels.value = namesRaw.map((n) => String(n));
      const lvl = Number(vals.level ?? vals.currentLevel);
      if (Number.isFinite(lvl)) currentQualityIdx.value = lvl;
    }

    if (logsRes?.success && logsRes.data && typeof logsRes.data === "object") {
      const d = logsRes.data as Record<string, unknown>;
      const list = (d.entries || d.logs || d.items || (Array.isArray(d) ? d : [])) as LiveConsoleEntry[];
      consoleLogs.value = Array.isArray(list) ? list : [];
      if (d.counts && typeof d.counts === "object") {
        const c = d.counts as Record<string, unknown>;
        consoleCounts.value = { error: Number(c.error ?? 0), warn: Number(c.warn ?? 0), log: Number(c.log ?? 0) };
      } else {
        consoleCounts.value = null;
      }
    }

    // Only pull heavy hierarchy tree when user is actively inspecting Hierarchy tab
    if (rightTab.value === "hierarchy") {
      await syncHierarchy();
    }
  } finally {
    syncing.value = false;
  }
}

async function runDetection(force = false, forceFull = false) {
  const tgt = effectiveProjectPath.value || undefined;
  if (detecting.value) return;
  if (!force && envReport.value && tgt && loadedProjectKey.value === tgt) return;
  detecting.value = true;
  try {
    const report = await cliDetectUnityEnv(tgt, forceFull);
    envReport.value = report;
    if (tgt) loadedProjectKey.value = tgt;

    const loadPath = report?.active_instance?.project_path || report?.target_project_path || effectiveProjectPath.value;
    if (!report?.active_instance) catalog.value = null;

    const tasks: Array<Promise<unknown>> = [];
    if (report?.active_instance && loadPath && (!catalog.value || force || catalog.value.project_path !== loadPath)) {
      tasks.push(
        cliListLiveCommands(loadPath)
          .then((cat) => { catalog.value = cat; })
          .catch(() => { catalog.value = null; }),
      );
    }
    if (report?.can_execute_live_commands) tasks.push(syncGlobalSnapshot());
    await Promise.all(tasks);
  } catch (err) {
    notify(`检测 Unity 环境失败: ${String(err)}`);
  } finally {
    detecting.value = false;
  }
}

watch(
  () => project.value?.root_path,
  (root) => {
    if (!root) return;
    if (loadedProjectKey.value && loadedProjectKey.value !== root) resetLiveControlSnapshotForProject(root);
    else if (!targetPath.value) targetPath.value = root;
    void runDetection(false, false);
  },
  { immediate: true },
);

watch(catalog, (cat) => {
  if (!cat?.commands.length) return;
  if (!cat.commands.some((c) => c.name === selectedCmdName.value)) {
    selectedCmdName.value = cat.commands[0].name;
  }
});

watch(rightTab, (tab) => {
  if (tab === "hierarchy" && isConnected.value && !liveHierarchy.value.length) {
    void syncHierarchy();
  }
});

async function runAction(label: string, fn: () => Promise<UnityCliExecResult | null>, refreshEnvAfter = false) {
  if (busyAction.value) return null;
  busyAction.value = label;
  try {
    const res = await fn();
    if (res) {
      lastResult.value = res;
      if (res.success) notify(`${label} 完成 (${res.duration_ms}ms)`);
      else notify(`${label} 失败：${res.errors[0] || `退出码 ${res.exit_code}`}`);
    }
    if (refreshEnvAfter) await runDetection(true, true);
    return res;
  } catch (err) {
    notify(`${label} 异常: ${String(err)}`);
    return null;
  } finally {
    busyAction.value = null;
  }
}

async function execLive(
  cmdName: string,
  params: Array<{ name: string; value: string }> = [],
  label?: string,
): Promise<UnityCliExecResult | null> {
  const pPath = effectiveProjectPath.value;
  if (!pPath) {
    notify("请先选择一个工程目录");
    return null;
  }
  if (!envReport.value?.can_execute_live_commands) {
    notify(envReport.value?.blocking_reason || "当前 Unity 实例未就绪");
    return null;
  }
  return await runAction(label || cmdName, () => cliExecLiveCommand(cmdName, params, pPath));
}

async function runToolboxJsonCommand(v1: string, v08: string, label: string, params: Array<{ name: string; value: string }> = []) {
  const res = await execLive(pickCmd(v1, v08), params, label);
  if (!res) return;
  rightTab.value = "overview_ops";
  auditTitle.value = label;
  auditRows.value = [];
  toolTextReport.value = res.success
    ? extractEvalString(res.data)
    : res.errors.join("\n") || res.raw_stderr || `退出码 ${res.exit_code}`;
}

async function setTimeScale(scale: number) {
  const cmd = pickCmd("settings.time set", "set_time_settings");
  const key = cmd.startsWith("settings.") ? "time-scale" : "timeScale";
  const res = await execLive(cmd, [{ name: "settings", value: JSON.stringify({ [key]: scale }) }, { name: "confirm", value: "true" }], `倍速 ${scale}×`);
  if (res?.success) currentTimeScale.value = scale;
}

async function setQualityLevel(idx: number) {
  const res = await execLive(pickCmd("settings.quality set", "set_quality_settings"), [{ name: "settings", value: JSON.stringify({ level: idx }) }, { name: "confirm", value: "true" }], `画质 ${qualityLevels.value[idx] || idx}`);
  if (res?.success) currentQualityIdx.value = idx;
}

async function openSceneInUnity(relPath: string) {
  const res = await execLive(pickCmd("scene open", "open_scene"), [{ name: "path", value: relPath }], `打开场景 ${relPath.split("/").pop()}`);
  if (res?.success) void syncGlobalSnapshot();
}

async function toggleSceneInBuild(relPath: string, currentlyEnabled: boolean) {
  const cmd = currentlyEnabled ? pickCmd("scene remove_from_build", "remove_scene_from_build") : pickCmd("scene add_to_build", "add_scene_to_build");
  const params = currentlyEnabled ? [{ name: "path", value: relPath }] : [{ name: "path", value: relPath }, { name: "enabled", value: "true" }];
  const res = await execLive(cmd, params, currentlyEnabled ? "移出 Build" : "加入 Build");
  if (res?.success) await refreshProject();
}

async function createPrimitiveObject(primitive: "" | "cube" | "plane" | "sphere" | "capsule", label: string) {
  const params: Array<{ name: string; value: string }> = [{ name: "name", value: label }];
  if (primitive) params.push({ name: "primitive", value: primitive });
  const res = await execLive(pickCmd("gameobject create", "create_gameobject"), params, `创建 ${label}`);
  if (!res?.success) return;
  rightTab.value = "overview_ops";
  auditTitle.value = `已在当前场景创建：${label}`;
  toolTextReport.value = "";
  const d = (res.data && typeof res.data === "object" ? res.data : null) as Record<string, unknown> | null;
  const newId = d && typeof d.instanceId === "number" ? d.instanceId : null;
  auditRows.value = newId
    ? [{ instanceId: newId, name: String(d?.name || label), detail: `实例 ID #${newId} · 已加入当前场景` }]
    : [];
  if (!newId) toolTextReport.value = extractEvalString(res.data);
  void syncGlobalSnapshot();
}

async function runAuditButton(presetId: "missing-scripts" | "camera-audio" | "scene-component-stats", title: string) {
  const preset = EVAL_PRESETS.find((p) => p.id === presetId);
  if (!preset) return;
  const res = await execLive(pickCmd("script eval", "eval"), [{ name: "code", value: preset.code }], title);
  if (!res) return;
  rightTab.value = "overview_ops";
  auditTitle.value = title;
  toolTextReport.value = "";
  if (!res.success) {
    auditRows.value = [];
    toolTextReport.value = res.errors.join("\n") || res.raw_stderr || `退出码 ${res.exit_code}`;
    return;
  }
  const parsed = parseTabAuditOutput(extractEvalString(res.data));
  auditRows.value = parsed.length
    ? parsed
    : [{ instanceId: null, name: "巡检完成", detail: "未检测到异常项目，当前场景状态良好", isSummary: true }];
}

async function runUnloadMemory() {
  const preset = EVAL_PRESETS.find((p) => p.id === "unload-unused");
  if (!preset) return;
  const res = await execLive(pickCmd("script eval", "eval"), [{ name: "code", value: preset.code }], "释放闲置资源内存");
  if (res) {
    rightTab.value = "overview_ops";
    auditTitle.value = "内存清理结果";
    auditRows.value = [];
    toolTextReport.value = res.success ? extractEvalString(res.data) : res.errors.join("\n");
  }
}

async function enableAutoTick() {
  const cmd = pickCmd("editor set_auto_tick", "set_autotick");
  const params = cmd === "editor set_auto_tick" ? [{ name: "enabled", value: "true" }, { name: "persist", value: "true" }] : [{ name: "enable", value: "true" }];
  await execLive(cmd, params, "开启后台保活 Tick");
}

async function enableRunInBackground() {
  if (!hasCmd("editor.playmode set_run_in_background") && !isPipelineV1.value) {
    await enableAutoTick();
    return;
  }
  await execLive("editor.playmode set_run_in_background", [{ name: "enabled", value: "true" }], "开启后台运行不暂停");
}

async function selectObjectInUnity(instanceId: number, name: string) {
  const cmd = pickCmd("gameobject set_selection", "set_selection");
  const paramKey = cmd === "gameobject set_selection" ? "instance-ids" : "instance_ids";
  const res = await execLive(cmd, [{ name: paramKey, value: JSON.stringify([instanceId]) }], `选中 ${name}`);
  if (res?.success) await execQuietCommand(pickCmd("editor focus", "editor_focus"));
}

async function captureViewport(view: "game" | "scene", switchToCaptureTab = true) {
  let res: UnityCliExecResult | null = null;
  if (hasCmd("capture game_view") || hasCmd("capture scene_view") || isPipelineV1.value) {
    res = await execLive(
      view === "game" ? "capture game_view" : "capture scene_view",
      [{ name: "output-path", value: `Temp/pipeline-screenshots/${view}_latest.png` }, { name: "include-inline-image", value: "true" }, { name: "max-resolution", value: "1280" }],
      `捕获 ${view === "game" ? "Game" : "Scene"} 画面`,
    );
  } else {
    res = await execLive("screenshot", [{ name: "view", value: view }], `捕获 ${view === "game" ? "Game" : "Scene"} 画面`);
  }
  if (!res?.success || !res.data || typeof res.data !== "object") return;
  const d = res.data as Record<string, unknown>;
  const inlineRaw = String(d.inlineImage || d.image || d.imageBase64 || d.base64 || d.pngBase64 || d.dataUrl || "");
  const imgPath = String(d.filePath || d.path || d.outputPath || "");
  if (inlineRaw) lastScreenshotUrl.value = inlineRaw.startsWith("data:") ? inlineRaw : `data:image/png;base64,${inlineRaw}`;
  else if (imgPath) lastScreenshotUrl.value = await readLocalImageDataUrl(imgPath, effectiveProjectPath.value);
  if (lastScreenshotUrl.value) {
    screenshotLabel.value = `${view === "game" ? "Game 游戏视口" : "Scene 编辑视口"}${imgPath ? ` · ${imgPath.split(/[\\/]/).pop()}` : ""}`;
    auditTitle.value = screenshotLabel.value;
    auditRows.value = [];
    toolTextReport.value = "";
    if (switchToCaptureTab) rightTab.value = "capture";
  }
}

async function handleClearConsole() {
  const res = await execLive(pickCmd("console clear", "clear_console"), [], "清空 Unity Console");
  if (res?.success) {
    consoleLogs.value = [];
    consoleCounts.value = { error: 0, warn: 0, log: 0 };
  }
}

async function handleRunTests(mode: "EditMode" | "PlayMode") {
  const res = await runAction(`运行 ${mode} 测试`, () => cliRunUnityTests(mode, isConnected.value, effectiveProjectPath.value));
  if (res) {
    rightTab.value = "overview_ops";
    auditTitle.value = `${mode} 测试报告`;
    auditRows.value = [];
    toolTextReport.value = extractEvalString(res.data) || res.errors.join("\n") || (res.success ? "测试已完成" : "部分测试失败");
  }
}

async function pushIssueToRoadmap(title: string, refId?: string) {
  if (!project.value) {
    notify("请先在工作台打开此 Unity 工程，再写入计划");
    return;
  }
  const cleanTitle = title.replace(/\s+/g, " ").trim().slice(0, 96);
  const next = [
    {
      id: Date.now(),
      milestone: "M1 核心联调",
      title: `修复：${cleanTitle}`,
      status: "todo" as const,
      tag: "排查",
      ref_kind: refId ? "asset" : "",
      ref_id: refId || "",
      done: false,
    },
    ...project.value.roadmap,
  ];
  await saveRoadmap(next);
  notify("已写入研发计划，外部 AI 可直接拉取");
}

function buildReportSummaryText(): string {
  const header = `[Unity 实时排查] 场景：${activeSceneLabel.value} | ${auditTitle.value || "反馈"}\n`;
  if (auditRows.value.length) {
    return header + auditRows.value.map((r) => `- ${r.name}: ${r.detail}`).join("\n");
  }
  return header + toolTextReport.value;
}

function copyReportForAi() {
  void navigator.clipboard?.writeText(buildReportSummaryText());
  notify("已复制排查摘要，可直接粘贴给外部 AI");
}

function copyConsoleEntryForAi(entry: LiveConsoleEntry) {
  const lvl = entry.logType || entry.level || entry.severity || entry.type || "Log";
  const msg = entry.message || entry.condition || "";
  const stack = entry.stackTrace ? `\n\`\`\`\n${entry.stackTrace}\n\`\`\`` : "";
  const text = `[Unity ${lvl}] 场景：${activeSceneLabel.value}\n${msg}${stack}`;
  void navigator.clipboard?.writeText(text);
  notify("已复制报错与堆栈给外部 AI");
}

function copyAllErrorsForAi() {
  const errs = consoleLogs.value.filter((l) => {
    const s = (l.level || l.logType || l.severity || l.type || "").toLowerCase();
    return s.includes("err") || s.includes("exc") || s.includes("assert");
  });
  const text = errs
    .slice(0, 20)
    .map((e, i) => `${i + 1}. ${e.message || e.condition || ""}${e.stackTrace ? `\n   ${e.stackTrace.split("\n").slice(0, 3).join("\n   ")}` : ""}`)
    .join("\n\n");
  void navigator.clipboard?.writeText(`[Unity Console 报错清单 · ${activeSceneLabel.value}]\n\n${text}`);
  notify(`已复制 ${Math.min(errs.length, 20)} 条报错给外部 AI`);
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col gap-3 overflow-hidden">
    <!-- 顶部合并状态与全局快控 -->
    <LiveStatusHeader
      :env-report="envReport"
      :effective-project-path="effectiveProjectPath"
      :detecting="detecting"
      :syncing="syncing"
      :busy-action="busyAction"
      :active-scene-label="activeSceneLabel"
      :current-time-scale="currentTimeScale"
      :quality-levels="qualityLevels"
      :current-quality-idx="currentQualityIdx"
      :console-errors="consoleSummary.errors"
      :console-warnings="consoleSummary.warnings"
      @install-pipeline="(u) => runAction(u ? '升级 Pipeline' : '安装 Pipeline', () => cliManagePipelinePkg(u, effectiveProjectPath), true)"
      @play-cmd="(a) => execLive(pickCmd(`editor.playmode ${a}`, `editor_${a === 'start' ? 'play' : a}`), [], a === 'start' ? '开始试玩' : a === 'pause' ? '暂停' : '停止')"
      @save-all="execLive(pickCmd('editor save_all', 'save_all'), [], '保存全部场景')"
      @recompile="runAction('静默重编译 C#', () => cliRecompileUnity(effectiveProjectPath))"
      @focus-unity="execLive(pickCmd('editor focus', 'editor_focus'), [], '置顶 Unity')"
      @open-unity="runAction('启动 Unity', () => cliOpenUnityProject(effectiveProjectPath), true)"
      @close-unity="runAction('关闭 Unity', () => cliCloseUnityProject(effectiveProjectPath), true)"
      @open-advanced="advancedOpen = true"
      @refresh-detect="runDetection(true, !isConnected)"
      @takeover-instance="(p) => { loadedProjectKey = ''; targetPath = p; runDetection(true, false); }"
      @switch-project="openProjectPath"
      @set-time-scale="setTimeScale"
      @set-quality="setQualityLevel"
      @clear-console="handleClearConsole"
      @open-logs="(f) => { logFilter = f; rightTab = 'logs'; }"
    />

    <!-- 主工作区 -->
    <Card size="sm" class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
      <CardHeader class="shrink-0">
        <div class="flex flex-wrap items-center justify-between gap-2.5">
          <div class="min-w-0">
            <CardTitle>Unity 联动工作台</CardTitle>
            <CardDescription class="truncate">
              {{
                busyAction
                  ? `正在执行：${busyAction}...`
                  : lastResult
                    ? `最近执行：${lastResult.command} (${lastResult.success ? "成功" : "失败"} · ${lastResult.duration_ms}ms)`
                    : "高频排雷、Console 报错直通外部 AI、按需活场景树与完整 CLI 指令台"
              }}
            </CardDescription>
          </div>

          <Tabs v-model="rightTab">
            <TabsList class="h-auto! max-w-full flex-wrap justify-start gap-1 rounded-2xl! p-1">
              <TabsTrigger value="overview_ops" class="h-7! flex-none! px-2.5 text-xs">运维工具箱</TabsTrigger>
              <TabsTrigger value="logs" class="h-7! flex-none! px-2.5 text-xs">Console ({{ consoleSummary.total }})</TabsTrigger>
              <TabsTrigger value="hierarchy" class="h-7! flex-none! px-2.5 text-xs">活场景树 ({{ liveHierarchy.length }})</TabsTrigger>
              <TabsTrigger value="capture" class="h-7! flex-none! px-2.5 text-xs">视口画面</TabsTrigger>
              <TabsTrigger value="command" class="h-7! flex-none! px-2.5 text-xs">底层指令集</TabsTrigger>
            </TabsList>
          </Tabs>
        </div>
      </CardHeader>

      <CardContent class="flex min-h-0 flex-1 flex-col overflow-hidden">
        <LiveOpsToolbox
          v-if="rightTab === 'overview_ops'"
          :is-connected="isConnected"
          :busy-action="busyAction"
          :has-diagnostics-audit="hasCmd('diagnostics run_audit')"
          :scenes="project?.scenes ?? []"
          :open-scene-paths="openScenePathSet"
          :custom-zero-param-commands="customZeroParamCommands"
          :get-command-title="getCommandZhTitle"
          :audit-title="auditTitle"
          :audit-rows="auditRows"
          :tool-text-report="toolTextReport"
          :last-screenshot-url="lastScreenshotUrl"
          :screenshot-label="screenshotLabel"
          @capture="(v) => captureViewport(v, false)"
          @save-scene="execLive(pickCmd('scene save', 'save_scene'), [], '保存当前场景')"
          @enable-autotick="enableAutoTick"
          @enable-run-bg="enableRunInBackground"
          @create-primitive="createPrimitiveObject"
          @get-selection="runToolboxJsonCommand('gameobject get_selection', 'get_selection', '当前 Unity 选中对象')"
          @run-audit="runAuditButton"
          @run-toolbox="runToolboxJsonCommand"
          @run-tests="handleRunTests"
          @refresh-assets="execLive(pickCmd('editor invoke_menu', 'menu'), [{ name: 'path', value: 'Assets/Refresh' }], '刷新重导 Assets')"
          @unload-memory="runUnloadMemory"
          @open-scene="openSceneInUnity"
          @toggle-build="toggleSceneInBuild"
          @select-instance="selectObjectInUnity"
          @open-capture-tab="rightTab = 'capture'"
          @expand-report="expandOutputKind = 'report'; expandOutputOpen = true"
          @copy-report="copyReportForAi"
          @push-report-plan="pushIssueToRoadmap(auditTitle || 'Unity 巡检异常', openScenesInfo[0]?.path)"
          @goto-scenes-view="activeView = 'scenes'"
        />

        <LiveConsolePanel
          v-else-if="rightTab === 'logs'"
          :logs="consoleLogs"
          :counts="consoleCounts"
          :log-filter="logFilter"
          :is-connected="isConnected"
          :syncing="syncing"
          :busy-action="busyAction"
          @update:log-filter="logFilter = $event"
          @refresh="syncGlobalSnapshot"
          @clear="handleClearConsole"
          @copy-entry="copyConsoleEntryForAi"
          @copy-all-errors="copyAllErrorsForAi"
          @push-entry-plan="(e) => pushIssueToRoadmap(e.message || e.condition || 'Console 报错')"
        />

        <LiveHierarchyPanel
          v-else-if="rightTab === 'hierarchy'"
          :hierarchy="liveHierarchy"
          :is-connected="isConnected"
          :loading="hierarchyLoading"
          @refresh="syncHierarchy"
          @select-instance="selectObjectInUnity"
        />

        <div v-else-if="rightTab === 'capture'" class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-hidden">
          <div class="flex shrink-0 items-center justify-between gap-2">
            <span class="text-xs text-muted-foreground">{{ screenshotLabel || "按需抓取实时 Game / Scene 画面" }}</span>
            <div class="flex items-center gap-1.5">
              <Button size="xs" variant="outline" class="gap-1" :disabled="!isConnected || Boolean(busyAction)" @click="captureViewport('game', true)">
                <CameraIcon class="size-3.5" />
                <span>捕获 Game 视口</span>
              </Button>
              <Button size="xs" variant="outline" class="gap-1" :disabled="!isConnected || Boolean(busyAction)" @click="captureViewport('scene', true)">
                <CameraIcon class="size-3.5" />
                <span>捕获 Scene 视口</span>
              </Button>
            </div>
          </div>
          <div class="flex min-h-0 flex-1 items-center justify-center overflow-hidden rounded-xl border border-border/60 bg-muted/25 p-2">
            <img v-if="lastScreenshotUrl" :src="lastScreenshotUrl" alt="Unity Viewport" class="max-h-full max-w-full rounded-lg object-contain" />
            <p v-else class="text-xs text-muted-foreground">尚未捕获实时视口画面</p>
          </div>
        </div>

        <LiveCommandCatalogPanel
          v-else
          :catalog="catalog"
          :assets="project?.assets ?? []"
          :hierarchy="liveHierarchy"
          :selected-cmd-name="selectedCmdName"
          :is-connected="isConnected"
          :busy-action="busyAction"
          :last-result="lastResult"
          @update:selected-cmd-name="selectedCmdName = $event"
          @exec-command="(n, p, l) => execLive(n, p, l)"
          @expand-receipt="expandOutputKind = 'receipt'; expandOutputOpen = true"
          @need-hierarchy="syncHierarchy"
        />
      </CardContent>
    </Card>

    <LiveAdvancedDialog
      :open="advancedOpen"
      :catalog="catalog"
      :busy-action="busyAction"
      :last-result="lastResult"
      :on-exec-command="execLive"
      @update:open="advancedOpen = $event"
    />

    <ExpandPreviewDialog
      v-model:open="expandOutputOpen"
      :title="expandOutputKind === 'receipt' ? `执行回执 · ${lastResult?.command || ''}` : auditTitle || '执行报告与实况预览'"
      :copy-text="expandOutputKind === 'receipt' ? formattedLastResult() : toolTextReport || auditRows.map((r) => `${r.name}: ${r.detail}`).join('\n')"
    >
      <template v-if="expandOutputKind === 'receipt'">
        <p v-for="(err, ei) in lastResult?.errors ?? []" :key="`me-${ei}`" class="mb-2 font-mono text-xs text-destructive">
          {{ err }}
        </p>
        <pre class="rounded-2xl border border-border/60 bg-muted/40 p-4 font-mono text-xs leading-relaxed whitespace-pre-wrap break-words">{{ formattedLastResult() }}</pre>
      </template>
      <div v-else class="space-y-3">
        <img v-if="lastScreenshotUrl && !auditRows.length && !toolTextReport" :src="lastScreenshotUrl" alt="Unity Capture" class="max-h-[65vh] w-full rounded-xl object-contain" />
        <div v-for="(row, idx) in auditRows" :key="`mr-${idx}`" class="flex items-center justify-between gap-2 rounded-xl border px-3 py-2 text-xs">
          <div class="min-w-0">
            <p class="font-semibold">{{ row.name }}</p>
            <p class="mt-0.5 text-muted-foreground">{{ row.detail }}</p>
          </div>
          <Button v-if="row.instanceId" variant="outline" size="xs" @click="selectObjectInUnity(row.instanceId, row.name)">
            Unity 中选中
          </Button>
        </div>
        <pre v-if="toolTextReport" class="rounded-2xl border border-border/60 bg-muted/40 p-4 font-mono text-xs leading-relaxed whitespace-pre-wrap break-words">{{ toolTextReport }}</pre>
      </div>
    </ExpandPreviewDialog>
  </div>
</template>
