import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { useDark, useStorage, useToggle } from "@vueuse/core";
import type {
  AppView,
  AsmdefAnalysisResult,
  LlmConfig,
  MaterialVisualMeta,
  RecentProjectRecord,
  RoadmapTask,
  ScanProgress,
  SemanticDiffResult,
  SemanticInspectResult,
  SmartMergeStatus,
  TextureImportMeta,
  UnityCliEnvReport,
  UnityCliExecResult,
  UnityLiveCommandCatalog,
  UnityProjectData,
} from "@/types/unity";

const isDark = useDark({ selector: "html", attribute: "class", valueDark: "dark", valueLight: "" });
const toggleDark = useToggle(isDark);

const activeView = ref<AppView>("overview");
const project = ref<UnityProjectData | null>(null);
const loading = ref(false);
const scanProgress = ref<ScanProgress | null>(null);
const errorMsg = ref<string | null>(null);
const toastMsg = ref<string | null>(null);

const recentProjects = ref<RecentProjectRecord[]>([]);
const apiConfig = useStorage<LlmConfig>("unity_forge_llm_api", {
  baseUrl: "https://api.openai.com/v1",
  model: "gpt-4o-mini",
  apiKey: "",
});

const inspectorState = ref<{ open: boolean; kind: "asset" | "so"; target: string }>({
  open: false,
  kind: "asset",
  target: "",
});

const selectedAssetPath = ref<string>("");
const selectedScenePath = ref<string>("");
const selectedSoSchemaIdx = ref<number>(0);
const selectedSoInstanceIdx = ref<number>(0);
const activeDocId = ref<string>("");
const aiContextTargets = ref<string[]>([]);

function isTauriEnv(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

let toastTimer: ReturnType<typeof setTimeout> | null = null;
function notify(msg: string) {
  toastMsg.value = msg;
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toastMsg.value = null;
  }, 2800);
}

async function loadRecentProjects() {
  if (!isTauriEnv()) return;
  try {
    recentProjects.value = await invoke<RecentProjectRecord[]>("get_recent_projects");
  } catch {
    recentProjects.value = [];
  }
}

async function removeRecentProject(rootPath: string) {
  if (!isTauriEnv()) return;
  recentProjects.value = await invoke<RecentProjectRecord[]>("remove_recent_project", { rootPath });
}

function closeProject() {
  project.value = null;
  errorMsg.value = null;
  aiContextTargets.value = [];
  activeView.value = "overview";
  void loadRecentProjects();
}

async function openProjectPath(rootPath: string) {
  if (!isTauriEnv()) {
    errorMsg.value = "当前在纯浏览器预览模式，请通过 Tauri 桌面端运行以读取本地 Unity 工程目录。";
    return;
  }
  loading.value = true;
  errorMsg.value = null;
  scanProgress.value = { stage: "准备扫描工程", detail: rootPath, percent: 5 };
  let unlisten: (() => void) | null = null;
  try {
    unlisten = await listen<ScanProgress>("scan-progress", (e) => {
      scanProgress.value = e.payload;
    });
    const data = await invoke<UnityProjectData>("scan_unity_project", { rootPath });
    project.value = data;
    selectedAssetPath.value = data.assets[0]?.rel_path ?? "";
    selectedScenePath.value = data.scenes[0]?.rel_path ?? "";
    selectedSoSchemaIdx.value = 0;
    selectedSoInstanceIdx.value = 0;
    activeDocId.value = data.docs[0]?.id ?? "";
    aiContextTargets.value = [];
    await loadRecentProjects();
    notify(`已索引 ${data.name}（${data.assets.length} 项资产）`);
  } catch (err) {
    errorMsg.value = String(err);
    notify(`打开失败: ${String(err)}`);
  } finally {
    unlisten?.();
    loading.value = false;
    scanProgress.value = null;
  }
}

async function pickAndOpenProject() {
  if (!isTauriEnv()) {
    notify("文件夹选择器需在 Tauri 桌面客户端中调用");
    return;
  }
  const selected = await open({ directory: true, multiple: false, title: "选择 Unity 工程根目录" });
  if (typeof selected === "string" && selected) {
    await openProjectPath(selected);
  }
}

