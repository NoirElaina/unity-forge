<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import type { EChartsOption } from "echarts";
import { Maximize2Icon } from "@lucide/vue";
import EChartBox from "@/components/EChartBox.vue";
import ExpandPreviewDialog from "@/components/ExpandPreviewDialog.vue";
import KnowledgeBacklinksBar from "@/components/KnowledgeBacklinksBar.vue";
import SemanticInspectPanel from "@/components/SemanticInspectPanel.vue";
import SceneAtmosphereHeader from "@/components/scenes/SceneAtmosphereHeader.vue";
import SceneHealthAuditTab from "@/components/scenes/SceneHealthAuditTab.vue";
import SceneListPanel from "@/components/scenes/SceneListPanel.vue";
import SceneVisualAssetsTab from "@/components/scenes/SceneVisualAssetsTab.vue";
import { Button } from "@/components/ui/button";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useSceneLiveActions } from "@/composables/useSceneLiveActions";
import { useVisualAssetCache } from "@/composables/useVisualAssetCache";
import { useWorkbench } from "@/composables/useWorkbench";
import { isCoreProjectAsset } from "@/lib/projectPaths";
import { buildSceneHealthFindings, getSceneEnv, type SceneHealthFinding } from "@/lib/sceneHealth";
import type { UnityAsset } from "@/types/unity";

const {
  project,
  isDark,
  activeView,
  selectedScenePath,
  selectedAssetPath,
  revealAsset,
  attachAssetToAi,
  saveRoadmap,
  notify,
} = useWorkbench();

const {
  busyAction,
  isLiveConnected,
  activeUnityScene,
  openScenePaths,
  auditTitle,
  auditRows,
  toolTextReport,
  isSceneOpenInUnity,
  ensureLiveStatus,
  openSceneInUnity,
  toggleSceneInBuild,
  runLiveSceneAudit,
  selectObjectInUnity,
} = useSceneLiveActions();

const { materialVisuals, keyOf, ensureMaterials } = useVisualAssetCache();

const detailTab = ref<"visuals" | "audit" | "semantic" | "graph">("visuals");
const graphModalOpen = ref(false);

const scenes = computed(() => project.value?.scenes ?? []);
const assets = computed(() => project.value?.assets ?? []);

const assetByPath = computed(() => {
  const map = new Map<string, UnityAsset>();
  for (const a of assets.value) map.set(a.rel_path, a);
  return map;
});

const guidToRelPath = computed(() => {
  const map = new Map<string, string>();
  for (const a of assets.value) {
    if (a.guid) map.set(a.guid, a.rel_path);
  }
  return map;
});

const findingsByScene = computed(() => {
  const map = new Map<string, SceneHealthFinding[]>();
  const lookup = assetByPath.value;
  for (const sc of scenes.value) {
    map.set(sc.rel_path, buildSceneHealthFindings(sc, lookup));
  }
  return map;
});

const currentScene = computed(() => {
  return (
    scenes.value.find((s) => s.rel_path === selectedScenePath.value) ??
    scenes.value.find((s) => isCoreProjectAsset(s.rel_path)) ??
    scenes.value[0] ??
    null
  );
});

const currentFindings = computed(() =>
  currentScene.value ? (findingsByScene.value.get(currentScene.value.rel_path) ?? []) : [],
);

const skyboxMaterialVisual = computed(() => {
  const skyPath = currentScene.value ? getSceneEnv(currentScene.value).skybox_material_path : null;
  return skyPath ? materialVisuals.value[keyOf(skyPath)] : undefined;
});

watch(
  () => currentScene.value?.rel_path,
  () => {
    const skyPath = currentScene.value ? getSceneEnv(currentScene.value).skybox_material_path : null;
    if (skyPath) {
      void ensureMaterials([skyPath], guidToRelPath.value);
    }
  },
  { immediate: true },
);

onMounted(() => {
  void ensureLiveStatus(false);
});

const sceneGraphOption = computed<EChartsOption>(() => {
  const sc = currentScene.value;
  const dark = isDark.value;
  if (!sc) return {};

  const nodes = new Map<string, { name: string; value: string; symbolSize: number; itemStyle: { color: string } }>();
  const links: Array<{ source: string; target: string }> = [];
  const prefabSet = new Set(sc.placed_prefabs.map((p) => p.rel_path));

  nodes.set(sc.rel_path, {
    name: sc.name,
    value: sc.rel_path,
    symbolSize: 40,
    itemStyle: { color: "#8b5cf6" },
  });

  for (const dep of sc.deps.slice(0, 26)) {
    const short = dep.split("/").pop() ?? dep;
    const isPrefab = prefabSet.has(dep);
    nodes.set(dep, {
      name: short,
      value: dep,
      symbolSize: isPrefab ? 28 : 22,
      itemStyle: { color: isPrefab ? "#10b981" : "#f59e0b" },
    });
    links.push({ source: sc.name, target: short });
  }

  return {
    tooltip: {},
    series: [
      {
        type: "graph",
        layout: "force",
        roam: true,
        draggable: true,
        force: { repulsion: 340, edgeLength: 105 },
        edgeSymbol: ["none", "arrow"],
        edgeSymbolSize: [4, 8],
        label: { show: true, position: "bottom", color: dark ? "#e4e4e7" : "#18181b", fontSize: 11 },
        data: Array.from(nodes.values()),
        links,
      },
    ],
  };
});

function jumpAsset(relPath: string) {
  selectedAssetPath.value = relPath;
  activeView.value = "assets";
}

function handleGraphClick(params: unknown) {
  const p = params as { data?: { value?: string } };
  const target = p?.data?.value;
  if (target && target !== currentScene.value?.rel_path) {
    graphModalOpen.value = false;
    jumpAsset(target);
  }
}

