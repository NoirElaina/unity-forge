<script setup lang="ts">
import { computed, ref } from "vue";
import { ClipboardCopyIcon, RefreshCwIcon, SparklesIcon, Trash2Icon } from "@lucide/vue";
import type { LiveConsoleEntry } from "@/components/live/livePresets";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

const props = defineProps<{
  logs: LiveConsoleEntry[];
  counts: { error: number; warn: number; log: number } | null;
  logFilter: "all" | "error" | "warning";
  isConnected: boolean;
  syncing: boolean;
  busyAction: string | null;
}>();

const emit = defineEmits<{
  (e: "update:logFilter", value: "all" | "error" | "warning"): void;
  (e: "refresh"): void;
  (e: "clear"): void;
  (e: "copy-entry", entry: LiveConsoleEntry): void;
  (e: "copy-all-errors"): void;
  (e: "push-entry-plan", entry: LiveConsoleEntry): void;
}>();

const searchQuery = ref("");
const expandedIdx = ref<number | null>(null);

function levelText(item: LiveConsoleEntry): string {
  return (item.level || item.logType || item.severity || item.type || "").toLowerCase();
}

function isErrorEntry(item: LiveConsoleEntry): boolean {
  const s = levelText(item);
  return s.includes("err") || s.includes("exc") || s.includes("assert");
}

function isWarnEntry(item: LiveConsoleEntry): boolean {
  return levelText(item).includes("warn");
}

const summary = computed(() => {
  let errors = 0;
  let warnings = 0;
  for (const item of props.logs) {
    if (isErrorEntry(item)) errors++;
    else if (isWarnEntry(item)) warnings++;
  }
  return {
    errors: Math.max(errors, props.counts?.error ?? 0),
    warnings: Math.max(warnings, props.counts?.warn ?? 0),
    total: props.logs.length,
  };
});

const filteredLogs = computed(() => {
  const q = searchQuery.value.trim().toLowerCase();
  return props.logs.filter((item) => {
    if (props.logFilter === "error" && !isErrorEntry(item)) return false;
    if (props.logFilter === "warning" && !isWarnEntry(item)) return false;
    if (!q) return true;
    const msg = (item.message || item.condition || "").toLowerCase();
    const stack = (item.stackTrace || "").toLowerCase();
    return msg.includes(q) || stack.includes(q);
  });
});
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-hidden">
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-1.5">
        <Button
          :variant="logFilter === 'all' ? 'secondary' : 'ghost'"
          size="xs"
          @click="emit('update:logFilter', 'all')"
        >
          全部 ({{ summary.total }})
        </Button>
        <Button
          :variant="logFilter === 'error' ? 'secondary' : 'ghost'"
          size="xs"
          :class="summary.errors ? 'text-destructive' : ''"
          @click="emit('update:logFilter', 'error')"
        >
          仅报错 ({{ summary.errors }})
        </Button>
        <Button
          :variant="logFilter === 'warning' ? 'secondary' : 'ghost'"
          size="xs"
          @click="emit('update:logFilter', 'warning')"
        >
          仅警告 ({{ summary.warnings }})
        </Button>
        <Input v-model="searchQuery" placeholder="过滤报错关键词/类名..." class="h-7 w-44 text-xs" />
      </div>

      <div class="flex shrink-0 flex-wrap items-center gap-1.5">
        <Button
          v-if="summary.errors > 0 || filteredLogs.some((l) => isErrorEntry(l))"
          variant="outline"
          size="xs"
          class="gap-1"
          @click="emit('copy-all-errors')"
        >
          <ClipboardCopyIcon class="size-3" />
          <span>复制报错给外部 AI</span>
        </Button>
        <Button
          variant="outline"
          size="xs"
          class="gap-1"
          :disabled="!isConnected || syncing"
          @click="emit('refresh')"
        >
          <RefreshCwIcon class="size-3" :class="{ 'animate-spin': syncing }" />
          <span>刷新</span>
        </Button>
        <Button
          variant="ghost"
          size="xs"
          class="gap-1"
          :disabled="!isConnected || Boolean(busyAction)"
          @click="emit('clear')"
        >
          <Trash2Icon class="size-3" />
          <span>清空</span>
        </Button>
      </div>
    </div>

    <div class="min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
      <div
        v-for="(log, idx) in filteredLogs"
        :key="idx"
        class="rounded-xl border px-3 py-2 text-xs"
        :class="
          isErrorEntry(log)
            ? 'border-destructive/40 bg-destructive/5'
            : isWarnEntry(log)
              ? 'border-amber-500/40 bg-amber-500/5'
              : 'border-border/60 bg-muted/25'
        "
      >
        <div class="flex items-start justify-between gap-2">
          <button
            type="button"
            class="min-w-0 flex-1 text-left font-medium break-all"
            @click="expandedIdx = expandedIdx === idx ? null : idx"
          >
            {{ log.message || log.condition }}
          </button>

          <div class="flex shrink-0 items-center gap-1">
            <Button
              variant="ghost"
              size="xs"
              class="h-5 gap-1 px-1.5 text-[10px]"
              title="复制此条日志与堆栈给外部 AI"
              @click="emit('copy-entry', log)"
            >
              <ClipboardCopyIcon class="size-2.5" />
              <span>复制</span>
            </Button>
            <Button
              v-if="isErrorEntry(log) || isWarnEntry(log)"
              variant="ghost"
              size="xs"
              class="h-5 gap-1 px-1.5 text-[10px]"
              title="推入研发计划供外部 AI 修复"
              @click="emit('push-entry-plan', log)"
            >
              <SparklesIcon class="size-2.5" />
              <span>记计划</span>
            </Button>
            <Badge variant="outline" class="h-5 text-[10px]">
              {{ log.logType || log.level || log.severity || log.type || "Log" }}
            </Badge>
          </div>
        </div>

        <pre
          v-if="log.stackTrace"
          class="mt-1.5 font-mono text-[10px] leading-relaxed whitespace-pre-wrap text-muted-foreground"
          :class="expandedIdx === idx ? '' : 'line-clamp-2'"
        >{{ log.stackTrace }}</pre>
      </div>

      <p v-if="!filteredLogs.length" class="py-12 text-center text-xs text-muted-foreground">
        {{ isConnected ? "当前筛选下暂无 Unity 控制台记录" : "连接 Unity 就绪后同步 Console 报错与警告" }}
      </p>
    </div>
  </div>
</template>