async function createSampleUnityProject() {
  if (!isTauriEnv()) {
    notify("创建本地测试工程需在 Tauri 桌面客户端中调用");
    return;
  }
  const selected = await open({ directory: true, multiple: false, title: "选择或新建测试 Unity 工程空目录" });
  if (typeof selected !== "string" || !selected) return;
  loading.value = true;
  errorMsg.value = null;
  scanProgress.value = { stage: "正在生成测试工程", detail: selected, percent: 25 };
  try {
    const data = await invoke<UnityProjectData>("init_sample_unity_project", { rootPath: selected });
    project.value = data;
    selectedAssetPath.value = data.assets[0]?.rel_path ?? "";
    selectedScenePath.value = data.scenes[0]?.rel_path ?? "";
    activeDocId.value = data.docs[0]?.id ?? "";
    await loadRecentProjects();
    notify("已在本地生成测试 Unity 工程并完成扫描");
  } catch (err) {
    errorMsg.value = String(err);
    notify(`初始化测试工程失败: ${String(err)}`);
  } finally {
    loading.value = false;
    scanProgress.value = null;
  }
}

async function refreshProject() {
  if (!project.value) return;
  await openProjectPath(project.value.root_path);
}

async function saveRoadmap(tasks: RoadmapTask[]) {
  if (!project.value) return;
  const prev = project.value.roadmap;
  project.value.roadmap = tasks;
  if (!isTauriEnv()) return;
  try {
    const md = await invoke<string>("save_roadmap_tasks", { rootPath: project.value.root_path, tasks });
    const existingDoc = project.value.docs.find((d) => d.rel_path === ".devhub/ROADMAP.md");
    if (existingDoc) {
      existingDoc.content = md;
    } else {
      project.value.docs.push({
        id: ".devhub/ROADMAP.md",
        filename: "ROADMAP.md",
        rel_path: ".devhub/ROADMAP.md",
        title: "ROADMAP",
        content: md,
        is_root_readme: false,
      });
    }
  } catch (err) {
    project.value.roadmap = prev;
    notify(`保存计划失败: ${String(err)}`);
    throw err;
  }
}

async function saveDoc(relPath: string, content: string) {
  if (!project.value) return;
  const cleanRel = relPath.replace(/\\/g, "/");
  try {
    let updatedTasks: RoadmapTask[] | null = null;
    if (isTauriEnv()) {
      updatedTasks = await invoke<RoadmapTask[] | null>("save_doc_file", {
        rootPath: project.value.root_path,
        relPath: cleanRel,
        content,
      });
    }
    if (updatedTasks) {
      project.value.roadmap = updatedTasks;
    }
    const existing = project.value.docs.find((d) => d.rel_path === cleanRel || d.filename === cleanRel);
    if (existing) {
      existing.content = content;
    } else {
      const filename = cleanRel.split("/").pop() ?? cleanRel;
      const isRoot = cleanRel.toLowerCase() === "readme.md";
      const doc = {
        id: cleanRel,
        filename,
        rel_path: cleanRel,
        title: isRoot ? "README" : filename.replace(/\.md$/i, ""),
        content,
        is_root_readme: isRoot,
      };
      if (isRoot) {
        project.value.docs.unshift(doc);
      } else {
        project.value.docs.push(doc);
      }
      activeDocId.value = doc.id;
    }
    notify(`已保存 ${cleanRel}`);
  } catch (err) {
    notify(`保存文档失败: ${String(err)}`);
    throw err;
  }
}

async function deleteDoc(relPath: string) {
  if (!project.value) return;
  const cleanRel = relPath.replace(/\\/g, "/");
  try {
    if (isTauriEnv()) {
      await invoke("delete_doc_file", { rootPath: project.value.root_path, relPath: cleanRel });
    }
    project.value.docs = project.value.docs.filter((d) => d.rel_path !== cleanRel);
    if (activeDocId.value === cleanRel) {
      activeDocId.value = project.value.docs[0]?.id ?? "";
    }
    notify(`已删除 ${cleanRel}`);
  } catch (err) {
    notify(`删除失败: ${String(err)}`);
  }
}

