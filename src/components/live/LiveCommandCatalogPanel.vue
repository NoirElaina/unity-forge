<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Maximize2Icon, PlayIcon, TerminalIcon } from "@lucide/vue";
import type { LiveHierarchyNode } from "@/components/live/livePresets";
import {
  COMMAND_CATEGORIES,
  classifyCommandCategory,
  extractChoicesFromDescription,
  getCommandZhTitle,
  getSuggestedAssetsForParam,
  isQuickCommand,
  isSceneTargetParam,
  type CommandCategory,
} from "@/components/live/unityCommandHelper";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import type {
  UnityAsset,
  UnityCliExecResult,
  UnityCmdParamDef,
  UnityLiveCommandCatalog,
  UnityLiveCommandDef,
} from "@/types/unity";

const props = defineProps<{
  catalog: UnityLiveCommandCatalog | null;
  assets: UnityAsset[];
  hierarchy: LiveHierarchyNode[];
  selectedCmdName: string;
  isConnected: boolean;
  busyAction: string | null;
  lastResult: UnityCliExecResult | null;
}>();

const emit = defineEmits<{
  (e: "update:selectedCmdName", value: string): void;
  (e: "exec-command", cmdName: string, params: Array<{ name: string; value: string }>, label: string): void;
  (e: "expand-receipt"): void;
  (e: "need-hierarchy"): void;
}>();

const cmdQuery = ref("");
const cmdCategory = ref<CommandCategory>("all");
const cmdParamDrafts = ref<Record<string, string>>({});

const filteredCommands = computed(() => {
  const list = props.catalog?.commands ?? [];
  const q = cmdQuery.value.trim().toLowerCase();
  return list
    .filter((c) => {
      if (cmdCategory.value === "all") return true;
      if (cmdCategory.value === "quick") return isQuickCommand(c);
      return classifyCommandCategory(c) === cmdCategory.value;
    })
    .filter((c) => {
      if (!q) return true;
      const zh = getCommandZhTitle(c).toLowerCase();
      return (
        c.name.toLowerCase().includes(q) ||
        zh.includes(q) ||
        c.description.toLowerCase().includes(q)
      );
    });
});

const selectedCommand = computed<UnityLiveCommandDef | null>(() => {
  const list = props.catalog?.commands ?? [];
  return list.find((c) => c.name === props.selectedCmdName) ?? filteredCommands.value[0] ?? null;
});

watch(
  selectedCommand,
  (cmd) => {
    if (!cmd) return;
    const next: Record<string, string> = {};
    let needsHierarchy = false;
    for (const p of cmd.parameters) {
      if (isSceneTargetParam(p)) needsHierarchy = true;
      if (p.default_value !== null && p.default_value !== undefined) {
        next[p.name] = String(p.default_value);
      } else if (p.param_type.toLowerCase() === "boolean") {
        next[p.name] = p.name === "confirm" ? "true" : "false";
      } else {
        next[p.name] = "";
      }
    }
    cmdParamDrafts.value = next;
    if (needsHierarchy && !props.hierarchy.length && props.isConnected) {
      emit("need-hierarchy");
    }
  },
  { immediate: true },
);

const flattenedTargets = computed(() => {
  const out: Array<{ label: string; value: string }> = [];
  const walk = (nodes: LiveHierarchyNode[]) => {
    for (const n of nodes) {
      out.push({
        label: n.instanceId ? `${n.name} (#${n.instanceId})` : n.name || "(GameObject)",
        value: n.instanceId ? String(n.instanceId) : n.hierarchyPath || n.name || "",
      });
      if (Array.isArray(n.children) && n.children.length) walk(n.children);
    }
  };
  walk(props.hierarchy);
  return out.slice(0, 120);
});

const formattedReceipt = computed(() => {
  const r = props.lastResult;
  if (!r) return "";
  if (r.data !== null && r.data !== undefined) {
    try {
      return JSON.stringify(r.data, null, 2);
    } catch {
      return String(r.data);
    }
  }
  return r.raw_stdout || r.raw_stderr || "";
});

function canRunDirect(cmd: UnityLiveCommandDef): boolean {
  return cmd.parameters.every((p) => !p.required);
}

