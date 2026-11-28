import { computed, ref } from "vue";
import {
  EVAL_PRESETS,
  extractEvalString,
  parseTabAuditOutput,
  type AuditFindingRow,
} from "@/components/live/livePresets";
import { useLiveControlStore } from "@/composables/useLiveControlStore";
import { useWorkbench } from "@/composables/useWorkbench";
import type { UnityCliExecResult } from "@/types/unity";

function normalizeScenePath(p: string): string {
  return p.replace(/\\/g, "/").trim().toLowerCase();
}

export function useSceneLiveActions() {
  const {
    project,
    refreshProject,
    cliDetectUnityEnv,
    cliListLiveCommands,
    cliExecLiveCommand,
    notify,
  } = useWorkbench();

  const { envReport, catalog, openScenesInfo, auditTitle, auditRows, toolTextReport } =
    useLiveControlStore();

  const busyAction = ref<string | null>(null);
  const probing = ref(false);

  const isLiveConnected = computed(() => Boolean(envReport.value?.can_execute_live_commands));

  const isPipelineV1 = computed(() => {
    const cmds = catalog.value?.commands ?? [];
    if (
      cmds.some(
        (c) =>
          c.name === "editor.playmode start" ||
          c.name === "scene list_open" ||
          c.name === "script eval",
      )
    ) {
      return true;
    }
    const ver =
      envReport.value?.active_instance?.pipeline_version ||
      envReport.value?.pipeline_in_manifest ||
      "";
    if (!ver) return true;
    return !ver.trim().startsWith("0.");
  });

  function pickCmd(v1Name: string, legacyName: string): string {
    const cmds = catalog.value?.commands ?? [];
    if (cmds.some((c) => c.name === v1Name)) return v1Name;
    if (cmds.some((c) => c.name === legacyName)) return legacyName;
    return isPipelineV1.value ? v1Name : legacyName;
  }

  const openScenePaths = computed(() => {
    const set = new Set<string>();
    for (const s of openScenesInfo.value) {
      if (s.path) set.add(normalizeScenePath(s.path));
    }
    return set;
  });

  const activeUnityScene = computed(
    () => openScenesInfo.value.find((s) => s.isActive) ?? openScenesInfo.value[0] ?? null,
  );

  function isSceneOpenInUnity(relPath: string): boolean {
    return openScenePaths.value.has(normalizeScenePath(relPath));
  }

  async function syncOpenScenesQuiet() {
    const root = project.value?.root_path;
    if (!root || !envReport.value?.can_execute_live_commands) return;
    try {
      const res = await cliExecLiveCommand(pickCmd("scene list_open", "list_open_scenes"), [], root);
      if (!res?.success || !res.data || typeof res.data !== "object") return;
      const d = res.data as Record<string, unknown>;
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
    } catch {
      // Ignore quiet telemetry failure
    }
  }

  async function ensureLiveStatus(force = false) {
    const root = project.value?.root_path;
    if (!root || probing.value) return;
    if (envReport.value && !force) {
      if (envReport.value.can_execute_live_commands && !openScenesInfo.value.length) {
        await syncOpenScenesQuiet();
      }
      return;
    }
    probing.value = true;
    try {
      const report = await cliDetectUnityEnv(root, force);
      if (report) {
        envReport.value = report;
        if (report.can_execute_live_commands) {
          if (!catalog.value) {
            catalog.value = await cliListLiveCommands(root).catch(() => null);
          }
          await syncOpenScenesQuiet();
        }
      }
    } catch {
      // Offline mode stays silently available
    } finally {
      probing.value = false;
    }
  }

  async function execSceneCommand(
    cmdName: string,
    params: Array<{ name: string; value: string }>,
    label: string,
  ): Promise<UnityCliExecResult | null> {
    const root = project.value?.root_path;
    if (!root) return null;
    if (!envReport.value?.can_execute_live_commands) {
      await ensureLiveStatus(true);
    }
    if (!envReport.value?.can_execute_live_commands) {
      notify(envReport.value?.blocking_reason || "Unity 编辑器未连接，当前处于离线只读模式");
      return null;
    }
    if (busyAction.value) return null;
    busyAction.value = label;
    try {
      const res = await cliExecLiveCommand(cmdName, params, root);
      if (!res) {
        notify(`${label} 未执行：当前不在桌面运行环境或项目未打开`);
        return null;
      }
      if (res.success) notify(`${label} 完成 (${res.duration_ms}ms)`);
      else notify(`${label} 失败：${res.errors[0] || `退出码 ${res.exit_code}`}`);
      return res;
    } catch (err) {
      notify(`${label} 异常：${String(err)}`);
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function openSceneInUnity(relPath: string) {
    const short = relPath.split("/").pop()?.replace(/\.unity$/i, "") || relPath;
    const res = await execSceneCommand(
      pickCmd("scene open", "open_scene"),
      [{ name: "path", value: relPath }],
      `在 Unity 中打开 ${short}`,
    );
    if (res?.success) {
      await syncOpenScenesQuiet();
      await cliExecLiveCommand(pickCmd("editor focus", "editor_focus"), [], project.value!.root_path).catch(() => null);
    }
    return Boolean(res?.success);
  }

  async function toggleSceneInBuild(relPath: string, currentlyEnabled: boolean) {
    const cmd = currentlyEnabled
      ? pickCmd("scene remove_from_build", "remove_scene_from_build")
      : pickCmd("scene add_to_build", "add_scene_to_build");
    const params = currentlyEnabled
      ? [{ name: "path", value: relPath }]
      : [
          { name: "path", value: relPath },
          { name: "enabled", value: "true" },
        ];
    const res = await execSceneCommand(
      cmd,
      params,
      currentlyEnabled ? "移出 Build 列表" : "加入 Build 列表",
    );
    if (res?.success) {
      await refreshProject();
    }
    return Boolean(res?.success);
  }

  async function runLiveSceneAudit(
    presetId: "missing-scripts" | "camera-audio" | "scene-component-stats",
    title: string,
  ): Promise<{ rows: AuditFindingRow[]; rawText: string } | null> {
    const preset = EVAL_PRESETS.find((p) => p.id === presetId);
    if (!preset) return null;
    const cmd = pickCmd("script eval", "eval");
    const res = await execSceneCommand(cmd, [{ name: "code", value: preset.code }], title);
    if (!res) return null;

    auditTitle.value = title;
    toolTextReport.value = "";
    if (!res.success) {
      const errText = res.errors.join("\n") || res.raw_stderr || `退出码 ${res.exit_code}`;
      auditRows.value = [];
      toolTextReport.value = errText;
      return { rows: [], rawText: errText };
    }
    const text = extractEvalString(res.data);
    const parsed = parseTabAuditOutput(text);
    const rows = parsed.length
      ? parsed
      : [{ instanceId: null, name: "巡检通过", detail: "当前打开的场景未检测到异常项", isSummary: true }];
    auditRows.value = rows;
    return { rows, rawText: text };
  }

  async function selectObjectInUnity(instanceId: number | null | undefined, name?: string) {
    if (!instanceId) return;
    const cmd = pickCmd("gameobject set_selection", "set_selection");
    const paramKey = cmd === "gameobject set_selection" ? "instance-ids" : "instance_ids";
    const res = await execSceneCommand(
      cmd,
      [{ name: paramKey, value: JSON.stringify([instanceId]) }],
      `高亮选中 ${name || instanceId}`,
    );
    if (res?.success && project.value?.root_path) {
      await cliExecLiveCommand(pickCmd("editor focus", "editor_focus"), [], project.value.root_path).catch(() => null);
    }
  }

  return {
    envReport,
    busyAction,
    probing,
    isLiveConnected,
    activeUnityScene,
    openScenePaths,
    openScenesInfo,
    auditTitle,
    auditRows,
    toolTextReport,
    isSceneOpenInUnity,
    ensureLiveStatus,
    syncOpenScenesQuiet,
    openSceneInUnity,
    toggleSceneInBuild,
    runLiveSceneAudit,
    selectObjectInUnity,
  };
}