async function addSceneTask() {
  if (!project.value || !currentScene.value) return;
  const sc = currentScene.value;
  const issueNote = currentFindings.value[0] ? `（${currentFindings.value[0].title}）` : "";
  const next = [
    {
      id: Date.now(),
      milestone: "M1 核心战斗",
      title: `核对场景 ${sc.name} 氛围、资源与配置${issueNote}`,
      status: "todo" as const,
      tag: "场景",
      ref_kind: "asset",
      ref_id: sc.rel_path,
      done: false,
    },
    ...project.value.roadmap,
  ];
  await saveRoadmap(next);
  notify(`已将场景 ${sc.name} 推入工作流`);
}

function askSceneAi() {
  if (!currentScene.value) return;
  attachAssetToAi(currentScene.value.rel_path);
}
</script>

<template>
  <div v-if="!project" class="flex h-full items-center justify-center text-sm text-muted-foreground">
    请先打开一个本地 Unity 工程目录。
  </div>

  <div v-else-if="!scenes.length" class="flex h-full items-center justify-center text-sm text-muted-foreground">
    当前工程 Assets/ 内暂未扫描到 .unity 场景文件。
  </div>

  <div v-else class="grid h-full min-h-0 grid-cols-1 gap-4 overflow-hidden lg:grid-cols-[310px_1fr]">
    <!-- 左栏：场景目录 -->
    <SceneListPanel
      :scenes="scenes"
      :selected-scene-path="currentScene?.rel_path || ''"
      :open-scene-paths="openScenePaths"
      :findings-by-scene="findingsByScene"
      :project-root="project.root_path"
      @select="selectedScenePath = $event"
    />

    <!-- 右栏：场景氛围 + 视觉资产 + 排雷 + 语义/关系图 -->
    <div
      v-if="currentScene"
      class="flex h-full min-h-0 flex-col gap-3 overflow-hidden rounded-2xl border border-border/70 bg-card p-4"
    >
      <SceneAtmosphereHeader
        :scene="currentScene"
        :findings="currentFindings"
        :is-open-in-unity="isSceneOpenInUnity(currentScene.rel_path)"
        :is-live-connected="isLiveConnected"
        :busy-action="busyAction"
        :skybox-material-visual="skyboxMaterialVisual"
        @open-in-unity="openSceneInUnity(currentScene.rel_path)"
        @toggle-build="toggleSceneInBuild(currentScene.rel_path, currentScene.build_enabled)"
        @jump-asset="jumpAsset"
        @add-task="addSceneTask"
        @ask-ai="askSceneAi"
        @reveal="revealAsset(currentScene.rel_path)"
        @open-audit-tab="detailTab = 'audit'"
      />

      <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
        <Tabs v-model="detailTab">
          <TabsList>
            <TabsTrigger value="visuals" class="px-2.5 text-xs">
              视觉资产与 Prefab
            </TabsTrigger>
            <TabsTrigger value="audit" class="px-2.5 text-xs">
              体检与脚本 ({{ currentScene.script_refs.length }})
            </TabsTrigger>
            <TabsTrigger value="semantic" class="px-2.5 text-xs">场景层级树</TabsTrigger>
            <TabsTrigger value="graph" class="px-2.5 text-xs">依赖关系图</TabsTrigger>
          </TabsList>
        </Tabs>

        <Button
          v-if="detailTab === 'graph'"
          variant="outline"
          size="xs"
          class="gap-1"
          @click="graphModalOpen = true"
        >
          <Maximize2Icon class="size-3.5" />
          <span>放大看关系图</span>
        </Button>
      </div>

      <KnowledgeBacklinksBar :rel-path="currentScene.rel_path" />

      <div v-if="detailTab === 'visuals'" class="min-h-0 flex-1 overflow-hidden">
        <SceneVisualAssetsTab
          :scene="currentScene"
          :assets="assets"
          :asset-by-path="assetByPath"
          :guid-to-rel-path="guidToRelPath"
          @jump-asset="jumpAsset"
        />
      </div>

      <div v-else-if="detailTab === 'audit'" class="min-h-0 flex-1 overflow-hidden">
        <SceneHealthAuditTab
          :scene="currentScene"
          :findings="currentFindings"
          :is-open-in-unity="isSceneOpenInUnity(currentScene.rel_path)"
          :is-live-connected="isLiveConnected"
          :active-unity-scene-path="activeUnityScene?.path || ''"
          :busy-action="busyAction"
          :live-audit-title="auditTitle"
          :live-audit-rows="auditRows"
          :live-audit-text="toolTextReport"
          @jump-asset="jumpAsset"
          @open-in-unity="openSceneInUnity(currentScene.rel_path)"
          @run-audit="(id, title) => runLiveSceneAudit(id, title)"
          @select-instance="(id, name) => selectObjectInUnity(id, name)"
          @ask-ai="askSceneAi"
        />
      </div>

      <div v-else-if="detailTab === 'semantic'" class="min-h-0 flex-1 overflow-hidden">
        <SemanticInspectPanel :rel-path="currentScene.rel_path" />
      </div>

      <div v-else class="min-h-0 flex-1">
        <EChartBox :option="sceneGraphOption" :dark="isDark" @chart-click="handleGraphClick" />
      </div>

      <ExpandPreviewDialog
        :open="graphModalOpen"
        :title="`${currentScene.name} · 场景依赖关系图`"
        :description="currentScene.rel_path"
        max-width-class="sm:max-w-5xl"
        @update:open="graphModalOpen = $event"
      >
        <div class="h-[68vh] w-full">
          <EChartBox :option="sceneGraphOption" :dark="isDark" @chart-click="handleGraphClick" />
        </div>
      </ExpandPreviewDialog>
    </div>
  </div>
</template>