function handleRunForm() {
  const cmd = selectedCommand.value;
  if (!cmd) return;
  const params: Array<{ name: string; value: string }> = [];
  for (const p of cmd.parameters) {
    const val = (cmdParamDrafts.value[p.name] ?? "").trim();
    if (p.required && !val) return;
    if (val !== "") {
      if (p.param_type.endsWith("[]") && !val.startsWith("[")) {
        params.push({ name: p.name, value: JSON.stringify([isNaN(Number(val)) ? val : Number(val)]) });
      } else {
        params.push({ name: p.name, value: val });
      }
    }
  }
  emit("exec-command", cmd.name, params, getCommandZhTitle(cmd));
}

function paramChoices(p: UnityCmdParamDef): string[] {
  return extractChoicesFromDescription(p.description);
}

function assetPickCandidates(p: UnityCmdParamDef) {
  return getSuggestedAssetsForParam(p, props.assets);
}
</script>

<template>
  <div class="grid min-h-0 flex-1 grid-cols-1 gap-3 overflow-hidden lg:grid-cols-[310px_1fr]">
    <!-- 左列表：底层 CLI 指令检索 -->
    <div class="flex min-h-0 flex-col gap-2 overflow-hidden rounded-xl border border-border/60 bg-muted/15 p-2.5">
      <Input v-model="cmdQuery" placeholder="搜命令或中文功能..." class="h-8 shrink-0 text-xs" />

      <div class="flex shrink-0 flex-wrap gap-1">
        <Button
          v-for="cat in COMMAND_CATEGORIES"
          :key="cat.key"
          type="button"
          size="xs"
          :variant="cmdCategory === cat.key ? 'secondary' : 'ghost'"
          class="h-6 px-2 text-[11px]"
          @click="cmdCategory = cat.key"
        >
          {{ cat.label }}
        </Button>
      </div>

      <div class="min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
        <div
          v-for="cmd in filteredCommands"
          :key="cmd.name"
          class="flex items-center justify-between gap-2 rounded-xl border p-2 transition-colors"
          :class="
            selectedCommand?.name === cmd.name
              ? 'border-primary/40 bg-muted'
              : 'border-transparent bg-background/60 hover:bg-muted/70'
          "
        >
          <button
            type="button"
            class="min-w-0 flex-1 text-left"
            @click="emit('update:selectedCmdName', cmd.name)"
          >
            <div class="flex items-center gap-1.5">
              <span class="truncate text-xs font-semibold">{{ getCommandZhTitle(cmd) }}</span>
              <Badge v-if="cmd.is_custom" class="h-4 shrink-0 px-1 text-[9px]">自定义</Badge>
            </div>
            <p class="mt-0.5 truncate font-mono text-[10px] text-muted-foreground">{{ cmd.name }}</p>
          </button>

          <Button
            v-if="canRunDirect(cmd)"
            type="button"
            size="xs"
            variant="secondary"
            class="h-6 shrink-0 gap-1 px-2 text-[10px]"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="emit('exec-command', cmd.name, [], getCommandZhTitle(cmd))"
          >
            <PlayIcon class="size-2.5" />
            <span>跑</span>
          </Button>
        </div>

        <p v-if="!filteredCommands.length" class="py-10 text-center text-xs text-muted-foreground">
          {{ catalog ? "没有匹配的命令" : "待连接 Unity 后加载命令清单" }}
        </p>
      </div>
    </div>

    <!-- 右区：智能参数填写与返回 JSON 回执 -->
    <div class="flex min-h-0 flex-col gap-3 overflow-hidden">
      <div v-if="selectedCommand" class="min-h-0 flex-1 space-y-3 overflow-y-auto pr-1 text-xs">
        <div class="flex flex-wrap items-center justify-between gap-2 rounded-xl bg-muted/40 p-3">
          <div class="min-w-0">
            <div class="flex items-center gap-2">
              <span class="text-sm font-semibold">{{ getCommandZhTitle(selectedCommand) }}</span>
              <Badge variant="outline" class="font-mono text-[10px]">{{ selectedCommand.name }}</Badge>
            </div>
            <p class="mt-1 text-muted-foreground">{{ selectedCommand.description }}</p>
          </div>
          <Button
            size="xs"
            class="shrink-0 gap-1"
            :disabled="!isConnected || Boolean(busyAction)"
            @click="handleRunForm"
          >
            <PlayIcon class="size-3" />
            <span>立即执行</span>
          </Button>
        </div>

        <div v-if="selectedCommand.parameters.length" class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          <div
            v-for="p in selectedCommand.parameters"
            :key="p.name"
            class="space-y-1.5 rounded-xl border border-border/60 bg-muted/20 p-2.5"
          >
            <div class="flex items-center justify-between gap-2">
              <span class="font-mono font-medium">
                {{ p.name }}<span v-if="p.required" class="text-destructive">*</span>
              </span>
              <Badge variant="outline" class="text-[9px]">{{ p.param_type }}</Badge>
            </div>
            <p class="text-[11px] text-muted-foreground">{{ p.description }}</p>

            <div v-if="p.param_type.toLowerCase() === 'boolean'" class="flex gap-1.5 pt-0.5">
              <Button
                type="button"
                size="xs"
                :variant="cmdParamDrafts[p.name] === 'true' ? 'default' : 'outline'"
                @click="cmdParamDrafts[p.name] = 'true'"
              >
                是 (true)
              </Button>
              <Button
                type="button"
                size="xs"
                :variant="cmdParamDrafts[p.name] !== 'true' ? 'default' : 'outline'"
                @click="cmdParamDrafts[p.name] = 'false'"
              >
                否 (false)
              </Button>
            </div>

            <div v-else-if="paramChoices(p).length" class="flex flex-wrap gap-1 pt-0.5">
              <Button
                v-for="opt in paramChoices(p)"
                :key="opt"
                type="button"
                size="xs"
                :variant="cmdParamDrafts[p.name] === opt ? 'default' : 'outline'"
                class="h-6 px-2 font-mono text-[11px]"
                @click="cmdParamDrafts[p.name] = opt"
              >
                {{ opt }}
              </Button>
            </div>

            <template v-else-if="assetPickCandidates(p).length">
              <Select
                :model-value="cmdParamDrafts[p.name]"
                @update:model-value="cmdParamDrafts[p.name] = String($event)"
              >
                <SelectTrigger class="h-7 bg-background font-mono text-xs">
                  <SelectValue placeholder="从工程内选择资产..." />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem
                    v-for="a in assetPickCandidates(p)"
                    :key="a.guid"
                    :value="a.rel_path"
                    class="font-mono text-xs"
                  >
                    {{ a.name }} · {{ a.rel_path }}
                  </SelectItem>
                </SelectContent>
              </Select>
              <Input v-model="cmdParamDrafts[p.name]" class="h-7 bg-background font-mono text-[11px]" />
            </template>

            <template v-else-if="isSceneTargetParam(p) && flattenedTargets.length">
              <Select
                :model-value="cmdParamDrafts[p.name]"
                @update:model-value="cmdParamDrafts[p.name] = String($event)"
              >
                <SelectTrigger class="h-7 bg-background font-mono text-xs">
                  <SelectValue placeholder="从活场景选择物体..." />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem
                    v-for="(item, idx) in flattenedTargets"
                    :key="`${item.value}-${idx}`"
                    :value="item.value"
                    class="font-mono text-xs"
                  >
                    {{ item.label }}
                  </SelectItem>
                </SelectContent>
              </Select>
              <Input v-model="cmdParamDrafts[p.name]" class="h-7 bg-background font-mono text-[11px]" />
            </template>

            <Input
              v-else
              v-model="cmdParamDrafts[p.name]"
              class="h-7 bg-background font-mono text-xs"
              :placeholder="
                p.default_value !== null && p.default_value !== undefined
                  ? String(p.default_value)
                  : '输入参数值...'
              "
            />
          </div>
        </div>
      </div>

      <!-- 回执终端预览 -->
      <div class="flex min-h-36 max-h-[42%] flex-1 flex-col overflow-hidden rounded-xl border border-border/60 bg-muted/30 p-3 font-mono text-[11px]">
        <div class="mb-1.5 flex shrink-0 items-center justify-between gap-2 text-muted-foreground">
          <div class="flex items-center gap-2">
            <TerminalIcon class="size-3.5" />
            <span v-if="lastResult">
              {{ lastResult.command }} · {{ lastResult.success ? "成功" : `退出码 ${lastResult.exit_code}` }} ·
              {{ lastResult.duration_ms }}ms
            </span>
            <span v-else>命令执行回执</span>
          </div>
          <Button
            v-if="lastResult"
            variant="ghost"
            size="icon-xs"
            title="弹窗放大查看执行回执"
            @click="emit('expand-receipt')"
          >
            <Maximize2Icon class="size-3.5" />
          </Button>
        </div>
        <div class="min-h-0 flex-1 overflow-y-auto pr-1">
          <p v-for="(err, ei) in lastResult?.errors ?? []" :key="`e-${ei}`" class="text-destructive">{{ err }}</p>
          <pre class="whitespace-pre-wrap break-words text-foreground/90">{{ formattedReceipt }}</pre>
        </div>
      </div>
    </div>
  </div>
</template>
