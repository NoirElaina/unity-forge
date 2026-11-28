import { ref } from "vue";
import type { AuditFindingRow, LiveConsoleEntry, LiveHierarchyNode } from "@/components/live/livePresets";
import type {
  UnityCliEnvReport,
  UnityCliExecResult,
  UnityLiveCommandCatalog,
} from "@/types/unity";

/**
 * Module-scoped session state for LiveControlView so switching top navigation tabs
 * resumes instantaneously (0ms) without discarding the command catalog or live telemetry.
 */
export function useLiveControlStore() {
  return liveControlStore;
}

const liveControlStore = {
  loadedProjectKey: ref<string>(""),
  targetPath: ref<string>(""),
  envReport: ref<UnityCliEnvReport | null>(null),
  catalog: ref<UnityLiveCommandCatalog | null>(null),
  openScenesInfo: ref<Array<{ name: string; path: string; isDirty?: boolean; isActive?: boolean }>>([]),
  currentTimeScale: ref<number>(1),
  qualityLevels: ref<string[]>([]),
  currentQualityIdx: ref<number>(-1),
  consoleLogs: ref<LiveConsoleEntry[]>([]),
  consoleCounts: ref<{ error: number; warn: number; log: number } | null>(null),
  liveHierarchy: ref<LiveHierarchyNode[]>([]),
  rightTab: ref<"overview_ops" | "command" | "hierarchy" | "logs" | "capture">("overview_ops"),
  selectedCmdName: ref("editor status"),
  auditTitle: ref(""),
  auditRows: ref<AuditFindingRow[]>([]),
  toolTextReport: ref(""),
  lastResult: ref<UnityCliExecResult | null>(null),
  lastScreenshotUrl: ref<string | null>(null),
  screenshotLabel: ref(""),
};

export function resetLiveControlSnapshotForProject(projectRoot: string) {
  liveControlStore.loadedProjectKey.value = "";
  liveControlStore.targetPath.value = projectRoot;
  liveControlStore.envReport.value = null;
  liveControlStore.catalog.value = null;
  liveControlStore.openScenesInfo.value = [];
  liveControlStore.qualityLevels.value = [];
  liveControlStore.currentQualityIdx.value = -1;
  liveControlStore.consoleLogs.value = [];
  liveControlStore.consoleCounts.value = null;
  liveControlStore.liveHierarchy.value = [];
  liveControlStore.auditTitle.value = "";
  liveControlStore.auditRows.value = [];
  liveControlStore.toolTextReport.value = "";
  liveControlStore.lastResult.value = null;
  liveControlStore.lastScreenshotUrl.value = null;
  liveControlStore.screenshotLabel.value = "";
}
