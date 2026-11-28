<script setup lang="ts">
import { computed, ref } from "vue";
import {
  ActivityIcon,
  AlertTriangleIcon,
  BoxIcon,
  CameraIcon,
  CheckCircle2Icon,
  ChevronDownIcon,
  ChevronRightIcon,
  ClipboardCopyIcon,
  CrosshairIcon,
  FolderSyncIcon,
  GaugeIcon,
  HammerIcon,
  LayersIcon,
  Maximize2Icon,
  MonitorIcon,
  PackageIcon,
  PlayIcon,
  PlusIcon,
  SaveIcon,
  ScanSearchIcon,
  SparklesIcon,
  Trash2Icon,
  WrenchIcon,
} from "@lucide/vue";
import type { AuditFindingRow } from "@/components/live/livePresets";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { isCoreProjectAsset } from "@/lib/projectPaths";
import type { UnityLiveCommandDef, UnitySceneSummary } from "@/types/unity";

const props = defineProps<{
  isConnected: boolean;
  busyAction: string | null;
  hasDiagnosticsAudit: boolean;
  scenes: UnitySceneSummary[];
  openScenePaths: Set<string>;
  customZeroParamCommands: UnityLiveCommandDef[];
  getCommandTitle: (cmd: UnityLiveCommandDef) => string;
  auditTitle: string;
  auditRows: AuditFindingRow[];
  toolTextReport: string;
  lastScreenshotUrl: string | null;
  screenshotLabel: string;
}>();

const emit = defineEmits<{
  (e: "capture", view: "game" | "scene"): void;
  (e: "save-scene"): void;
  (e: "enable-autotick"): void;
  (e: "enable-run-bg"): void;
  (e: "create-primitive", primitive: "" | "cube" | "plane" | "sphere" | "capsule", label: string): void;
  (e: "get-selection"): void;
  (e: "run-audit", presetId: "missing-scripts" | "camera-audio" | "scene-component-stats", title: string): void;
  (e: "run-toolbox", v1: string, v08: string, label: string): void;
  (e: "run-tests", mode: "EditMode" | "PlayMode"): void;
  (e: "refresh-assets"): void;
  (e: "unload-memory"): void;
  (e: "open-scene", relPath: string): void;
  (e: "toggle-build", relPath: string, currentlyEnabled: boolean): void;
  (e: "select-instance", instanceId: number, name: string): void;
  (e: "open-capture-tab"): void;
  (e: "expand-report"): void;
  (e: "copy-report"): void;
  (e: "push-report-plan"): void;
  (e: "goto-scenes-view"): void;
}>();

const showWhiteboxTools = ref(false);

const quickScenes = computed(() => {
  const list = props.scenes.filter(
    (s) => props.openScenePaths.has(s.rel_path) || s.build_enabled || isCoreProjectAsset(s.rel_path),
  );
  return (list.length ? list : props.scenes).slice(0, 6);
});

const hasReportContent = computed(
  () => Boolean(props.auditRows.length || props.toolTextReport || props.lastScreenshotUrl),
);
</script>

