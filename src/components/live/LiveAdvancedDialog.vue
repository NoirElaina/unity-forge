<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Code2Icon, TerminalIcon } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import type { UnityCliExecResult, UnityLiveCommandCatalog, UnityLiveCommandDef } from "@/types/unity";
import { EVAL_PRESETS } from "./livePresets";

const props = defineProps<{
  open: boolean;
  catalog: UnityLiveCommandCatalog | null;
  busyAction: string | null;
  lastResult: UnityCliExecResult | null;
  onExecCommand: (cmd: string, params: Array<{ name: string; value: string }>, label?: string) => Promise<unknown>;
}>();

const emit = defineEmits<{
  (e: "update:open", val: boolean): void;
}>();

const mode = ref<"eval" | "command">("eval");
const query = ref("");
const selectedCmdName = ref("editor status");
const paramDrafts = ref<Record<string, string>>({});
const evalCode = ref(EVAL_PRESETS[0].code);
const evalTimeoutSec = ref("15");

const usesScriptEvalV1 = computed(() =>
  Boolean(props.catalog?.commands.some((c) => c.name === "script eval")),
);

const filteredCommands = computed(() => {
  const list = props.catalog?.commands ?? [];
  const q = query.value.trim().toLowerCase();
  if (!q) return list;
  return list.filter(
    (c) =>
      c.name.toLowerCase().includes(q) ||
      c.description.toLowerCase().includes(q) ||
      c.method_name.toLowerCase().includes(q),
  );
});

const selectedCommand = computed<UnityLiveCommandDef | null>(() => {
  const list = props.catalog?.commands ?? [];
  return list.find((c) => c.name === selectedCmdName.value) ?? filteredCommands.value[0] ?? null;
});

watch(
  selectedCommand,
  (cmd) => {
    if (!cmd) return;
    const next: Record<string, string> = {};
    for (const p of cmd.parameters) {
      if (p.default_value !== null && p.default_value !== undefined) {
        next[p.name] = String(p.default_value);
      } else if (p.param_type.toLowerCase() === "boolean") {
        next[p.name] = "false";
      } else {
        next[p.name] = "";
      }
    }
    paramDrafts.value = next;
  },
  { immediate: true },
);

async function runEval() {
  const code = evalCode.value.trim();
  if (!code) return;
  const sec = Math.max(1, Number(evalTimeoutSec.value) || 15);
  const cmdName = usesScriptEvalV1.value ? "script eval" : "eval";
  const timeoutVal = usesScriptEvalV1.value ? String(sec) : String(sec * 1000);
  await props.onExecCommand(
    cmdName,
    [
      { name: "code", value: code },
      { name: "timeout", value: timeoutVal },
    ],
    "C# Live Eval",
  );
}

async function runSelectedCommand() {
  const cmd = selectedCommand.value;
  if (!cmd) return;
  const params: Array<{ name: string; value: string }> = [];
  for (const p of cmd.parameters) {
    const val = (paramDrafts.value[p.name] ?? "").trim();
    if (val !== "") params.push({ name: p.name, value: val });
  }
  await props.onExecCommand(cmd.name, params);
}

