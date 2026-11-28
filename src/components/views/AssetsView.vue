<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import type { EChartsOption } from "echarts";
import {
  AlertTriangleIcon,
  CheckSquareIcon,
  CrosshairIcon,
  FileCode2Icon,
  FolderOpenIcon,
  LayoutGridIcon,
  ListIcon,
  PauseIcon,
  PlayIcon,
  SparklesIcon,
} from "@lucide/vue";
import AsmdefPanel from "@/components/AsmdefPanel.vue";
import AssetBrowserItem from "@/components/assets/AssetBrowserItem.vue";
import AssetFineTunePanel from "@/components/assets/AssetFineTunePanel.vue";
import ModelViewportPreview from "@/components/assets/ModelViewportPreview.vue";
import EChartBox from "@/components/EChartBox.vue";
import ExpandPreviewDialog from "@/components/ExpandPreviewDialog.vue";
import FolderTreeNode, { type FolderNode } from "@/components/FolderTreeNode.vue";
import KnowledgeBacklinksBar from "@/components/KnowledgeBacklinksBar.vue";
import SemanticInspectPanel from "@/components/SemanticInspectPanel.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useLiveControlStore } from "@/composables/useLiveControlStore";
import {
  isSupportedPreviewAudio,
  isSupportedPreviewImage,
  useVisualAssetCache,
} from "@/composables/useVisualAssetCache";
import { useWorkbench } from "@/composables/useWorkbench";
import { getAssetTypeDotClass } from "@/lib/assetTheme";
import { isSupportedPreviewModel } from "@/lib/modelPreviewHelper";
import { isCoreProjectAsset } from "@/lib/projectPaths";
import type { SemanticInspectResult, UnityAsset } from "@/types/unity";

const {
  project,
  isDark,
  selectedAssetPath,
  revealAsset,
  attachAssetToAi,
  inspectAssetSemantic,
  cliDetectUnityEnv,
  cliExecLiveCommand,
  notify,
} = useWorkbench();

const { envReport } = useLiveControlStore();

const {
  thumbUrls,
  imageDims,
  materialVisuals,
  playingAudioKey,
  keyOf,
  ensureThumbnail,
  recordImageDims,
  ensureMaterials,
  toggleAudioPreview,
  stopAudio,
  invalidatePaths,
} = useVisualAssetCache();

const query = ref("");
const filterType = ref("all");
const scopeFilter = ref<"all" | "core" | "git">("all");
const onlyIssues = ref(false);
const viewMode = ref<"grid" | "list">("grid");
const rightTab = ref("tune");
const renderLimit = ref(120);
const selectedFolder = ref("Assets");
const includeSubfolders = ref(true);
const expandedFolders = ref<Set<string>>(new Set(["Assets"]));
const checkedPaths = ref<Set<string>>(new Set());
const locatingUnity = ref(false);
const yamlExpandOpen = ref(false);
const modelExpandOpen = ref(false);
const yamlExpandMode = ref<"raw" | "semantic">("semantic");
const yamlSemanticData = ref<SemanticInspectResult | null>(null);

async function openYamlExpand() {
  yamlExpandOpen.value = true;
  const a = selectedAsset.value;
  if (!a) return;
  if (yamlSemanticData.value?.rel_path === a.rel_path) return;
  yamlSemanticData.value = null;
  try {
    yamlSemanticData.value = await inspectAssetSemantic(a.rel_path);
  } catch {
    yamlSemanticData.value = null;
  }
}

onBeforeUnmount(() => {
  stopAudio();
});

watch([query, filterType, scopeFilter, onlyIssues, selectedFolder, includeSubfolders], () => {
  renderLimit.value = 120;
});

const gitStatusByPath = computed(() => {
  const map = new Map<string, string>();
  for (const ch of project.value?.git_changes ?? []) {
    map.set(ch.path.replace(/\\/g, "/"), ch.status);
  }
  return map;
});

const guidToRelPath = computed(() => {
  const map = new Map<string, string>();
  for (const a of project.value?.assets ?? []) {
    if (a.guid) map.set(a.guid, a.rel_path);
  }
  return map;
});

const coreAssetCount = computed(() =>
  (project.value?.assets ?? []).filter((a) => isCoreProjectAsset(a.rel_path)).length,
);

const gitAssetCount = computed(() => {
  const gitMap = gitStatusByPath.value;
  if (!gitMap.size) return 0;
  return (project.value?.assets ?? []).filter((a) => gitMap.has(a.rel_path)).length;
});

const issueAssetCount = computed(() =>
  (project.value?.assets ?? []).filter((a) => a.status !== "ok").length,
);

