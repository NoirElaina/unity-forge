<script setup lang="ts">
import { computed } from "vue";
import {
  AlertTriangleIcon,
  CheckCircle2Icon,
  Code2Icon,
  HammerIcon,
  MonitorIcon,
  PauseIcon,
  PlayIcon,
  PowerIcon,
  RefreshCwIcon,
  SaveIcon,
  SquareIcon,
  XCircleIcon,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type { UnityCliEnvReport } from "@/types/unity";

const props = defineProps<{
  envReport: UnityCliEnvReport | null;
  effectiveProjectPath: string;
  detecting: boolean;
  syncing: boolean;
  busyAction: string | null;
  activeSceneLabel: string;
  currentTimeScale: number;
  qualityLevels: string[];
  currentQualityIdx: number;
  consoleErrors: number;
  consoleWarnings: number;
}>();

const emit = defineEmits<{
  (e: "install-pipeline", upgrade: boolean): void;
  (e: "play-cmd", action: "start" | "pause" | "stop"): void;
  (e: "save-all"): void;
  (e: "recompile"): void;
  (e: "focus-unity"): void;
  (e: "open-unity"): void;
  (e: "close-unity"): void;
  (e: "open-advanced"): void;
  (e: "refresh-detect"): void;
  (e: "takeover-instance", projectPath: string): void;
  (e: "switch-project", projectPath: string): void;
  (e: "set-time-scale", scale: number): void;
  (e: "set-quality", idx: number): void;
  (e: "clear-console"): void;
  (e: "open-logs", filter: "error" | "warning"): void;
}>();

const needsPipelineInstall = computed(
  () =>
    Boolean(props.envReport?.cli_installed) &&
    !props.envReport?.pipeline_in_manifest &&
    !props.envReport?.active_instance?.has_pipeline_package,
);

const needsPipelineUpgrade = computed(
  () =>
    Boolean(props.envReport?.cli_installed) &&
    !needsPipelineInstall.value &&
    !props.envReport?.pipeline_compatible,
);

const otherRunningInstances = computed(() => {
  const cur = props.effectiveProjectPath.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
  return (props.envReport?.running_instances ?? []).filter(
    (inst) => inst.project_path.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase() !== cur,
  );
});

const isConnected = computed(() => Boolean(props.envReport?.can_execute_live_commands));

const summaryStatusText = computed(() => {
  if (props.detecting && !props.envReport) return "正在探测 Unity CLI 与编辑器...";
  const r = props.envReport;
  if (!r) return "等待探测 Unity 环境";
  if (!r.cli_installed) return "未检测到 Unity CLI";
  const cliVer = `CLI v${r.cli_version}`;
  const pipeVer = `Pipeline ${r.active_instance?.pipeline_version || r.pipeline_in_manifest || "未装"}`;
  if (r.active_instance) {
    const pid = r.active_instance.pid > 0 ? `PID ${r.active_instance.pid}` : "已连接";
    return `${r.active_instance.project_name} (${pid}) · ${cliVer} · ${pipeVer}`;
  }
  return `Unity 未启动 · ${cliVer} · ${pipeVer}`;
});
</script>

<template>
  <section class="shrink-0 space-y-2.5 rounded-2xl border border-border/75 bg-card p-3">
    <!-- 1. 紧凑生命线状态与核心播放控制条 -->
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex min-w-0 flex-wrap items-center gap-2">
        <Badge
          variant="outline"
          class="max-w-full gap-1.5 px-2.5 py-1 text-xs"
          :title="envReport?.cli_path || ''"
          :class="
            detecting && !envReport
              ? 'border-border bg-muted/40 text-muted-foreground'
              : isConnected
                ? 'border-emerald-500/40 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300'
                : envReport?.cli_installed
                  ? 'border-amber-500/40 bg-amber-500/10 text-amber-700 dark:text-amber-300'
                  : 'border-destructive/40 bg-destructive/10 text-destructive'
          "
        >
          <RefreshCwIcon v-if="detecting && !envReport" class="size-3.5 shrink-0 animate-spin" />
          <CheckCircle2Icon v-else-if="isConnected" class="size-3.5 shrink-0" />
          <AlertTriangleIcon v-else-if="envReport?.cli_installed" class="size-3.5 shrink-0" />
          <XCircleIcon v-else class="size-3.5 shrink-0" />
          <span class="truncate">{{ summaryStatusText }}</span>
        </Badge>

        <Button
          v-if="needsPipelineInstall"
          size="xs"
          :disabled="Boolean(busyAction)"
          @click="emit('install-pipeline', false)"
        >
          一键安装 Pipeline
        </Button>
        <Button
          v-else-if="needsPipelineUpgrade"
          size="xs"
          :disabled="Boolean(busyAction)"
          @click="emit('install-pipeline', true)"
        >
          升级 Pipeline ({{ envReport?.pipeline_latest_version || "1.0.1" }})
        </Button>
      </div>

      <div class="flex shrink-0 flex-wrap items-center gap-1.5">
        <template v-if="isConnected">
          <Button
            size="xs"
            class="gap-1"
            :disabled="Boolean(busyAction)"
            @click="emit('play-cmd', 'start')"
          >
            <PlayIcon class="size-3" />
            <span>Play</span>
          </Button>
          <Button
            size="xs"
            variant="outline"
            class="gap-1"
            :disabled="Boolean(busyAction)"
            @click="emit('play-cmd', 'pause')"
          >
            <PauseIcon class="size-3" />
            <span>暂停</span>
          </Button>
          <Button
            size="xs"
            variant="outline"
            class="gap-1"
            :disabled="Boolean(busyAction)"
            @click="emit('play-cmd', 'stop')"
          >
            <SquareIcon class="size-3 text-destructive" />
            <span>停止</span>
          </Button>
          <Button
            size="xs"
            variant="outline"
            class="gap-1"
            :disabled="Boolean(busyAction)"
            @click="emit('save-all')"
          >
            <SaveIcon class="size-3" />
            <span>保存</span>
          </Button>
          <Button
            size="xs"
            variant="outline"
            class="gap-1"
            :disabled="Boolean(busyAction)"
            @click="emit('recompile')"
          >
            <HammerIcon class="size-3" />
            <span>编译 C#</span>
          </Button>
          <Button
            size="xs"
            variant="outline"
            class="gap-1"
            :disabled="Boolean(busyAction)"
            @click="emit('focus-unity')"
          >
            <MonitorIcon class="size-3" />
            <span>置顶</span>
          </Button>
        </template>

        <Button
          v-if="!envReport?.active_instance && effectiveProjectPath"
          variant="outline"
          size="xs"
          class="gap-1"
          :disabled="Boolean(busyAction)"
          @click="emit('open-unity')"
        >
          <PlayIcon class="size-3.5" />
          <span>启动 Unity</span>
        </Button>
        <Button
          v-else-if="envReport?.active_instance"
          variant="ghost"
          size="xs"
          class="gap-1 text-destructive hover:text-destructive"
          :disabled="Boolean(busyAction)"
          @click="emit('close-unity')"
        >
          <PowerIcon class="size-3.5" />
          <span>关闭</span>
        </Button>

        <Button variant="outline" size="xs" class="gap-1" @click="emit('open-advanced')">
          <Code2Icon class="size-3.5" />
          <span>手写 Eval</span>
        </Button>

        <Button
          variant="secondary"
          size="xs"
          class="gap-1"
          :disabled="detecting || syncing"
          @click="emit('refresh-detect')"
        >
          <RefreshCwIcon class="size-3.5" :class="{ 'animate-spin': detecting || syncing }" />
          <span>{{ isConnected ? "同步" : "检测" }}</span>
        </Button>
      </div>
    </div>

    <!-- 2. 阻塞 / 其它运行实例提示条 -->
    <div
      v-if="envReport?.blocking_reason || envReport?.active_instance?.safe_mode_errors?.length"
      class="rounded-xl border border-amber-500/40 bg-amber-500/10 px-3 py-1.5 text-xs text-amber-800 dark:text-amber-300"
    >
      {{ envReport?.blocking_reason }}
      <span v-if="needsPipelineUpgrade" class="ml-1 text-[11px] opacity-90">
        （点击右上「升级 Pipeline」后，切回 Unity 窗口触发一次自动导入再点「检测」即可解锁）
      </span>
    </div>

    <div
      v-for="inst in otherRunningInstances"
      :key="inst.project_path"
      class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-blue-500/35 bg-blue-500/10 px-3 py-1.5 text-xs"
    >
      <div class="flex min-w-0 items-center gap-2">
        <Badge variant="outline" class="border-blue-500/40 text-[10px]">运行中实例</Badge>
        <span class="font-semibold">{{ inst.project_name }}</span>
        <span class="truncate font-mono text-[11px] text-muted-foreground">{{ inst.project_path }}</span>
      </div>
      <div class="flex shrink-0 items-center gap-1.5">
        <Button variant="outline" size="xs" @click="emit('takeover-instance', inst.project_path)">仅接管</Button>
        <Button size="xs" @click="emit('switch-project', inst.project_path)">切换工作台</Button>
      </div>
    </div>

    <!-- 3. 内联 4 格实时快控条 -->
    <div class="grid grid-cols-2 gap-2 border-t border-border/60 pt-2.5 lg:grid-cols-4">
      <div class="rounded-xl bg-muted/30 px-2.5 py-2">
        <p class="text-[11px] text-muted-foreground">当前激活场景</p>
        <p class="mt-0.5 truncate text-xs font-semibold">{{ activeSceneLabel }}</p>
      </div>

      <div class="rounded-xl bg-muted/30 px-2.5 py-2">
        <div class="flex items-center justify-between text-[11px] text-muted-foreground">
          <span>运行倍速</span>
          <span class="font-mono">{{ currentTimeScale }}×</span>
        </div>
        <div class="mt-1 flex flex-wrap gap-1">
          <Button
            v-for="s in [0.25, 0.5, 1, 2]"
            :key="s"
            size="xs"
            :variant="Math.abs(currentTimeScale - s) < 0.01 ? 'default' : 'outline'"
            class="h-5 px-1.5 font-mono text-[10px]"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('set-time-scale', s)"
          >
            {{ s }}×
          </Button>
        </div>
      </div>

      <div class="rounded-xl bg-muted/30 px-2.5 py-2">
        <div class="flex items-center justify-between text-[11px] text-muted-foreground">
          <span>画质档位</span>
          <span class="truncate font-mono text-[10px]">{{ qualityLevels[currentQualityIdx] || "-" }}</span>
        </div>
        <div v-if="qualityLevels.length" class="mt-1 flex flex-wrap gap-1">
          <Button
            v-for="(qName, qIdx) in qualityLevels.slice(0, 5)"
            :key="qName"
            size="xs"
            :variant="currentQualityIdx === qIdx ? 'default' : 'outline'"
            class="h-5 px-1.5 text-[10px]"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('set-quality', qIdx)"
          >
            {{ qName }}
          </Button>
        </div>
        <p v-else class="mt-1 text-[10px] text-muted-foreground">连接就绪后同步</p>
      </div>

      <div class="rounded-xl bg-muted/30 px-2.5 py-2">
        <div class="flex items-center justify-between text-[11px] text-muted-foreground">
          <span>Console 监控</span>
          <button
            v-if="isConnected"
            type="button"
            class="text-[10px] text-muted-foreground hover:text-foreground"
            @click="emit('clear-console')"
          >
            清空
          </button>
        </div>
        <div class="mt-1 flex items-center gap-1.5">
          <Button
            variant="outline"
            size="xs"
            class="h-5 px-2 text-[10px]"
            :class="consoleErrors ? 'border-destructive/50 text-destructive' : ''"
            @click="emit('open-logs', 'error')"
          >
            {{ consoleErrors }} 报错
          </Button>
          <Button
            variant="outline"
            size="xs"
            class="h-5 px-2 text-[10px]"
            :class="consoleWarnings ? 'border-amber-500/50 text-amber-600 dark:text-amber-400' : ''"
            @click="emit('open-logs', 'warning')"
          >
            {{ consoleWarnings }} 警告
          </Button>
        </div>
      </div>
    </div>
  </section>
</template>
