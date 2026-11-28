<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  AlertTriangleIcon,
  CameraIcon,
  CloudFogIcon,
  LayersIcon,
  LayoutGridIcon,
  SunIcon,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { formatAssetSize, isCoreProjectAsset } from "@/lib/projectPaths";
import { getSceneEnv, type SceneHealthFinding } from "@/lib/sceneHealth";
import type { UnitySceneSummary } from "@/types/unity";

const props = defineProps<{
  scenes: UnitySceneSummary[];
  selectedScenePath: string;
  openScenePaths: Set<string>;
  findingsByScene: Map<string, SceneHealthFinding[]>;
  projectRoot: string;
}>();

const emit = defineEmits<{
  (e: "select", relPath: string): void;
}>();

const query = ref("");
const scopeFilter = ref<"core" | "all">("core");
const buildFilter = ref<"all" | "build" | "unlisted">("all");

const coreScenes = computed(() => props.scenes.filter((s) => isCoreProjectAsset(s.rel_path)));

watch(
  () => [props.projectRoot, coreScenes.value.length] as const,
  ([, coreCount]) => {
    scopeFilter.value = coreCount > 0 ? "core" : "all";
  },
  { immediate: true },
);

const filteredScenes = computed(() => {
  const q = query.value.trim().toLowerCase();
  return props.scenes.filter((s) => {
    if (scopeFilter.value === "core" && !isCoreProjectAsset(s.rel_path)) return false;
    const fOk =
      buildFilter.value === "all" ||
      (buildFilter.value === "build" ? s.build_enabled : !s.in_build);
    const qOk = !q || s.name.toLowerCase().includes(q) || s.rel_path.toLowerCase().includes(q);
    return fOk && qOk;
  });
});

function hasCriticalAlert(relPath: string): boolean {
  const list = props.findingsByScene.get(relPath) ?? [];
  return list.some((f) => f.severity === "error" || f.severity === "warn");
}