async function checkUnityLockfile(): Promise<boolean> {
  if (!project.value || !isTauriEnv()) return false;
  const running = await invoke<boolean>("check_unity_lockfile", { rootPath: project.value.root_path });
  project.value.unity_running = running;
  return running;
}

async function patchSo(relPath: string, updates: Record<string, string>) {
  if (!project.value || !isTauriEnv()) return;
  await invoke("patch_so_yaml", { rootPath: project.value.root_path, relPath, updates });
  notify("已安全备份 .bak 并写入局部 YAML 补丁");
}

async function batchPatchSo(patches: Array<{ rel_path: string; updates: Record<string, string> }>) {
  if (!project.value || !isTauriEnv() || !patches.length) return 0;
  const count = await invoke<number>("batch_patch_so_yaml", {
    rootPath: project.value.root_path,
    patches,
  });
  notify(`已整批备份并更新 ${count} 个 .asset 文件`);
  return count;
}

async function cloneSo(srcRelPath: string, newName: string) {
  if (!project.value || !isTauriEnv()) return;
  const created = await invoke<string>("clone_so_asset", {
    rootPath: project.value.root_path,
    srcRelPath,
    newName,
  });
  await refreshProject();
  notify(`已克隆生成 ${created}`);
}

async function batchCreateSo(
  templateRelPath: string,
  items: Array<{ name: string; updates: Record<string, string> }>,
) {
  if (!project.value || !isTauriEnv() || !items.length) return [];
  const created = await invoke<string[]>("batch_create_so_assets", {
    rootPath: project.value.root_path,
    templateRelPath,
    items,
  });
  notify(`已基于模板批量创建 ${created.length} 个 .asset 资产`);
  return created;
}

async function buildUnityAssetRef(targetRelPath: string, fieldRawType = ""): Promise<string | null> {
  if (!project.value || !isTauriEnv() || !targetRelPath) return null;
  return await invoke<string>("build_unity_asset_ref", {
    rootPath: project.value.root_path,
    targetRelPath,
    fieldRawType,
  });
}

async function readAssetThumbnail(relPath: string): Promise<string | null> {
  if (!project.value || !isTauriEnv() || !relPath) return null;
  try {
    return await invoke<string>("read_asset_thumbnail", {
      rootPath: project.value.root_path,
      relPath,
    });
  } catch {
    return null;
  }
}

async function readAssetAudio(relPath: string): Promise<string | null> {
  if (!project.value || !isTauriEnv() || !relPath) return null;
  try {
    return await invoke<string>("read_asset_audio", {
      rootPath: project.value.root_path,
      relPath,
    });
  } catch {
    return null;
  }
}

async function readMaterialVisuals(relPaths: string[]): Promise<Record<string, MaterialVisualMeta>> {
  if (!project.value || !isTauriEnv() || !relPaths.length) return {};
  try {
    return await invoke<Record<string, MaterialVisualMeta>>("read_material_visuals", {
      rootPath: project.value.root_path,
      relPaths,
    });
  } catch {
    return {};
  }
}

async function readTextureImportMeta(relPath: string): Promise<TextureImportMeta | null> {
  if (!project.value || !isTauriEnv() || !relPath) return null;
  try {
    return await invoke<TextureImportMeta>("read_texture_import_meta", {
      rootPath: project.value.root_path,
      relPath,
    });
  } catch {
    return null;
  }
}

async function readModelBinary(relPath: string, maxBytes?: number): Promise<ArrayBuffer> {
  if (!project.value || !isTauriEnv() || !relPath) {
    throw new Error("当前不在桌面运行环境或未打开工程");
  }
  return await invoke<ArrayBuffer>("read_model_binary", {
    rootPath: project.value.root_path,
    relPath,
    maxBytes: maxBytes ?? null,
  });
}

async function revealAsset(relPath: string) {
  if (!project.value || !isTauriEnv()) return;
  await invoke("reveal_in_explorer", { rootPath: project.value.root_path, relPath });
}