<template>
  <div class="grid min-h-0 flex-1 grid-cols-1 gap-4 overflow-hidden xl:grid-cols-[1.05fr_1fr]">
    <!-- 左栏：精简去重后的高频运维工具箱 -->
    <div class="flex min-h-0 flex-col gap-3.5 overflow-y-auto pr-1">
      <!-- 1. 一键巡检与性能排雷 -->
      <section class="space-y-1.5">
        <p class="inline-flex items-center gap-1.5 text-xs font-semibold">
          <ScanSearchIcon class="size-3.5 text-primary" />
          <span>全场景排雷与性能诊断</span>
        </p>
        <div class="grid grid-cols-2 gap-1.5">
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('run-audit', 'missing-scripts', 'Missing Script 扫描')"
          >
            <AlertTriangleIcon class="size-3.5 shrink-0 text-amber-500" />
            <span class="truncate">查丢失脚本物体</span>
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('run-audit', 'camera-audio', '相机与音频冲突排查')"
          >
            <ActivityIcon class="size-3.5 shrink-0 text-sky-500" />
            <span class="truncate">查相机/多监听器</span>
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('run-audit', 'scene-component-stats', '场景灯光/物理/UI 统计')"
          >
            <LayersIcon class="size-3.5 shrink-0 text-violet-500" />
            <span class="truncate">灯光/碰撞/UI 统计</span>
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('run-toolbox', 'diagnostics get_performance', 'get_performance_stats', 'FPS / 渲染与内存性能')"
          >
            <GaugeIcon class="size-3.5 shrink-0 text-emerald-500" />
            <span class="truncate">性能与内存监控</span>
          </Button>
          <Button
            v-if="hasDiagnosticsAudit"
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('run-toolbox', 'diagnostics run_audit', 'diagnostics run_audit', '官方工程合规审计')"
          >
            <ScanSearchIcon class="size-3.5 shrink-0 text-primary" />
            <span class="truncate">官方全面合规体检</span>
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('run-toolbox', 'build get_settings', 'get_build_settings', 'Build 打包构建设置')"
          >
            <PackageIcon class="size-3.5 shrink-0 text-muted-foreground" />
            <span class="truncate">查看打包 Build 配置</span>
          </Button>
        </div>
      </section>

      <!-- 2. 自动化测试、资产刷新与包管理 -->
      <section class="space-y-1.5">
        <p class="inline-flex items-center gap-1.5 text-xs font-semibold">
          <HammerIcon class="size-3.5 text-primary" />
          <span>测试、编译状态与内存清理</span>
        </p>
        <div class="grid grid-cols-2 gap-1.5">
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="Boolean(busyAction)"
            @click="emit('run-tests', 'EditMode')"
          >
            <CheckCircle2Icon class="size-3.5 shrink-0 text-emerald-500" />
            <span class="truncate">跑 EditMode 测试</span>
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="Boolean(busyAction)"
            @click="emit('run-tests', 'PlayMode')"
          >
            <PlayIcon class="size-3.5 shrink-0 text-violet-500" />
            <span class="truncate">跑 PlayMode 测试</span>
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('refresh-assets')"
          >
            <FolderSyncIcon class="size-3.5 shrink-0 text-muted-foreground" />
            <span class="truncate">刷新重导 Assets</span>
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('unload-memory')"
          >
            <Trash2Icon class="size-3.5 shrink-0 text-muted-foreground" />
            <span class="truncate">释放闲置内存 GC</span>
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('run-toolbox', 'package list', 'package_list', '已安装 UPM 包清单')"
          >
            <PackageIcon class="size-3.5 shrink-0 text-sky-500" />
            <span class="truncate">查看已装 UPM 包</span>
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-8 justify-start gap-1.5 px-2.5 text-xs"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('run-toolbox', 'script recompile_status', 'recompile_status', 'C# 脚本编译状态')"
          >
            <HammerIcon class="size-3.5 shrink-0 text-amber-500" />
            <span class="truncate">查编译与报错状态</span>
          </Button>
        </div>
      </section>

      <!-- 3. 视口抓拍、当前选区与后台保活 -->
      <section class="space-y-1.5">
        <div class="flex items-center justify-between gap-2">
          <p class="inline-flex items-center gap-1.5 text-xs font-semibold">
            <WrenchIcon class="size-3.5 text-primary" />
            <span>视口抓取、选区读取与编辑器保活</span>
          </p>
          <button
            type="button"
            class="inline-flex items-center gap-1 text-[11px] text-muted-foreground hover:text-foreground"
            @click="showWhiteboxTools = !showWhiteboxTools"
          >
            <ChevronDownIcon v-if="showWhiteboxTools" class="size-3" />
            <ChevronRightIcon v-else class="size-3" />
            <span>白盒创建</span>
          </button>
        </div>

        <div class="flex flex-wrap gap-1.5">
          <Button
            variant="secondary"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('get-selection')"
          >
            <CrosshairIcon class="size-3" />
            <span>读当前 Selection</span>
          </Button>
          <Button
            variant="outline"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('capture', 'game')"
          >
            <CameraIcon class="size-3 text-primary" />
            <span>截 Game</span>
          </Button>
          <Button
            variant="outline"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('capture', 'scene')"
          >
            <CameraIcon class="size-3 text-sky-500" />
            <span>截 Scene</span>
          </Button>
          <Button
            variant="outline"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('save-scene')"
          >
            <SaveIcon class="size-3 text-emerald-600" />
            <span>存当前场景</span>
          </Button>
          <Button
            variant="outline"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('enable-autotick')"
          >
            <SparklesIcon class="size-3 text-amber-500" />
            <span>后台 Tick</span>
          </Button>
          <Button
            variant="outline"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('enable-run-bg')"
          >
            <PlayIcon class="size-3 text-emerald-500" />
            <span>失焦运行</span>
          </Button>
        </div>

        <!-- 低频白盒创建默认折叠，不占首页视觉 -->
        <div v-if="showWhiteboxTools" class="flex flex-wrap gap-1.5 rounded-xl border border-border/50 bg-muted/25 p-2">
          <Button
            variant="outline"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('create-primitive', '', 'EmptyObject')"
          >
            <PlusIcon class="size-3" />
            <span>空物体</span>
          </Button>
          <Button
            variant="outline"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('create-primitive', 'cube', 'Whitebox_Cube')"
          >
            <BoxIcon class="size-3" />
            <span>Cube</span>
          </Button>
          <Button
            variant="outline"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('create-primitive', 'plane', 'Ground_Plane')"
          >
            <LayersIcon class="size-3" />
            <span>Plane</span>
          </Button>
          <Button
            variant="outline"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('create-primitive', 'sphere', 'Whitebox_Sphere')"
          >
            <PlusIcon class="size-3" />
            <span>Sphere</span>
          </Button>
          <Button
            variant="outline"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('create-primitive', 'capsule', 'Player_Capsule')"
          >
            <PlusIcon class="size-3" />
            <span>Capsule</span>
          </Button>
        </div>
      </section>

      <!-- 4. 项目自定义快捷指令（如有） -->
      <section v-if="customZeroParamCommands.length" class="space-y-1.5">
        <p class="inline-flex items-center gap-1.5 text-xs font-semibold">
          <SparklesIcon class="size-3.5 text-primary" />
          <span>项目自定义指令 ({{ customZeroParamCommands.length }})</span>
        </p>
        <div class="flex flex-wrap gap-1.5">
          <Button
            v-for="cc in customZeroParamCommands"
            :key="cc.name"
            variant="secondary"
            size="xs"
            class="gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('run-toolbox', cc.name, cc.name, getCommandTitle(cc))"
          >
            <PlayIcon class="size-3" />
            <span>{{ getCommandTitle(cc) }}</span>
          </Button>
        </div>
      </section>

      <!-- 5. 核心/已开启场景速切（不再堆 18 个三方 Demo 场景） -->
      <section v-if="quickScenes.length" class="space-y-1.5">
        <div class="flex items-center justify-between gap-2">
          <p class="inline-flex items-center gap-1.5 text-xs font-semibold">
            <MonitorIcon class="size-3.5 text-primary" />
            <span>核心与已开场景速切</span>
          </p>
          <button
            v-if="scenes.length > quickScenes.length"
            type="button"
            class="text-[11px] text-muted-foreground underline-offset-2 hover:text-foreground hover:underline"
            @click="emit('goto-scenes-view')"
          >
            全部 {{ scenes.length }} 个去「场景」页查看
          </button>
        </div>

        <div class="space-y-1.5">
          <div
            v-for="sc in quickScenes"
            :key="sc.guid"
            class="flex items-center justify-between gap-2 rounded-xl border border-border/60 bg-muted/25 px-3 py-1.5 text-xs"
          >
            <div class="min-w-0">
              <div class="flex items-center gap-1.5">
                <span class="truncate font-medium">{{ sc.name }}</span>
                <Badge v-if="openScenePaths.has(sc.rel_path)" class="h-4 px-1 text-[9px]">当前已开</Badge>
                <Badge v-else-if="sc.build_enabled && sc.build_index !== null" variant="secondary" class="h-4 px-1 font-mono text-[9px]">
                  #{{ sc.build_index }}
                </Badge>
              </div>
            </div>
            <div class="flex shrink-0 items-center gap-1">
              <Button
                variant="secondary"
                size="xs"
                class="h-6 px-2 text-[10px]"
                :disabled="!isConnected || Boolean(busyAction)"
                @click="emit('open-scene', sc.rel_path)"
              >
                打开
              </Button>
              <Button
                variant="outline"
                size="xs"
                class="h-6 px-2 text-[10px]"
                :disabled="!isConnected || Boolean(busyAction)"
                @click="emit('toggle-build', sc.rel_path, sc.build_enabled)"
              >
                {{ sc.build_enabled ? "移Build" : "+Build" }}
              </Button>
            </div>
          </div>
        </div>
      </section>
    </div>

    <!-- 右栏：实时执行回报、选中聚焦 & 一键转外置 AI -->
    <div class="flex min-h-0 flex-col gap-2 overflow-hidden rounded-xl border border-border/60 bg-muted/15 p-3">
      <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
        <p class="truncate text-xs font-semibold">{{ auditTitle || "执行报告与实况反馈" }}</p>
        <div class="flex shrink-0 items-center gap-1">
          <Button
            v-if="hasReportContent"
            variant="outline"
            size="xs"
            class="h-6 gap-1 px-2 text-[10px]"
            title="复制当前排查结果给外部 AI"
            @click="emit('copy-report')"
          >
            <ClipboardCopyIcon class="size-3" />
            <span>复制给 AI</span>
          </Button>
          <Button
            v-if="auditRows.length || toolTextReport"
            variant="outline"
            size="xs"
            class="h-6 gap-1 px-2 text-[10px]"
            title="写入工程计划，外部 AI 可直接拉取"
            @click="emit('push-report-plan')"
          >
            <SparklesIcon class="size-3" />
            <span>记入计划</span>
          </Button>
          <Button
            v-if="lastScreenshotUrl"
            variant="ghost"
            size="xs"
            class="h-6 px-2 text-[10px]"
            @click="emit('open-capture-tab')"
          >
            大图视口
          </Button>
          <Button
            v-if="hasReportContent"
            variant="ghost"
            size="icon-xs"
            title="弹窗放大查看报告"
            @click="emit('expand-report')"
          >
            <Maximize2Icon class="size-3.5" />
          </Button>
        </div>
      </div>

      <div class="min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
        <div
          v-if="lastScreenshotUrl && (!auditRows.length && !toolTextReport)"
          class="overflow-hidden rounded-xl border border-border/60 bg-background p-2"
        >
          <img :src="lastScreenshotUrl" alt="Unity Capture" class="max-h-72 w-full rounded-lg object-contain" />
          <p class="mt-1.5 text-center text-[11px] text-muted-foreground">{{ screenshotLabel }}</p>
        </div>

        <div
          v-for="(row, idx) in auditRows"
          :key="idx"
          class="flex items-center justify-between gap-2 rounded-xl border px-3 py-2 text-xs"
          :class="row.isSummary ? 'border-primary/30 bg-primary/5' : 'border-border/70 bg-background'"
        >
          <div class="min-w-0">
            <p class="font-semibold">{{ row.name }}</p>
            <p class="mt-0.5 text-muted-foreground">{{ row.detail }}</p>
          </div>
          <Button
            v-if="row.instanceId"
            variant="outline"
            size="xs"
            class="shrink-0 gap-1"
            @click="emit('select-instance', row.instanceId, row.name)"
          >
            <CrosshairIcon class="size-3" />
            <span>Unity 中选中</span>
          </Button>
        </div>

        <pre
          v-if="toolTextReport"
          class="rounded-xl border border-border/60 bg-background p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap"
        >{{ toolTextReport }}</pre>

        <p
          v-if="!hasReportContent"
          class="py-12 text-center text-xs text-muted-foreground"
        >
          点击左侧巡检、测试、选区或抓取按钮，结果会直接汇总在此；发现异常可一键复制给外部 AI 或写入计划
        </p>
      </div>
    </div>
  </div>
</template>