function isOpenInEditor(relPath: string): boolean {
  return props.openScenePaths.has(relPath.replace(/\\/g, "/").trim().toLowerCase());
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl border border-border/70 bg-card p-3.5">
    <div class="flex shrink-0 items-center justify-between gap-2">
      <div>
        <h3 class="text-sm font-semibold">场景目录</h3>
        <p class="text-[11px] text-muted-foreground">核心筛选 · 氛围与健康速览</p>
      </div>
      <Badge variant="secondary" class="font-mono text-[11px]">
        {{ filteredScenes.length }} / {{ scenes.length }}
      </Badge>
    </div>

    <div class="mt-3 flex shrink-0 flex-col gap-2">
      <Input v-model="query" placeholder="筛选场景名或路径..." class="h-8 text-xs" />

      <div class="grid grid-cols-2 gap-1 rounded-xl bg-muted/50 p-1">
        <button
          type="button"
          class="rounded-lg px-2 py-1 text-[11px] font-medium transition-colors"
          :class="
            scopeFilter === 'core'
              ? 'bg-background text-foreground shadow-xs'
              : 'text-muted-foreground hover:text-foreground'
          "
          @click="scopeFilter = 'core'"
        >
          仅核心场景 ({{ coreScenes.length }})
        </button>
        <button
          type="button"
          class="rounded-lg px-2 py-1 text-[11px] font-medium transition-colors"
          :class="
            scopeFilter === 'all'
              ? 'bg-background text-foreground shadow-xs'
              : 'text-muted-foreground hover:text-foreground'
          "
          @click="scopeFilter = 'all'"
        >
          全部场景 ({{ scenes.length }})
        </button>
      </div>

      <Tabs v-model="buildFilter" class="shrink-0">
        <TabsList class="h-7 w-full">
          <TabsTrigger value="all" class="flex-1 text-[11px]">全部</TabsTrigger>
          <TabsTrigger value="build" class="flex-1 text-[11px]">Build 启用</TabsTrigger>
          <TabsTrigger value="unlisted" class="flex-1 text-[11px]">未入构建</TabsTrigger>
        </TabsList>
      </Tabs>
    </div>

    <div class="mt-3 min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
      <button
        v-for="sc in filteredScenes"
        :key="sc.guid"
        type="button"
        class="w-full min-w-0 rounded-2xl border p-3 text-left transition-colors"
        :class="
          selectedScenePath === sc.rel_path
            ? 'border-primary/45 bg-muted/85 shadow-xs'
            : 'border-transparent bg-muted/35 hover:bg-muted/65'
        "
        @click="emit('select', sc.rel_path)"
      >
        <div class="flex items-center justify-between gap-2">
          <div class="flex min-w-0 items-center gap-1.5">
            <span
              v-if="isOpenInEditor(sc.rel_path)"
              class="size-2 shrink-0 rounded-full bg-emerald-500"
              title="Unity 编辑器当前已打开"
            />
            <LayersIcon v-else class="size-3.5 shrink-0 text-muted-foreground" />
            <span class="truncate text-sm font-semibold">{{ sc.name }}</span>
          </div>
          <div class="flex shrink-0 items-center gap-1">
            <AlertTriangleIcon
              v-if="hasCriticalAlert(sc.rel_path)"
              class="size-3.5 text-amber-500"
              title="存在构建或环境告警"
            />
            <Badge v-if="sc.build_enabled && sc.build_index !== null" class="h-5 font-mono text-[10px]">
              #{{ sc.build_index }}
            </Badge>
            <Badge v-else-if="sc.in_build" variant="secondary" class="h-5 text-[10px]">已禁用</Badge>
            <Badge v-else variant="outline" class="h-5 text-[10px] text-muted-foreground">未构建</Badge>
          </div>
        </div>

        <p class="mt-1 truncate font-mono text-[10px] text-muted-foreground">{{ sc.rel_path }}</p>

        <!-- 视觉氛围与组件微标签，替代单纯的体积/节点枯燥数字 -->
        <div class="mt-2 flex flex-wrap items-center gap-1.5 text-[10px] text-muted-foreground">
          <span
            v-if="getSceneEnv(sc).directional_light_color_hex"
            class="inline-flex items-center gap-1 rounded-md border border-border/60 bg-background/70 px-1.5 py-0.5"
          >
            <span
              class="size-2 rounded-full border border-black/15"
              :style="{ backgroundColor: getSceneEnv(sc).directional_light_color_hex || undefined }"
            />
            <SunIcon class="size-2.5" />
            <span>灯 {{ getSceneEnv(sc).light_count }}</span>
          </span>
          <span
            v-else-if="getSceneEnv(sc).light_count > 0"
            class="inline-flex items-center gap-1 rounded-md border border-border/60 bg-background/70 px-1.5 py-0.5"
          >
            <SunIcon class="size-2.5" />
            <span>灯 {{ getSceneEnv(sc).light_count }}</span>
          </span>

          <span
            v-if="sc.has_fog"
            class="inline-flex items-center gap-1 rounded-md border border-border/60 bg-background/70 px-1.5 py-0.5"
          >
            <span
              v-if="getSceneEnv(sc).fog_color_hex"
              class="size-2 rounded-full border border-black/15"
              :style="{ backgroundColor: getSceneEnv(sc).fog_color_hex || undefined }"
            />
            <CloudFogIcon class="size-2.5" />
            <span>雾</span>
          </span>

          <span
            v-if="getSceneEnv(sc).camera_count > 0"
            class="inline-flex items-center gap-1 rounded-md bg-background/60 px-1.5 py-0.5"
          >
            <CameraIcon class="size-2.5" />
            <span>{{ getSceneEnv(sc).camera_count }}</span>
          </span>

          <span
            v-if="getSceneEnv(sc).canvas_count > 0"
            class="inline-flex items-center gap-1 rounded-md bg-background/60 px-1.5 py-0.5"
          >
            <LayoutGridIcon class="size-2.5" />
            <span>UI {{ getSceneEnv(sc).canvas_count }}</span>
          </span>

          <span class="ml-auto font-mono">{{ formatAssetSize(sc.size_bytes) }}</span>
        </div>
      </button>

      <div
        v-if="!filteredScenes.length"
        class="rounded-2xl border border-dashed border-border/60 p-6 text-center text-xs text-muted-foreground"
      >
        <p>{{ scopeFilter === "core" ? "核心目录内暂无匹配场景" : "没有匹配的场景文件" }}</p>
        <button
          v-if="scopeFilter === 'core' && scenes.length > 0"
          type="button"
          class="mt-2 text-primary underline underline-offset-2"
          @click="scopeFilter = 'all'"
        >
          查看包含三方 Demo 的全部 {{ scenes.length }} 个场景
        </button>
      </div>
    </div>
  </div>
</template>