// Build rich visual summary pills for Prefabs, Scenes, SOs, Scripts in O(N) once per scan
const summaryTagsMap = computed(() => {
  const out = new Map<string, string[]>();
  const p = project.value;
  if (!p) return out;

  const sceneByPath = new Map(p.scenes.map((s) => [s.rel_path, s]));
  const soByPath = new Map<string, { schemaName: string; fieldHint: string }>();
  for (const sc of p.so_schemas) {
    for (const inst of sc.instances) {
      let fieldHint = "";
      for (const f of sc.fields) {
        const val = inst.values[f.key];
        if (val && !val.includes("guid:") && val !== "0") {
          fieldHint = `${f.label}: ${val.slice(0, 12)}`;
          break;
        }
      }
      soByPath.set(inst.rel_path, { schemaName: sc.name, fieldHint });
    }
  }

  for (const a of p.assets) {
    const tags: string[] = [];
    if (a.asset_type === "Prefab") {
      const scripts = a.deps
        .filter((d) => d.toLowerCase().endsWith(".cs"))
        .map((d) => d.split("/").pop()?.replace(/\.cs$/i, "") ?? "")
        .filter(Boolean);
      if (scripts.length) {
        tags.push(scripts.length > 1 ? `脚本:${scripts[0]}+${scripts.length - 1}` : `脚本:${scripts[0]}`);
      }
      const matCnt = a.deps.filter((d) => d.toLowerCase().endsWith(".mat")).length;
      const texCnt = a.deps.filter((d) => /\.(png|jpg|jpeg|tga|psd|webp)$/i.test(d)).length;
      if (matCnt || texCnt) {
        const parts: string[] = [];
        if (matCnt) parts.push(`${matCnt}材质`);
        if (texCnt) parts.push(`${texCnt}贴图`);
        tags.push(parts.join("·"));
      }
    } else if (a.asset_type === "Scene") {
      const sc = sceneByPath.get(a.rel_path);
      if (sc) {
        tags.push(`${sc.game_object_count}物体`);
        if (sc.build_enabled && sc.build_index !== null) tags.push(`Build #${sc.build_index}`);
        else if (sc.placed_prefabs.length) tags.push(`含${sc.placed_prefabs[0].name}`);
      }
    } else if (a.asset_type === "ScriptableObject") {
      const so = soByPath.get(a.rel_path);
      if (so) {
        tags.push(so.schemaName);
        if (so.fieldHint) tags.push(so.fieldHint);
      } else if (a.deps.length) {
        tags.push(`依赖×${a.deps.length}`);
      }
    } else if (a.asset_type === "Script") {
      if (a.refs.length) tags.push(`挂载×${a.refs.length}`);
    }
    if (tags.length) out.set(a.rel_path, tags);
  }
  return out;
});

const folderTree = computed<FolderNode>(() => {
  const root: FolderNode = { name: "Assets", path: "Assets", count: 0, totalBytes: 0, children: [] };
  if (!project.value) return root;

  const nodeMap = new Map<string, FolderNode>([["Assets", root]]);

  for (const asset of project.value.assets) {
    if (scopeFilter.value === "core" && !isCoreProjectAsset(asset.rel_path)) continue;
    if (scopeFilter.value === "git" && !gitStatusByPath.value.has(asset.rel_path)) continue;
    if (onlyIssues.value && asset.status === "ok") continue;

    const parts = asset.rel_path.split("/");
    if (parts.length < 2) continue;
    root.count += 1;
    root.totalBytes += asset.size_bytes;

    let currentPath = parts[0];
    let parent = nodeMap.get(currentPath);
    if (!parent) {
      parent = { name: currentPath, path: currentPath, count: 1, totalBytes: asset.size_bytes, children: [] };
      nodeMap.set(currentPath, parent);
    }

    for (let i = 1; i < parts.length - 1; i++) {
      currentPath = `${currentPath}/${parts[i]}`;
      let child = nodeMap.get(currentPath);
      if (!child) {
        child = { name: parts[i], path: currentPath, count: 0, totalBytes: 0, children: [] };
        nodeMap.set(currentPath, child);
        parent.children.push(child);
      }
      child.count += 1;
      child.totalBytes += asset.size_bytes;
      parent = child;
    }
  }

  const sortTree = (node: FolderNode) => {
    node.children.sort((a, b) => a.name.localeCompare(b.name));
    node.children.forEach(sortTree);
  };
  sortTree(root);
  return root;
});

function toggleFolder(path: string) {
  const next = new Set(expandedFolders.value);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  expandedFolders.value = next;
}

function selectFolder(path: string) {
  selectedFolder.value = path;
  const next = new Set(expandedFolders.value);
  next.add(path);
  expandedFolders.value = next;
}

const filteredAssets = computed(() => {
  if (!project.value) return [];
  const q = query.value.trim().toLowerCase();
  const dir = selectedFolder.value;
  const gitMap = gitStatusByPath.value;
  return project.value.assets.filter((a) => {
    if (scopeFilter.value === "core" && !isCoreProjectAsset(a.rel_path)) return false;
    if (scopeFilter.value === "git" && !gitMap.has(a.rel_path)) return false;
    if (onlyIssues.value && a.status === "ok") return false;
    const lastSlash = a.rel_path.lastIndexOf("/");
    const parentDir = lastSlash >= 0 ? a.rel_path.slice(0, lastSlash) : "";
    const folderOk = includeSubfolders.value
      ? a.rel_path === dir || a.rel_path.startsWith(`${dir}/`)
      : parentDir === dir;
    const typeOk =
      filterType.value === "all" ||
      (filterType.value === "issue" ? a.status !== "ok" : a.asset_type === filterType.value);
    const qOk =
      !q ||
      a.name.toLowerCase().includes(q) ||
      a.rel_path.toLowerCase().includes(q) ||
      a.guid.toLowerCase().includes(q);
    return folderOk && typeOk && qOk;
  });
});

const visibleAssets = computed(() => filteredAssets.value.slice(0, renderLimit.value));

const filteredTexturesCount = computed(
  () => filteredAssets.value.filter((a) => a.asset_type === "Texture").length,
);

const checkedTexturePaths = computed(() => {
  const assetMap = new Map((project.value?.assets ?? []).map((a) => [a.rel_path, a]));
  return Array.from(checkedPaths.value).filter((p) => assetMap.get(p)?.asset_type === "Texture");
});

