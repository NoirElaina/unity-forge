import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useWorkbench } from "@/composables/useWorkbench";
import type { AgentBridgeInfo, RoadmapTask } from "@/types/unity";

const agentBridgeInfo = ref<AgentBridgeInfo | null>(null);
let listenersStarted = false;
let focusSyncTimer: ReturnType<typeof setTimeout> | null = null;

function formatLocalRoadmap(tasks: RoadmapTask[]): string {
  // Keep in-memory ROADMAP.md doc preview roughly in sync when external AI updates disk
  const countDone = tasks.filter((t) => t.done).length;
  return `# 项目开发工作流 (ROADMAP)\n\n> 共 ${tasks.length} 项任务（已完成 ${countDone} 项），完整分区内容已写入 .devhub/ROADMAP.md。\n`;
}

export function useAgentBridge() {
  const { project, isTauriEnv, notify } = useWorkbench();

  async function refreshAgentBridgeInfo(): Promise<AgentBridgeInfo | null> {
    if (!isTauriEnv()) return null;
    try {
      const info = await invoke<AgentBridgeInfo>("get_agent_bridge_info");
      agentBridgeInfo.value = info;
      return info;
    } catch {
      return null;
    }
  }

  async function syncPlanFromDisk(showToastIfChanged = false) {
    if (!project.value || !isTauriEnv()) return;
    try {
      const fresh = await invoke<RoadmapTask[]>("get_roadmap_tasks", {
        rootPath: project.value.root_path,
      });
      const prevJson = JSON.stringify(project.value.roadmap);
      const nextJson = JSON.stringify(fresh);
      if (prevJson !== nextJson) {
        project.value.roadmap = fresh;
        const doc = project.value.docs.find((d) => d.rel_path === ".devhub/ROADMAP.md");
        if (doc) doc.content = formatLocalRoadmap(fresh);
        if (showToastIfChanged) notify("已同步最新外部计划变更");
      }
    } catch {
      // ignore transient disk read
    }
  }

  async function installProjectAgentConfigs(mode: "mcp_json" | "guide"): Promise<string | null> {
    if (!project.value || !isTauriEnv()) {
      notify("请先打开一个本地 Unity 工程目录");
      return null;
    }
    try {
      const rel = await invoke<string>("install_project_agent_configs", {
        rootPath: project.value.root_path,
        mode,
      });
      notify(`已写入 ${rel}，外部 AI 可立即连接操作当前计划`);
      return rel;
    } catch (err) {
      notify(`写入配置失败: ${String(err)}`);
      return null;
    }
  }

  async function startAgentBridgeListeners() {
    if (listenersStarted || !isTauriEnv()) return;
    listenersStarted = true;

    void refreshAgentBridgeInfo().then((info) => {
      if (!info?.running) {
        setTimeout(() => void refreshAgentBridgeInfo(), 500);
      }
    });

    try {
      await listen<{ root_path?: string; action?: string; title?: string }>("agent-plan-updated", (e) => {
        void syncPlanFromDisk(false);
        void refreshAgentBridgeInfo();
        const title = e.payload?.title;
        notify(title ? `外部 AI 已更新计划：${title}` : "外部 AI 已更新项目计划");
      });
      await listen<{ rel_path?: string }>("agent-docs-updated", (e) => {
        void refreshAgentBridgeInfo();
        notify(`外部 AI 已更新文档：${e.payload?.rel_path || ""}`);
      });
      await listen("agent-bridge-log", () => {
        void refreshAgentBridgeInfo();
      });
    } catch {
      // ignore non-Tauri preview
    }

    window.addEventListener("focus", () => {
      if (focusSyncTimer) clearTimeout(focusSyncTimer);
      focusSyncTimer = setTimeout(() => {
        void syncPlanFromDisk(false);
      }, 250);
    });
  }

  return {
    agentBridgeInfo,
    refreshAgentBridgeInfo,
    syncPlanFromDisk,
    installProjectAgentConfigs,
    startAgentBridgeListeners,
  };
}
