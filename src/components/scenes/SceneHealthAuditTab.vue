<script setup lang="ts">
import { computed, ref } from "vue";
import {
  ActivityIcon,
  AlertTriangleIcon,
  ArrowUpRightIcon,
  CheckCircle2Icon,
  ChevronDownIcon,
  ChevronRightIcon,
  CrosshairIcon,
  FileCode2Icon,
  InfoIcon,
  PlayIcon,
  ShieldAlertIcon,
  SparklesIcon,
} from "@lucide/vue";
import type { AuditFindingRow } from "@/components/live/livePresets";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { isCoreProjectAsset } from "@/lib/projectPaths";
import type { SceneHealthFinding } from "@/lib/sceneHealth";
import type { UnitySceneSummary } from "@/types/unity";

const props = defineProps<{
  scene: UnitySceneSummary;
  findings: SceneHealthFinding[];
  isOpenInUnity: boolean;
  isLiveConnected: boolean;
  activeUnityScenePath: string;
  busyAction: string | null;
  liveAuditTitle: string;
  liveAuditRows: AuditFindingRow[];
  liveAuditText: string;
}>();

const emit = defineEmits<{
  (e: "jump-asset", relPath: string): void;
  (e: "open-in-unity"): void;
  (e: "run-audit", presetId: "missing-scripts" | "camera-audio" | "scene-component-stats", title: string): void;
  (e: "select-instance", instanceId: number, name: string): void;
  (e: "ask-ai"): void;
}>();

const showVendorScripts = ref(false);

const coreScripts = computed(() => props.scene.script_refs.filter((p) => isCoreProjectAsset(p)));
const vendorScripts = computed(() => props.scene.script_refs.filter((p) => !isCoreProjectAsset(p)));

const runningDifferentScene = computed(() => {
  if (!props.isLiveConnected || !props.activeUnityScenePath) return false;
  return props.activeUnityScenePath.toLowerCase() !== props.scene.rel_path.toLowerCase();
});
</script>