function toggleCheckAsset(relPath: string) {
  const next = new Set(checkedPaths.value);
  if (next.has(relPath)) next.delete(relPath);
  else next.add(relPath);
  checkedPaths.value = next;
}

function selectAllFilteredTextures() {
  const texs = filteredAssets.value.filter((a) => a.asset_type === "Texture").map((a) => a.rel_path);
  if (!texs.length) {
    notify("当前筛选列表内没有贴图资源");
    return;
  }
  checkedPaths.value = new Set(texs);
  rightTab.value = "tune";
  notify(`已全选当前范围 ${texs.length} 张贴图，可在右侧「精细微调」统一规范`);
}

function clearChecked() {
  checkedPaths.value = new Set();
}

watch(
  visibleAssets,
  (list) => {
    const mats = list.filter((a) => a.asset_type === "Material").map((a) => a.rel_path);
    if (mats.length) {
      void ensureMaterials(mats, guidToRelPath.value);
    }
  },
  { immediate: true },
);

const selectedAsset = computed(() => {
  if (!project.value) return null;
  return (
    project.value.assets.find((a) => a.rel_path === selectedAssetPath.value) ??
    filteredAssets.value[0] ??
    null
  );
});

watch(
  selectedAsset,
  (asset) => {
    if (!asset) return;
    if (asset.asset_type === "Texture") ensureThumbnail(asset.rel_path);
    else if (asset.asset_type === "Material") void ensureMaterials([asset.rel_path], guidToRelPath.value);
  },
  { immediate: true },
);

const selectedThumbUrl = computed(() => {
  const a = selectedAsset.value;
  if (!a) return null;
  return thumbUrls.value[keyOf(a.rel_path)] ?? null;
});

const selectedDims = computed(() => {
  const a = selectedAsset.value;
  if (!a) return undefined;
  return imageDims.value[keyOf(a.rel_path)];
});

const selectedMatVisual = computed(() => {
  const a = selectedAsset.value;
  if (!a || a.asset_type !== "Material") return undefined;
  return materialVisuals.value[keyOf(a.rel_path)];
});

const selectedMatMainTexPath = computed(() => {
  const guid = selectedMatVisual.value?.main_tex_guid;
  return guid ? guidToRelPath.value.get(guid) ?? null : null;
});

const selectedMatBaseThumb = computed(() => {
  const tex = selectedMatMainTexPath.value;
  return tex ? thumbUrls.value[keyOf(tex)] ?? null : null;
});

function matBaseThumbFor(asset: UnityAsset): string | null {
  if (asset.asset_type !== "Material") return null;
  const mv = materialVisuals.value[keyOf(asset.rel_path)];
  const texPath = mv?.main_tex_guid ? guidToRelPath.value.get(mv.main_tex_guid) : null;
  return texPath ? thumbUrls.value[keyOf(texPath)] ?? null : null;
}

function handleItemVisible(asset: UnityAsset) {
  if (asset.asset_type === "Texture") {
    ensureThumbnail(asset.rel_path);
  }
}

async function locateAssetInUnity(relPath: string) {
  if (!project.value || locatingUnity.value) return;
  locatingUnity.value = true;
  try {
    if (!envReport.value?.can_execute_live_commands) {
      envReport.value = await cliDetectUnityEnv(project.value.root_path, false);
    }
    if (!envReport.value?.can_execute_live_commands) {
      notify(envReport.value?.blocking_reason || "请先启动 Unity 编辑器并保持 Pipeline 就绪");
      return;
    }
    const res = await cliExecLiveCommand(
      "gameobject set_selection",
      [{ name: "paths", value: JSON.stringify([relPath]) }],
      project.value.root_path,
    );
    if (res?.success) {
      await cliExecLiveCommand("editor focus", [], project.value.root_path);
      notify(`已在 Unity Project 中高亮选中：${relPath.split("/").pop()}`);
    } else {
      notify(`定位失败：${res?.errors?.[0] || "Pipeline >= 1.0 支持资产路径高亮"}`);
    }
  } finally {
    locatingUnity.value = false;
  }
}

const depGraphOption = computed<EChartsOption>(() => {
  const a = selectedAsset.value;
  const dark = isDark.value;
  if (!a) return {};
  const nodeMap = new Map<string, { name: string; value: string; symbolSize: number; itemStyle: { color: string } }>();
  const links: Array<{ source: string; target: string }> = [];

  const shortName = (p: string) => p.split("/").pop() ?? p;
  nodeMap.set(a.rel_path, {
    name: shortName(a.rel_path),
    value: a.rel_path,
    symbolSize: 40,
    itemStyle: { color: a.status === "ok" ? "#8b5cf6" : "#f43f5e" },
  });

  for (const r of a.refs.slice(0, 12)) {
    nodeMap.set(r, { name: shortName(r), value: r, symbolSize: 26, itemStyle: { color: "#10b981" } });
    links.push({ source: shortName(r), target: shortName(a.rel_path) });
  }
  for (const d of a.deps.slice(0, 12)) {
    nodeMap.set(d, { name: shortName(d), value: d, symbolSize: 26, itemStyle: { color: "#f59e0b" } });
    links.push({ source: shortName(a.rel_path), target: shortName(d) });
  }

  return {
    tooltip: {},
    series: [
      {
        type: "graph",
        layout: "force",
        roam: true,
        draggable: true,
        force: { repulsion: 380, edgeLength: 110 },
        edgeSymbol: ["none", "arrow"],
        edgeSymbolSize: [4, 8],
        label: { show: true, position: "bottom", color: dark ? "#e4e4e7" : "#18181b", fontSize: 11 },
        data: Array.from(nodeMap.values()),
        links,
      },
    ],
  };
});