async function inspectAssetSemantic(relPath: string): Promise<SemanticInspectResult | null> {
  if (!project.value || !isTauriEnv() || !relPath) return null;
  return await invoke<SemanticInspectResult>("inspect_asset_semantic", {
    rootPath: project.value.root_path,
    relPath,
  });
}

async function diffGitUnityAsset(relPath: string, gitStatus: string): Promise<SemanticDiffResult | null> {
  if (!project.value || !isTauriEnv() || !relPath) return null;
  return await invoke<SemanticDiffResult>("diff_git_unity_asset", {
    rootPath: project.value.root_path,
    relPath,
    gitStatus,
  });
}

async function getSmartMergeStatus(): Promise<SmartMergeStatus | null> {
  if (!project.value || !isTauriEnv()) return null;
  return await invoke<SmartMergeStatus>("get_smart_merge_status", {
    rootPath: project.value.root_path,
  });
}

async function applySmartMergeGitattributes(): Promise<SmartMergeStatus | null> {
  if (!project.value || !isTauriEnv()) return null;
  const res = await invoke<SmartMergeStatus>("apply_smart_merge_gitattributes", {
    rootPath: project.value.root_path,
  });
  notify("已写入 .gitattributes SmartMerge 规则");
  return res;
}

async function analyzeProjectAsmdef(): Promise<AsmdefAnalysisResult | null> {
  if (!project.value || !isTauriEnv()) return null;
  return await invoke<AsmdefAnalysisResult>("analyze_project_asmdef", {
    rootPath: project.value.root_path,
  });
}

async function cliDetectUnityEnv(projectRoot?: string, forceFull = false): Promise<UnityCliEnvReport | null> {
  if (!isTauriEnv()) return null;
  return await invoke<UnityCliEnvReport>("cli_detect_unity_env", {
    projectRoot: projectRoot ?? project.value?.root_path ?? null,
    forceFull,
  });
}

async function cliListLiveCommands(projectRoot?: string): Promise<UnityLiveCommandCatalog | null> {
  const target = projectRoot ?? project.value?.root_path;
  if (!isTauriEnv() || !target) return null;
  return await invoke<UnityLiveCommandCatalog>("cli_list_live_commands", { projectRoot: target });
}

async function cliExecLiveCommand(
  commandName: string,
  params: Array<{ name: string; value: string }> = [],
  projectRoot?: string,
): Promise<UnityCliExecResult | null> {
  const target = projectRoot ?? project.value?.root_path;
  if (!isTauriEnv() || !target) return null;
  return await invoke<UnityCliExecResult>("cli_exec_live_command", {
    projectRoot: target,
    commandName,
    params,
  });
}

async function cliOpenUnityProject(projectRoot?: string): Promise<UnityCliExecResult | null> {
  const target = projectRoot ?? project.value?.root_path;
  if (!isTauriEnv() || !target) return null;
  return await invoke<UnityCliExecResult>("cli_open_unity_project", { projectRoot: target });
}

async function cliCloseUnityProject(projectRoot?: string): Promise<UnityCliExecResult | null> {
  const target = projectRoot ?? project.value?.root_path;
  if (!isTauriEnv() || !target) return null;
  return await invoke<UnityCliExecResult>("cli_close_unity_project", { projectRoot: target });
}

async function cliManagePipelinePkg(upgrade: boolean, projectRoot?: string): Promise<UnityCliExecResult | null> {
  const target = projectRoot ?? project.value?.root_path;
  if (!isTauriEnv() || !target) return null;
  return await invoke<UnityCliExecResult>("cli_manage_pipeline_pkg", {
    projectRoot: target,
    upgrade,
  });
}

async function cliRecompileUnity(projectRoot?: string): Promise<UnityCliExecResult | null> {
  const target = projectRoot ?? project.value?.root_path;
  if (!isTauriEnv() || !target) return null;
  return await invoke<UnityCliExecResult>("cli_recompile_unity", { projectRoot: target });
}

async function cliRunUnityTests(
  mode: "EditMode" | "PlayMode",
  liveConnected: boolean,
  projectRoot?: string,
): Promise<UnityCliExecResult | null> {
  const target = projectRoot ?? project.value?.root_path;
  if (!isTauriEnv() || !target) return null;
  return await invoke<UnityCliExecResult>("cli_run_unity_tests", {
    projectRoot: target,
    mode,
    liveConnected,
  });
}