function formattedOutput(): string {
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
}
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="flex h-[82vh] max-w-4xl flex-col overflow-hidden sm:max-w-4xl">
      <DialogHeader class="shrink-0">
        <DialogTitle class="flex items-center gap-2">
          <Code2Icon class="size-4 text-primary" />
          <span>开发者底层调试台（命令行 / C# Eval）</span>
        </DialogTitle>
        <DialogDescription>
          常规操作请直接使用主页面按钮；此处保留供高级开发者手写 C# 语句或浏览全部 {{ catalog?.commands.length ?? 0 }} 条原始 RPC。
        </DialogDescription>
      </DialogHeader>

      <Tabs v-model="mode" class="shrink-0">
        <TabsList>
          <TabsTrigger value="eval" class="px-3 text-xs">C# Live Eval</TabsTrigger>
          <TabsTrigger value="command" class="px-3 text-xs">全部底层命令 ({{ catalog?.commands.length ?? 0 }})</TabsTrigger>
        </TabsList>
      </Tabs>

      <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
        <template v-if="mode === 'eval'">
          <div class="flex flex-wrap gap-1.5">
            <Button
              v-for="pre in EVAL_PRESETS"
              :key="pre.id"
              variant="secondary"
              size="xs"
              @click="evalCode = pre.code"
            >
              {{ pre.label }}
            </Button>
          </div>
          <Textarea v-model="evalCode" rows="5" class="font-mono text-xs" />
          <div class="flex items-center justify-between gap-2">
            <div class="flex items-center gap-2 text-xs text-muted-foreground">
              <span>超时(秒)</span>
              <Input v-model="evalTimeoutSec" type="number" class="h-7 w-24 font-mono text-xs" />
            </div>
            <Button size="xs" :disabled="Boolean(busyAction)" @click="runEval">执行 Eval</Button>
          </div>
        </template>

        <div v-else class="grid min-h-0 flex-1 grid-cols-1 gap-3 overflow-hidden md:grid-cols-[260px_1fr]">
          <div class="flex min-h-0 flex-col gap-2 overflow-hidden">
            <Input v-model="query" placeholder="过滤底层命令名..." class="h-8 shrink-0 text-xs" />
            <div class="min-h-0 flex-1 space-y-1 overflow-y-auto pr-1">
              <button
                v-for="c in filteredCommands"
                :key="c.name"
                type="button"
                class="w-full rounded-xl border p-2 text-left text-xs transition-colors"
                :class="selectedCmdName === c.name ? 'border-primary/40 bg-muted' : 'border-transparent bg-muted/35 hover:bg-muted/70'"
                @click="selectedCmdName = c.name"
              >
                <p class="truncate font-mono font-semibold">{{ c.name }}</p>
                <p class="mt-0.5 line-clamp-1 text-[11px] text-muted-foreground">{{ c.description }}</p>
              </button>
            </div>
          </div>

          <div v-if="selectedCommand" class="flex min-h-0 flex-col gap-2.5 overflow-y-auto pr-1 text-xs">
            <div class="rounded-xl bg-muted/40 p-2.5">
              <p class="font-medium">{{ selectedCommand.description }}</p>
              <p v-if="selectedCommand.method_name" class="mt-1 font-mono text-[10px] text-muted-foreground">
                {{ selectedCommand.method_name }}
              </p>
            </div>
            <div v-for="p in selectedCommand.parameters" :key="p.name" class="space-y-1 rounded-xl border border-border/60 p-2.5">
              <div class="flex items-center justify-between">
                <span class="font-mono font-medium">--{{ p.name }} <span v-if="p.required" class="text-destructive">*</span></span>
                <Badge variant="outline" class="text-[9px]">{{ p.param_type }}</Badge>
              </div>
              <Select
                v-if="p.param_type.toLowerCase() === 'boolean'"
                :model-value="paramDrafts[p.name] || 'false'"
                @update:model-value="paramDrafts[p.name] = String($event)"
              >
                <SelectTrigger class="h-7 font-mono text-xs"><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="true" class="text-xs">true</SelectItem>
                  <SelectItem value="false" class="text-xs">false</SelectItem>
                </SelectContent>
              </Select>
              <Input v-else v-model="paramDrafts[p.name]" class="h-7 font-mono text-xs" />
            </div>
            <div class="flex justify-end">
              <Button size="xs" :disabled="Boolean(busyAction)" @click="runSelectedCommand">执行 {{ selectedCommand.name }}</Button>
            </div>
          </div>
        </div>

        <div class="h-36 shrink-0 overflow-auto rounded-xl border border-border/60 bg-muted/30 p-2.5 font-mono text-[11px]">
          <div class="mb-1 flex items-center gap-2 text-muted-foreground">
            <TerminalIcon class="size-3" />
            <span v-if="lastResult">{{ lastResult.command }} · exit {{ lastResult.exit_code }} · {{ lastResult.duration_ms }}ms</span>
            <span v-else>输出预览</span>
          </div>
          <p v-for="(err, i) in lastResult?.errors ?? []" :key="i" class="text-destructive">{{ err }}</p>
          <pre class="whitespace-pre-wrap">{{ formattedOutput() }}</pre>
        </div>
      </div>
    </DialogContent>
  </Dialog>
</template>