const treemapOption = computed<EChartsOption>(() => {
  const dark = isDark.value;
  const top = [...filteredAssets.value].sort((a, b) => b.size_bytes - a.size_bytes).slice(0, 14);
  const palette = dark
    ? ["#6366f1", "#4f46e5", "#52525b", "#3f3f46", "#27272a"]
    : ["#18181b", "#4f46e5", "#52525b", "#71717a", "#a1a1aa"];
  return {
    tooltip: { formatter: "{b}: {c} KB" },
    series: [
      {
        type: "treemap",
        roam: false,
        breadcrumb: { show: false },
        itemStyle: { borderColor: dark ? "#141519" : "#ffffff", borderWidth: 2, gapWidth: 2 },
        data: top.map((a, idx) => ({
          name: a.name,
          value: Math.max(1, Math.round(a.size_bytes / 1024)),
          itemStyle: { color: palette[idx % palette.length] },
        })),
      },
    ],
  };
});

function handleGraphClick(params: unknown) {
  const p = params as { data?: { value?: string } };
  if (p?.data?.value) {
    selectedAssetPath.value = p.data.value;
  }
}

function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}
</script>

<template>
  <div v-if="!project" class="flex h-full items-center justify-center text-sm text-muted-foreground">
    请先打开一个本地 Unity 工程目录。
  </div>

  <div v-else class="flex h-full min-h-0 flex-col gap-3 overflow-hidden">
    <!-- 顶部分层过滤（核心资产 / Git / 孤儿告警）与双视图切换 -->
    <Card size="sm" class="shrink-0 rounded-2xl shadow-none ring-border/75">
      <CardContent class="flex flex-col gap-2.5">
        <div class="flex flex-wrap items-center justify-between gap-2.5">
          <div class="flex min-w-0 flex-1 flex-wrap items-center gap-2">
            <Input v-model="query" placeholder="搜索文件名、相对路径或 GUID..." class="h-8 max-w-xs text-xs" />

            <div class="flex flex-wrap items-center gap-1 rounded-xl border border-border/70 bg-muted/40 p-0.5">
              <Button
                size="xs"
                :variant="scopeFilter === 'all' ? 'secondary' : 'ghost'"
                class="h-6 px-2 text-[11px]"
                @click="scopeFilter = 'all'"
              >
                全部 ({{ project.assets.length }})
              </Button>
              <Button
                size="xs"
                :variant="scopeFilter === 'core' ? 'secondary' : 'ghost'"
                class="h-6 px-2 text-[11px]"
                title="自动过滤 Plugins / Synty / Invector / ThirdParty 等第三方库"
                @click="scopeFilter = 'core'; selectedFolder = 'Assets'; selectedAssetPath = ''"
              >
                仅项目核心 ({{ coreAssetCount }})
              </Button>
              <Button
                size="xs"
                :variant="scopeFilter === 'git' ? 'secondary' : 'ghost'"
                class="h-6 px-2 text-[11px]"
                :disabled="!gitAssetCount"
                @click="scopeFilter = 'git'; selectedFolder = 'Assets'; selectedAssetPath = ''"
              >
                Git / AI 变动 ({{ gitAssetCount }})
              </Button>
            </div>

            <Button
              size="xs"
              :variant="onlyIssues ? 'destructive' : 'outline'"
              class="h-7 gap-1 px-2.5 text-[11px]"
              @click="onlyIssues = !onlyIssues"
            >
              <AlertTriangleIcon class="size-3.5" />
              <span>孤儿 / 告警 ({{ issueAssetCount }})</span>
            </Button>
          </div>

          <div class="flex shrink-0 items-center gap-2">
            <div class="flex items-center gap-0.5 rounded-xl border border-border/70 bg-muted/40 p-0.5">
              <Button
                size="xs"
                :variant="viewMode === 'grid' ? 'default' : 'ghost'"
                class="h-7 gap-1 px-2.5 text-xs"
                @click="viewMode = 'grid'"
              >
                <LayoutGridIcon class="size-3.5" />
                <span>图库网格</span>
              </Button>
              <Button
                size="xs"
                :variant="viewMode === 'list' ? 'default' : 'ghost'"
                class="h-7 gap-1 px-2.5 text-xs"
                @click="viewMode = 'list'"
              >
                <ListIcon class="size-3.5" />
                <span>紧凑清单</span>
              </Button>
            </div>
            <Badge variant="secondary">{{ filteredAssets.length }} / {{ project.assets.length }}</Badge>
          </div>
        </div>

        <Tabs v-model="filterType">
          <TabsList class="h-auto! min-h-8 w-full flex-wrap justify-start gap-1 rounded-2xl! p-1">
            <TabsTrigger value="all" class="h-7! flex-none! px-2.5 text-xs">全部</TabsTrigger>
            <TabsTrigger value="Prefab" class="h-7! flex-none! gap-1.5 px-2.5 text-xs">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass('Prefab')" />
              <span>Prefab</span>
            </TabsTrigger>
            <TabsTrigger value="Model" class="h-7! flex-none! gap-1.5 px-2.5 text-xs">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass('Model')" />
              <span>模型</span>
            </TabsTrigger>
            <TabsTrigger value="Animation" class="h-7! flex-none! gap-1.5 px-2.5 text-xs">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass('Animation')" />
              <span>动画</span>
            </TabsTrigger>
            <TabsTrigger value="Material" class="h-7! flex-none! gap-1.5 px-2.5 text-xs">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass('Material')" />
              <span>材质</span>
            </TabsTrigger>
            <TabsTrigger value="Texture" class="h-7! flex-none! gap-1.5 px-2.5 text-xs">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass('Texture')" />
              <span>贴图</span>
            </TabsTrigger>
            <TabsTrigger value="Script" class="h-7! flex-none! gap-1.5 px-2.5 text-xs">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass('Script')" />
              <span>脚本</span>
            </TabsTrigger>
            <TabsTrigger value="ScriptableObject" class="h-7! flex-none! gap-1.5 px-2.5 text-xs">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass('ScriptableObject')" />
              <span>SO</span>
            </TabsTrigger>
            <TabsTrigger value="Audio" class="h-7! flex-none! gap-1.5 px-2.5 text-xs">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass('Audio')" />
              <span>音频</span>
            </TabsTrigger>
            <TabsTrigger value="issue" class="h-7! flex-none! gap-1.5 px-2.5 text-xs">
              <span class="size-1.5 rounded-full bg-rose-500" />
              <span>异常/孤儿</span>
            </TabsTrigger>
          </TabsList>
        </Tabs>
      </CardContent>
    </Card>

    <!-- 三栏浏览器：左目录树 · 中视觉图库 / 紧凑清单 · 右实时预览与精细微调 -->
    <div
      class="grid min-h-0 flex-1 grid-cols-1 gap-4 overflow-hidden"
      :class="
        viewMode === 'grid'
          ? 'lg:grid-cols-[210px_minmax(440px,1.15fr)_1fr]'
          : 'lg:grid-cols-[210px_380px_1fr]'
      "
    >
      <!-- 左栏：工程文件夹树 -->
      <Card size="sm" class="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
        <CardHeader class="shrink-0">
          <CardTitle>工程目录</CardTitle>
          <CardDescription class="truncate font-mono text-[11px]">{{ selectedFolder }}</CardDescription>
          <CardAction>
            <Button
              variant="ghost"
              size="icon-xs"
              title="在资源管理器中打开该目录"
              @click="revealAsset(selectedFolder)"
            >
              <FolderOpenIcon class="size-3.5" />
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent class="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden">
          <div class="flex shrink-0 items-center justify-between px-1 text-[11px] text-muted-foreground">
            <span>子目录展示</span>
            <Button
              variant="secondary"
              size="xs"
              class="h-5 px-2 text-[10px]"
              @click="includeSubfolders = !includeSubfolders"
            >
              {{ includeSubfolders ? "含子目录" : "仅当前层" }}
            </Button>
          </div>
          <div class="min-h-0 flex-1 overflow-y-auto pr-1">
            <FolderTreeNode
              :node="folderTree"
              :selected-path="selectedFolder"
              :expanded-paths="expandedFolders"
              :depth="0"
              @select="selectFolder"
              @toggle="toggleFolder"
            />
          </div>
        </CardContent>
      </Card>

      <!-- 中栏：图库网格 / 紧凑清单双视图 + 批量选贴图工具条 -->
      <Card size="sm" class="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
        <CardContent class="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden">
          <div
            v-if="filteredTexturesCount > 0 || checkedPaths.size > 0"
            class="flex shrink-0 flex-wrap items-center justify-between gap-2 rounded-xl border border-border/60 bg-muted/30 px-2.5 py-1.5 text-[11px]"
          >
            <div class="flex items-center gap-1.5">
              <CheckSquareIcon class="size-3.5 text-primary" />
              <span v-if="checkedPaths.size">
                已勾选 <strong>{{ checkedPaths.size }}</strong> 项（其中贴图 {{ checkedTexturePaths.length }} 张）
              </span>
              <span v-else class="text-muted-foreground">
                当前包含 {{ filteredTexturesCount }} 张贴图，可勾选统一导入规格
              </span>
            </div>
            <div class="flex items-center gap-1">
              <Button
                v-if="filteredTexturesCount > 0"
                variant="outline"
                size="xs"
                class="h-6 px-2 text-[10px]"
                @click="selectAllFilteredTextures"
              >
                全选当前贴图
              </Button>
              <Button
                v-if="checkedTexturePaths.length > 0"
                size="xs"
                class="h-6 px-2 text-[10px]"
                @click="rightTab = 'tune'"
              >
                去统一规格
              </Button>
              <Button
                v-if="checkedPaths.size > 0"
                variant="ghost"
                size="xs"
                class="h-6 px-2 text-[10px]"
                @click="clearChecked"
              >
                清空
              </Button>
            </div>
          </div>

          <div class="min-h-0 flex-1 overflow-y-auto pr-1">
            <div
              :class="
                viewMode === 'grid'
                  ? 'grid grid-cols-2 gap-2.5 xl:grid-cols-3'
                  : 'space-y-1.5'
              "
            >
              <AssetBrowserItem
                v-for="a in visibleAssets"
                :key="a.guid"
                :asset="a"
                :mode="viewMode"
                :selected="selectedAsset?.rel_path === a.rel_path"
                :checked="checkedPaths.has(a.rel_path)"
                :has-selection="checkedPaths.size > 0"
                :git-status="gitStatusByPath.get(a.rel_path)"
                :thumb-url="thumbUrls[keyOf(a.rel_path)]"
                :image-dim="imageDims[keyOf(a.rel_path)]"
                :mat-visual="materialVisuals[keyOf(a.rel_path)]"
                :mat-base-thumb-url="matBaseThumbFor(a)"
                :summary-tags="summaryTagsMap.get(a.rel_path)"
                :is-supported-image="isSupportedPreviewImage(a.rel_path)"
                :is-supported-audio="isSupportedPreviewAudio(a.rel_path)"
                :is-playing-audio="playingAudioKey === keyOf(a.rel_path)"
                @select="selectedAssetPath = a.rel_path"
                @toggle-check="toggleCheckAsset(a.rel_path)"
                @visible="handleItemVisible(a)"
                @toggle-audio="toggleAudioPreview(a.rel_path)"
                @img-load="recordImageDims(a.rel_path, $event.w, $event.h)"
              />
            </div>

            <p v-if="!visibleAssets.length" class="py-12 text-center text-xs text-muted-foreground">
              当前目录与筛选条件下暂无资产
            </p>

            <Button
              v-if="filteredAssets.length > visibleAssets.length"
              variant="ghost"
              size="sm"
              class="mt-2 w-full text-xs text-muted-foreground"
              @click="renderLimit += 120"
            >
              加载更多（剩余 {{ filteredAssets.length - visibleAssets.length }} 项）
            </Button>
          </div>
        </CardContent>
      </Card>

      <!-- 右栏：实时视觉预览 + 精细微调 / 依赖图谱 / 语义树 / Treemap / 体检（占满 100% 高度） -->
      <div class="flex h-full min-h-0 flex-col overflow-hidden">
        <Card size="sm" class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
          <CardHeader class="shrink-0">
            <CardTitle class="truncate">{{ selectedAsset ? selectedAsset.name : "未选择资产" }}</CardTitle>
            <CardDescription class="truncate font-mono text-[11px]">
              {{ selectedAsset ? `${selectedAsset.rel_path} · ${selectedAsset.guid}` : "-" }}
            </CardDescription>
            <CardAction class="flex items-center gap-1.5">
              <Button
                v-if="selectedAsset"
                variant="secondary"
                size="xs"
                class="gap-1"
                :disabled="locatingUnity"
                @click="locateAssetInUnity(selectedAsset.rel_path)"
              >
                <CrosshairIcon class="size-3.5" />
                <span>Unity 定位</span>
              </Button>
              <Button
                v-if="selectedAsset"
                variant="outline"
                size="xs"
                class="gap-1"
                @click="attachAssetToAi(selectedAsset.rel_path)"
              >
                <SparklesIcon class="size-3.5" />
                <span>带入 AI</span>
              </Button>
              <Button
                v-if="selectedAsset"
                variant="outline"
                size="xs"
                @click="revealAsset(selectedAsset.rel_path)"
              >
                <FolderOpenIcon class="size-3.5" />
                <span>目录</span>
              </Button>
              <Button
                v-if="selectedAsset?.yaml_preview"
                variant="ghost"
                size="icon-xs"
                title="弹窗查看文件 YAML / 语义清洗源码"
                @click="openYamlExpand"
              >
                <FileCode2Icon class="size-3.5" />
              </Button>
            </CardAction>
          </CardHeader>

          <CardContent class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-hidden">
            <!-- 3D 模型实时交互视口 -->
            <ModelViewportPreview
              v-if="selectedAsset && selectedAsset.asset_type === 'Model' && isSupportedPreviewModel(selectedAsset.rel_path)"
              :rel-path="selectedAsset.rel_path"
              :size-bytes="selectedAsset.size_bytes"
              :dark="isDark"
              @expand="modelExpandOpen = true"
            />

            <!-- 视觉资产实时预览头部条（贴图/材质/音频） -->
            <div
              v-else-if="
                selectedAsset &&
                ((selectedAsset.asset_type === 'Texture' && selectedThumbUrl) ||
                  selectedAsset.asset_type === 'Material' ||
                  (selectedAsset.asset_type === 'Audio' && isSupportedPreviewAudio(selectedAsset.rel_path)))
              "
              class="flex shrink-0 items-center gap-3 rounded-2xl border border-border/70 bg-muted/25 p-2.5 text-xs"
            >
              <template v-if="selectedAsset.asset_type === 'Texture' && selectedThumbUrl">
                <div class="detail-checkerboard flex size-20 shrink-0 items-center justify-center overflow-hidden rounded-xl border border-border/60 p-1">
                  <img
                    :src="selectedThumbUrl"
                    :alt="selectedAsset.name"
                    class="max-h-full max-w-full object-contain"
                    @load="
                      (ev) => {
                        const img = ev.target as HTMLImageElement;
                        if (img?.naturalWidth && selectedAsset) recordImageDims(selectedAsset.rel_path, img.naturalWidth, img.naturalHeight);
                      }
                    "
                  />
                </div>
                <div class="min-w-0 space-y-1">
                  <div class="flex flex-wrap items-center gap-1.5">
                    <Badge v-if="selectedDims" variant="secondary" class="font-mono text-[11px]">
                      {{ selectedDims.w }} × {{ selectedDims.h }} px
                    </Badge>
                    <Badge variant="outline" class="font-mono text-[11px]">
                      {{ formatSize(selectedAsset.size_bytes) }}
                    </Badge>
                    <Badge
                      v-if="selectedDims && Math.max(selectedDims.w, selectedDims.h) >= 2048"
                      variant="outline"
                      class="border-amber-500/40 bg-amber-500/10 text-[10px] text-amber-700 dark:text-amber-300"
                    >
                      大图资源 (≥2K)
                    </Badge>
                  </div>
                  <p class="text-[11px] text-muted-foreground">
                    被 {{ selectedAsset.refs.length }} 处场景 / Prefab 引用 · 状态：{{ selectedAsset.status === "ok" ? "正常使用中" : selectedAsset.status }}
                  </p>
                </div>
              </template>

              <template v-else-if="selectedAsset.asset_type === 'Material'">
                <div class="detail-checkerboard relative flex size-20 shrink-0 items-center justify-center overflow-hidden rounded-xl border border-border/60">
                  <img v-if="selectedMatBaseThumb" :src="selectedMatBaseThumb" class="h-full w-full object-cover" />
                  <div
                    v-else
                    class="size-12 rounded-full border border-black/15 shadow-sm"
                    :style="{
                      background: selectedMatVisual?.color_rgba
                        ? `radial-gradient(circle at 32% 28%, rgba(255,255,255,0.65), transparent 42%), ${selectedMatVisual.color_rgba}`
                        : 'radial-gradient(circle at 32% 28%, rgba(255,255,255,0.55), rgba(148,163,184,0.4))',
                    }"
                  />
                </div>
                <div class="min-w-0 flex-1 space-y-1">
                  <div class="flex flex-wrap items-center gap-1.5">
                    <Badge v-if="selectedMatVisual?.color_hex" variant="secondary" class="gap-1.5 font-mono text-[11px]">
                      <span
                        class="size-2.5 rounded-full border border-black/20"
                        :style="{ backgroundColor: selectedMatVisual.color_rgba || selectedMatVisual.color_hex }"
                      />
                      <span>主色 {{ selectedMatVisual.color_hex }}</span>
                    </Badge>
                    <Badge
                      v-if="selectedMatVisual?.metallic !== null && selectedMatVisual?.metallic !== undefined"
                      variant="outline"
                      class="font-mono text-[10px]"
                    >
                      金属 {{ selectedMatVisual.metallic?.toFixed(2) }}
                    </Badge>
                    <Badge
                      v-if="selectedMatVisual?.smoothness !== null && selectedMatVisual?.smoothness !== undefined"
                      variant="outline"
                      class="font-mono text-[10px]"
                    >
                      光滑 {{ selectedMatVisual.smoothness?.toFixed(2) }}
                    </Badge>
                  </div>
                  <div v-if="selectedMatMainTexPath" class="flex items-center gap-1.5">
                    <span class="text-[11px] text-muted-foreground">主贴图：</span>
                    <Button
                      variant="link"
                      size="xs"
                      class="h-auto truncate p-0 font-mono text-[11px]"
                      @click="selectedMatMainTexPath && (selectedAssetPath = selectedMatMainTexPath)"
                    >
                      {{ selectedMatMainTexPath.split("/").pop() }}
                    </Button>
                  </div>
                  <p v-else class="text-[11px] text-muted-foreground">
                    被 {{ selectedAsset.refs.length }} 个模型 / 场景引用
                  </p>
                </div>
              </template>

              <template v-else-if="selectedAsset.asset_type === 'Audio'">
                <Button variant="secondary" size="sm" class="gap-1.5" @click="toggleAudioPreview(selectedAsset.rel_path)">
                  <PauseIcon v-if="playingAudioKey === keyOf(selectedAsset.rel_path)" class="size-4" />
                  <PlayIcon v-else class="size-4" />
                  <span>{{ playingAudioKey === keyOf(selectedAsset.rel_path) ? "停止试听" : "点击试听音频" }}</span>
                </Button>
                <span class="text-[11px] text-muted-foreground">
                  体积 {{ formatSize(selectedAsset.size_bytes) }} · 被 {{ selectedAsset.refs.length }} 处引用
                </span>
              </template>
            </div>

            <Tabs v-model="rightTab" class="shrink-0">
              <TabsList class="h-auto! min-h-8 w-full flex-wrap justify-start gap-1 rounded-2xl! p-1">
                <TabsTrigger value="tune" class="h-7! flex-none! px-2.5 text-xs">精细微调</TabsTrigger>
                <TabsTrigger value="graph" class="h-7! flex-none! px-2.5 text-xs">依赖图</TabsTrigger>
                <TabsTrigger value="semantic" class="h-7! flex-none! px-2.5 text-xs">语义树</TabsTrigger>
                <TabsTrigger value="asmdef" class="h-7! flex-none! px-2.5 text-xs">代码装配</TabsTrigger>
                <TabsTrigger value="treemap" class="h-7! flex-none! px-2.5 text-xs">体积</TabsTrigger>
                <TabsTrigger value="audit" class="h-7! flex-none! px-2.5 text-xs">体检 ({{ project.meta_audits.length }})</TabsTrigger>
                <TabsTrigger value="settings" class="h-7! flex-none! px-2.5 text-xs">速查</TabsTrigger>
              </TabsList>
            </Tabs>

            <KnowledgeBacklinksBar v-if="selectedAsset" :rel-path="selectedAsset.rel_path" />

            <!-- Tab 1: 资产精细微调与批量规格统一 -->
            <AssetFineTunePanel
              v-if="rightTab === 'tune'"
              :asset="selectedAsset"
              :checked-textures="checkedTexturePaths"
              :mat-visual="selectedMatVisual"
              @refresh-visual="(ps) => invalidatePaths(ps, guidToRelPath)"
              @clear-checked="clearChecked"
              @select-asset-path="(p) => (selectedAssetPath = p)"
            />

            <div v-else-if="rightTab === 'graph'" class="min-h-0 flex-1">
              <EChartBox :option="depGraphOption" :dark="isDark" @chart-click="handleGraphClick" />
            </div>

            <div v-else-if="rightTab === 'semantic'" class="min-h-0 flex-1 overflow-hidden">
              <SemanticInspectPanel :rel-path="selectedAsset?.rel_path || ''" />
            </div>

            <div v-else-if="rightTab === 'asmdef'" class="min-h-0 flex-1 overflow-hidden">
              <AsmdefPanel />
            </div>

            <div v-else-if="rightTab === 'treemap'" class="min-h-0 flex-1">
              <EChartBox :option="treemapOption" :dark="isDark" />
            </div>

            <div v-else-if="rightTab === 'audit'" class="min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
              <div
                v-for="(item, idx) in project.meta_audits"
                :key="idx"
                class="rounded-2xl bg-muted/40 p-3 text-xs"
              >
                <p class="font-mono font-medium">{{ item.rel_path }}</p>
                <p class="mt-1 text-muted-foreground">{{ item.message }}</p>
              </div>
              <p v-if="!project.meta_audits.length" class="py-12 text-center text-xs text-muted-foreground">
                未发现 .meta 或 Prefab 常见异常项
              </p>
            </div>

            <div v-else class="min-h-0 flex-1 overflow-y-auto pr-1">
              <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <div class="rounded-2xl bg-muted/40 p-3 text-xs">
                  <p class="font-semibold">Tags</p>
                  <p class="mt-1 font-mono text-muted-foreground">{{ project.settings.tags.join(", ") || "默认" }}</p>
                </div>
                <div class="rounded-2xl bg-muted/40 p-3 text-xs">
                  <p class="font-semibold">Layers</p>
                  <p class="mt-1 font-mono text-muted-foreground">{{ project.settings.layers.join(", ") || "默认" }}</p>
                </div>
                <div class="rounded-2xl bg-muted/40 p-3 text-xs">
                  <p class="font-semibold">Build Scenes</p>
                  <p class="mt-1 font-mono text-muted-foreground">{{ project.settings.build_scenes.join("\n") || "无" }}</p>
                </div>
                <div class="rounded-2xl bg-muted/40 p-3 text-xs">
                  <p class="font-semibold">Packages ({{ project.settings.packages.length }})</p>
                  <p class="mt-1 font-mono text-muted-foreground">{{ project.settings.packages.slice(0, 6).join(", ") || "无" }}</p>
                </div>
              </div>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>

    <ExpandPreviewDialog
      v-model:open="yamlExpandOpen"
      :title="`YAML 结构查看 · ${selectedAsset?.name || ''}`"
      :description="selectedAsset?.rel_path"
      :copy-text="
        yamlExpandMode === 'semantic' && yamlSemanticData?.ai_clean_yaml
          ? yamlSemanticData.ai_clean_yaml
          : selectedAsset?.yaml_preview || ''
      "
    >
      <div class="flex flex-col gap-3">
        <div v-if="yamlSemanticData?.is_yaml" class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-1.5">
            <Button
              size="xs"
              :variant="yamlExpandMode === 'raw' ? 'secondary' : 'ghost'"
              @click="yamlExpandMode = 'raw'"
            >
              磁盘 YAML 摘要
            </Button>
            <Button
              size="xs"
              :variant="yamlExpandMode === 'semantic' ? 'secondary' : 'ghost'"
              @click="yamlExpandMode = 'semantic'"
            >
              完整语义清洗 ({{ yamlSemanticData.clean_lines }} 行 · 压缩 {{ yamlSemanticData.reduction_pct }}%)
            </Button>
          </div>
          <span class="font-mono text-[11px] text-muted-foreground">
            共 {{ yamlSemanticData.object_count }} 个对象节点
          </span>
        </div>

        <pre class="rounded-2xl border border-border/60 bg-muted/40 p-4 font-mono text-xs leading-relaxed whitespace-pre-wrap break-words">{{
          yamlExpandMode === "semantic" && yamlSemanticData?.ai_clean_yaml
            ? yamlSemanticData.ai_clean_yaml
            : selectedAsset?.yaml_preview
        }}</pre>
      </div>
    </ExpandPreviewDialog>

    <ExpandPreviewDialog
      v-if="selectedAsset && selectedAsset.asset_type === 'Model' && isSupportedPreviewModel(selectedAsset.rel_path)"
      v-model:open="modelExpandOpen"
      :title="`3D 模型交互视口 · ${selectedAsset.name}`"
      :description="selectedAsset.rel_path"
      max-width-class="sm:max-w-5xl"
    >
      <ModelViewportPreview
        v-if="modelExpandOpen"
        :rel-path="selectedAsset.rel_path"
        :size-bytes="selectedAsset.size_bytes"
        :dark="isDark"
        expanded
      />
    </ExpandPreviewDialog>
  </div>
</template>

<style scoped>
.detail-checkerboard {
  background-color: rgba(128, 128, 128, 0.06);
  background-image:
    linear-gradient(45deg, rgba(120, 120, 120, 0.1) 25%, transparent 25%),
    linear-gradient(-45deg, rgba(120, 120, 120, 0.1) 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, rgba(120, 120, 120, 0.1) 75%),
    linear-gradient(-45deg, transparent 75%, rgba(120, 120, 120, 0.1) 75%);
  background-size: 14px 14px;
  background-position:
    0 0,
    0 7px,
    7px -7px,
    -7px 0;
}
</style>