async function readLocalImageDataUrl(imagePath: string, projectRoot?: string): Promise<string | null> {
  const target = projectRoot ?? project.value?.root_path;
  if (!isTauriEnv() || !target || !imagePath) return null;
  try {
    return await invoke<string>("read_local_image_data_url", {
      projectRoot: target,
      imagePath,
    });
  } catch {
    return null;
  }
}

function attachAssetToAi(relPath: string) {
  if (!relPath) return;
  if (!aiContextTargets.value.includes(relPath)) {
    aiContextTargets.value = [...aiContextTargets.value, relPath];
  }
  activeView.value = "ai";
  notify(`已挂载语义上下文：${relPath.split("/").pop()}`);
}

function openInspector(kind: "asset" | "so" | "doc", target: string) {
  if (kind === "doc") {
    navigateToRef("doc", target);
    return;
  }
  inspectorState.value = { open: true, kind, target };
}

function navigateToRef(kind: string, target: string) {
  if (!project.value || !target) return;
  inspectorState.value.open = false;
  if (kind === "doc") {
    const doc = project.value.docs.find((d) => d.rel_path === target || d.id === target || d.filename === target);
    if (doc) activeDocId.value = doc.id;
    activeView.value = "docs";
    return;
  }
  if (kind === "so") {
    for (let si = 0; si < project.value.so_schemas.length; si++) {
      const ri = project.value.so_schemas[si].instances.findIndex((i) => i.id === target);
      if (ri >= 0) {
        selectedSoSchemaIdx.value = si;
        selectedSoInstanceIdx.value = ri;
        activeView.value = "so";
        return;
      }
    }
    return;
  }
  if (target.toLowerCase().endsWith(".unity")) {
    const sc = project.value.scenes.find((s) => s.rel_path === target || s.name === target);
    if (sc) {
      selectedScenePath.value = sc.rel_path;
      activeView.value = "scenes";
      return;
    }
  }
  const asset = project.value.assets.find((a) => a.rel_path === target || a.name === target);
  if (asset) {
    selectedAssetPath.value = asset.rel_path;
    activeView.value = "assets";
  }
}

export function useWorkbench() {
  const issueCount = computed(() =>
    project.value ? project.value.assets.filter((a) => a.status !== "ok").length : 0,
  );
  const focusTaskCount = computed(() =>
    project.value
      ? project.value.roadmap.filter((t) => !t.done && (t.status === "doing" || t.status === "review")).length
      : 0,
  );

  return {
    isDark,
    toggleDark,
    activeView,
    project,
    loading,
    scanProgress,
    errorMsg,
    toastMsg,
    recentProjects,
    apiConfig,
    inspectorState,
    selectedAssetPath,
    selectedScenePath,
    selectedSoSchemaIdx,
    selectedSoInstanceIdx,
    activeDocId,
    aiContextTargets,
    issueCount,
    focusTaskCount,
    isTauriEnv,
    notify,
    loadRecentProjects,
    removeRecentProject,
    closeProject,
    openProjectPath,
    pickAndOpenProject,
    createSampleUnityProject,
    refreshProject,
    saveRoadmap,
    saveDoc,
    deleteDoc,
    checkUnityLockfile,
    patchSo,
    batchPatchSo,
    cloneSo,
    batchCreateSo,
    buildUnityAssetRef,
    readAssetThumbnail,
    readAssetAudio,
    readMaterialVisuals,
    readTextureImportMeta,
    readModelBinary,
    revealAsset,
    inspectAssetSemantic,
    diffGitUnityAsset,
    getSmartMergeStatus,
    applySmartMergeGitattributes,
    analyzeProjectAsmdef,
    cliDetectUnityEnv,
    cliListLiveCommands,
    cliExecLiveCommand,
    cliOpenUnityProject,
    cliCloseUnityProject,
    cliManagePipelinePkg,
    cliRecompileUnity,
    cliRunUnityTests,
    readLocalImageDataUrl,
    attachAssetToAi,
    openInspector,
    navigateToRef,
  };
}