<template>
  <div class="h-full min-h-0 space-y-4 overflow-y-auto pr-1">
    <!-- 1. 静态排雷 + 问 AI -->
    <section class="space-y-2">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h4 class="text-xs font-semibold">离线体检与暗坑排雷</h4>
        <Button v-if="findings.length" variant="outline" size="xs" class="h-6 gap-1 text-[11px]" @click="emit('ask-ai')">
          <SparklesIcon class="size-3" />
          <span>带体检摘要问 AI</span>
        </Button>
      </div>

      <div v-if="findings.length" class="space-y-2">
        <div
          v-for="item in findings"
          :key="item.id"
          class="rounded-xl border p-3 text-xs"
          :class="
            item.severity === 'error'
              ? 'border-destructive/40 bg-destructive/8'
              : item.severity === 'warn'
                ? 'border-amber-500/35 bg-amber-500/8'
                : 'border-border/60 bg-muted/30'
          "
        >
          <div class="flex items-start gap-2">
            <ShieldAlertIcon v-if="item.severity === 'error'" class="mt-0.5 size-4 shrink-0 text-destructive" />
            <AlertTriangleIcon v-else-if="item.severity === 'warn'" class="mt-0.5 size-4 shrink-0 text-amber-500" />
            <InfoIcon v-else class="mt-0.5 size-4 shrink-0 text-muted-foreground" />
            <div class="min-w-0 flex-1">
              <p class="font-semibold">{{ item.title }}</p>
              <p class="mt-0.5 text-[11px] text-muted-foreground">{{ item.detail }}</p>
              <div v-if="item.relatedPaths?.length" class="mt-2 flex flex-wrap gap-1.5">
                <button
                  v-for="rp in item.relatedPaths"
                  :key="rp"
                  type="button"
                  class="inline-flex items-center gap-1 rounded-md border border-border/70 bg-background/80 px-2 py-0.5 font-mono text-[10px] hover:border-primary/40"
                  @click="emit('jump-asset', rp)"
                >
                  <span class="max-w-60 truncate">{{ rp.split('/').pop() }}</span>
                  <ArrowUpRightIcon class="size-2.5" />
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>

      <div
        v-else
        class="flex items-center gap-2 rounded-xl border border-emerald-500/30 bg-emerald-500/8 px-3 py-2.5 text-xs text-emerald-700 dark:text-emerald-300"
      >
        <CheckCircle2Icon class="size-4 shrink-0" />
        <span>离线扫描未发现音频冲突、构建禁用或断链引用等显式异常。</span>
      </div>
    </section>

    <!-- 2. 连上 Unity 实时深度巡检 -->
    <section class="rounded-2xl border border-border/60 bg-muted/20 p-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h4 class="flex items-center gap-1.5 text-xs font-semibold">
            <ActivityIcon class="size-3.5 text-indigo-500" />
            <span>Unity 实时深检（Missing Script / 相机音频 / 组件）</span>
          </h4>
          <p class="mt-0.5 text-[11px] text-muted-foreground">
            {{
              isLiveConnected
                ? runningDifferentScene
                  ? `注意：Unity 当前打开的是 ${activeUnityScenePath.split('/').pop()}，建议先切换后再扫`
                  : "Unity 实时通道已连接，扫描结果支持点击一键高亮到 Hierarchy"
                : "连接 Unity 编辑器后可触发实时 Missing Script 扫描并定位物体（当前处于离线只读）"
            }}
          </p>
        </div>

        <Button
          v-if="runningDifferentScene"
          size="xs"
          variant="outline"
          class="gap-1"
          :disabled="Boolean(busyAction)"
          @click="emit('open-in-unity')"
        >
          <PlayIcon class="size-3" />
          <span>切到本场景</span>
        </Button>
      </div>

      <div class="mt-2.5 flex flex-wrap gap-1.5">
        <Button
          variant="outline"
          size="xs"
          :disabled="Boolean(busyAction)"
          @click="emit('run-audit', 'missing-scripts', 'Missing Script 全场景扫描')"
        >
          扫描 Missing Script
        </Button>
        <Button
          variant="outline"
          size="xs"
          :disabled="Boolean(busyAction)"
          @click="emit('run-audit', 'camera-audio', '相机与 AudioListener 实时体检')"
        >
          体检相机与音频监听
        </Button>
        <Button
          variant="outline"
          size="xs"
          :disabled="Boolean(busyAction)"
          @click="emit('run-audit', 'scene-component-stats', '实时灯光 / 物理 / UI 明细')"
        >
          灯光 / 碰撞体 / UI 明细
        </Button>
      </div>

      <div v-if="liveAuditRows.length || liveAuditText" class="mt-3 space-y-1.5 border-t border-border/50 pt-2.5">
        <p class="text-[11px] font-semibold text-muted-foreground">{{ liveAuditTitle }}</p>
        <div
          v-for="(row, idx) in liveAuditRows"
          :key="idx"
          class="flex items-center justify-between gap-2 rounded-lg border border-border/50 bg-background/80 px-2.5 py-1.5 text-xs"
        >
          <div class="min-w-0 flex-1">
            <span class="font-medium">{{ row.name }}</span>
            <span class="ml-2 text-[11px] text-muted-foreground">{{ row.detail }}</span>
          </div>
          <Button
            v-if="row.instanceId"
            variant="ghost"
            size="xs"
            class="h-6 gap-1 px-2 text-[10px]"
            @click="emit('select-instance', row.instanceId, row.name)"
          >
            <CrosshairIcon class="size-3" />
            <span>Unity 选中</span>
          </Button>
        </div>
        <pre v-if="liveAuditText && !liveAuditRows.length" class="max-h-40 overflow-auto rounded-lg bg-background p-2 font-mono text-[11px]">{{ liveAuditText }}</pre>
      </div>
    </section>

    <!-- 3. 挂载脚本清单：项目核心优先，三方包默认折叠 -->
    <section class="space-y-2">
      <div class="flex items-center justify-between gap-2">
        <h4 class="flex items-center gap-1.5 text-xs font-semibold">
          <FileCode2Icon class="size-3.5 text-sky-500" />
          <span>挂载的本地 C# 脚本</span>
          <Badge variant="secondary" class="font-mono text-[10px]">核心 {{ coreScripts.length }}</Badge>
        </h4>

        <button
          v-if="vendorScripts.length"
          type="button"
          class="inline-flex items-center gap-1 text-[11px] text-muted-foreground hover:text-foreground"
          @click="showVendorScripts = !showVendorScripts"
        >
          <ChevronDownIcon v-if="showVendorScripts" class="size-3.5" />
          <ChevronRightIcon v-else class="size-3.5" />
          <span>三方/插件脚本 ({{ vendorScripts.length }})</span>
        </button>
      </div>

      <div v-if="coreScripts.length" class="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
        <button
          v-for="sp in coreScripts"
          :key="sp"
          type="button"
          class="flex items-center justify-between gap-2 rounded-xl border border-border/60 bg-muted/25 px-3 py-2 text-left text-xs transition-colors hover:border-primary/40 hover:bg-muted/55"
          @click="emit('jump-asset', sp)"
        >
          <div class="flex min-w-0 items-center gap-2">
            <span class="size-2 shrink-0 rounded-full bg-sky-500" />
            <div class="min-w-0">
              <p class="truncate font-medium">{{ sp.split('/').pop() }}</p>
              <p class="truncate font-mono text-[10px] text-muted-foreground">{{ sp }}</p>
            </div>
          </div>
          <ArrowUpRightIcon class="size-3.5 shrink-0 text-muted-foreground" />
        </button>
      </div>

      <p v-else-if="!vendorScripts.length" class="rounded-xl border border-dashed border-border/60 py-5 text-center text-xs text-muted-foreground">
        该场景未直接挂载 Assets/ 内的本地脚本
      </p>

      <div v-if="showVendorScripts && vendorScripts.length" class="grid grid-cols-1 gap-1.5 pt-1 sm:grid-cols-2">
        <button
          v-for="sp in vendorScripts"
          :key="sp"
          type="button"
          class="flex items-center justify-between gap-2 rounded-xl bg-muted/25 px-3 py-1.5 text-left text-[11px] text-muted-foreground hover:bg-muted/55 hover:text-foreground"
          @click="emit('jump-asset', sp)"
        >
          <span class="truncate font-mono">{{ sp }}</span>
          <ArrowUpRightIcon class="size-3 shrink-0" />
        </button>
      </div>
    </section>
  </div>
</template>
