<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  CheckIcon,
  CopyIcon,
  FileCode2Icon,
  PlugZapIcon,
  RefreshCwIcon,
  TerminalIcon,
} from "@lucide/vue";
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
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useAgentBridge } from "@/composables/useAgentBridge";
import { useWorkbench } from "@/composables/useWorkbench";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  (e: "update:open", val: boolean): void;
}>();

const {
  project,
  apiConfig,
  notify,
} = useWorkbench();

const {
  agentBridgeInfo,
  refreshAgentBridgeInfo,
  installProjectAgentConfigs,
} = useAgentBridge();

const tab = ref<"bridge" | "local_llm">("bridge");
const copiedKey = ref<string | null>(null);
const busy = ref(false);

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) void refreshAgentBridgeInfo();
  },
  { immediate: true },
);

const mcpConfigSnippet = computed(() => {
  const url = agentBridgeInfo.value?.mcp_url || "http://127.0.0.1:17890/mcp";
  return JSON.stringify(
    {
      mcpServers: {
        "unity-forge-plan": {
          type: "http",
          url,
        },
      },
    },
    null,
    2,
  );
});

const agentPromptSnippet = computed(() => {
  const base = agentBridgeInfo.value?.base_url || "http://127.0.0.1:17890";
  const mcp = agentBridgeInfo.value?.mcp_url || `${base}/mcp`;
  return `你可以直接操作当前项目在 Unity Forge 中的开发计划与设计文档：
1. 若你的环境支持 HTTP MCP：连接 ${mcp}，直接调用 get_project_plan / create_plan_task / update_plan_task / read_or_write_doc。
2. 若使用命令行 / HTTP 请求：
   - 查看全部任务: GET ${base}/api/plan
   - 新建任务: POST ${base}/api/plan/tasks (JSON: {"title":"...","milestone":"M1 核心战斗","status":"todo","tag":"程序"})
   - 推进/完成任务: PATCH ${base}/api/plan/tasks/<id> (JSON: {"status":"doing|review|done"})
   - 读取工程概览与场景/SO: GET ${base}/api/project
无需任何 API Key，修改后会实时同步至 Unity Forge 工作流看板与 .devhub/ROADMAP.md。`;
});

async function copyText(key: string, text: string, label: string) {
  try {
    await navigator.clipboard.writeText(text);
    copiedKey.value = key;
    notify(`已复制${label}`);
    setTimeout(() => {
      if (copiedKey.value === key) copiedKey.value = null;
    }, 1800);
  } catch (err) {
    notify(`复制失败: ${String(err)}`);
  }
}

async function writeConfig(mode: "mcp_json" | "guide") {
  busy.value = true;
  try {
    await installProjectAgentConfigs(mode);
  } finally {
    busy.value = false;
  }
}

function formatClock(ts: number): string {
  if (!ts) return "";
  const d = new Date(ts * 1000);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}:${String(d.getSeconds()).padStart(2, "0")}`;
}
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="flex max-h-[85vh] max-w-3xl flex-col overflow-hidden sm:max-w-3xl">
      <DialogHeader class="shrink-0">
        <DialogTitle class="flex items-center gap-2">
          <PlugZapIcon class="size-4 text-primary" />
          <span>外部 AI 协作接口（MCP & REST）</span>
          <Badge
            variant="outline"
            class="ml-1 gap-1.5 text-[11px]"
            :class="
              agentBridgeInfo?.running
                ? 'border-emerald-500/40 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300'
                : 'border-amber-500/40 text-amber-700'
            "
          >
            <span class="size-1.5 rounded-full" :class="agentBridgeInfo?.running ? 'bg-emerald-500' : 'bg-amber-500'" />
            <span>{{ agentBridgeInfo?.running ? `本地监听 :${agentBridgeInfo.port}` : "启动中" }}</span>
          </Badge>
        </DialogTitle>
        <DialogDescription>
          无需填写任何第三方 API Key。让 Cursor、Claude Code、Codex、Antigravity 等外部 AI 直接读取和更新你的项目计划与文档。
        </DialogDescription>
      </DialogHeader>

      <Tabs v-model="tab" class="shrink-0">
        <TabsList>
          <TabsTrigger value="bridge" class="px-3 text-xs">外部 AI 接入 & 调用实况</TabsTrigger>
          <TabsTrigger value="local_llm" class="px-3 text-xs">可选：内嵌对话模型 Key</TabsTrigger>
        </TabsList>
      </Tabs>

      <div v-if="tab === 'bridge'" class="min-h-0 flex-1 space-y-3 overflow-y-auto pr-1 text-xs">
        <!-- 地址卡片与一键写入工程配置 -->
        <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          <div class="space-y-1.5 rounded-xl border border-border/70 bg-muted/30 p-3">
            <div class="flex items-center justify-between">
              <span class="font-semibold">HTTP REST 计划接口</span>
              <Button
                variant="ghost"
                size="xs"
                class="h-6 gap-1 px-2 text-[11px]"
                @click="copyText('rest', agentBridgeInfo?.base_url || 'http://127.0.0.1:17890', '接口地址')"
              >
                <CheckIcon v-if="copiedKey === 'rest'" class="size-3 text-emerald-500" />
                <CopyIcon v-else class="size-3" />
                <span>复制</span>
              </Button>
            </div>
            <p class="rounded-lg bg-background px-2.5 py-1.5 font-mono text-[11px]">
              {{ agentBridgeInfo?.base_url || "http://127.0.0.1:17890" }}/api/plan
            </p>
            <p class="text-[11px] text-muted-foreground">
              支持 `GET /api/plan`、`POST /api/plan/tasks`、`PATCH /api/plan/tasks/:id`、`DELETE /api/plan/tasks/:id`、`GET /api/docs`、`POST /api/docs/write`
            </p>
          </div>

          <div class="space-y-1.5 rounded-xl border border-border/70 bg-muted/30 p-3">
            <div class="flex items-center justify-between">
              <span class="font-semibold">Streamable HTTP MCP 入口</span>
              <Button
                variant="ghost"
                size="xs"
                class="h-6 gap-1 px-2 text-[11px]"
                @click="copyText('mcp_url', agentBridgeInfo?.mcp_url || 'http://127.0.0.1:17890/mcp', 'MCP 地址')"
              >
                <CheckIcon v-if="copiedKey === 'mcp_url'" class="size-3 text-emerald-500" />
                <CopyIcon v-else class="size-3" />
                <span>复制</span>
              </Button>
            </div>
            <p class="rounded-lg bg-background px-2.5 py-1.5 font-mono text-[11px]">
              {{ agentBridgeInfo?.mcp_url || "http://127.0.0.1:17890/mcp" }}
            </p>
            <p class="text-[11px] text-muted-foreground">
              暴露 6 个 MCP 工具：`get_project_plan`、`create_plan_task`、`update_plan_task`、`delete_plan_task`、`get_project_summary`、`read_or_write_doc`
            </p>
          </div>
        </div>

        <!-- 一键接入工程工具按钮 -->
        <div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border/70 bg-card p-3">
          <div>
            <p class="font-semibold">一键分发给外部 AI（当前工程：{{ project?.name || "未打开" }}）</p>
            <p class="text-[11px] text-muted-foreground">
              写入 `.mcp.json`（保留你原有的其它 MCP 项）或生成 `.devhub/AGENT_PLAN_GUIDE.md` 接口说明文档
            </p>
          </div>
          <div class="flex flex-wrap gap-1.5">
            <Button
              size="xs"
              variant="secondary"
              class="gap-1"
              :disabled="!project || busy"
              @click="writeConfig('mcp_json')"
            >
              <FileCode2Icon class="size-3.5" />
              <span>写入工程 .mcp.json</span>
            </Button>
            <Button
              size="xs"
              variant="outline"
              class="gap-1"
              :disabled="!project || busy"
              @click="writeConfig('guide')"
            >
              <span>生成协作指南 .md</span>
            </Button>
            <Button
              size="xs"
              class="gap-1"
              @click="copyText('prompt', agentPromptSnippet, '外部 AI 接入指令')"
            >
              <CheckIcon v-if="copiedKey === 'prompt'" class="size-3.5" />
              <CopyIcon v-else class="size-3.5" />
              <span>复制 AI 提示词</span>
            </Button>
          </div>
        </div>

        <!-- MCP 配置片段预览 -->
        <div class="space-y-1.5">
          <div class="flex items-center justify-between">
            <span class="font-medium text-muted-foreground">.mcp.json 配置预览（Cursor / Claude Code / Antigravity 通用）</span>
            <Button
              variant="ghost"
              size="xs"
              class="h-6 px-2 text-[11px]"
              @click="copyText('mcp_json', mcpConfigSnippet, '.mcp.json 配置')"
            >
              {{ copiedKey === "mcp_json" ? "已复制" : "复制 JSON" }}
            </Button>
          </div>
          <pre class="overflow-x-auto rounded-xl border border-border/60 bg-muted/40 p-2.5 font-mono text-[11px]">{{ mcpConfigSnippet }}</pre>
        </div>

        <!-- 外部 AI 调用实况日志 -->
        <div class="space-y-1.5">
          <div class="flex items-center justify-between">
            <span class="inline-flex items-center gap-1.5 font-medium text-muted-foreground">
              <TerminalIcon class="size-3.5" />
              <span>外部 AI 实时操作记录（调用后将自动同步至「工作流」面板）</span>
            </span>
            <Button variant="ghost" size="icon-xs" @click="refreshAgentBridgeInfo">
              <RefreshCwIcon class="size-3" />
            </Button>
          </div>
          <div class="max-h-36 space-y-1 overflow-y-auto rounded-xl border border-border/60 bg-muted/20 p-2">
            <div
              v-for="(log, idx) in agentBridgeInfo?.recent_logs ?? []"
              :key="idx"
              class="flex items-center justify-between gap-2 rounded-lg bg-background/80 px-2.5 py-1.5 font-mono text-[11px]"
            >
              <div class="flex min-w-0 items-center gap-1.5">
                <Badge variant="outline" class="h-4 px-1 text-[9px]">{{ log.protocol }}</Badge>
                <span class="font-semibold" :class="log.ok ? 'text-emerald-600 dark:text-emerald-400' : 'text-destructive'">
                  {{ log.action }}
                </span>
                <span class="truncate text-muted-foreground">{{ log.detail }}</span>
              </div>
              <span class="shrink-0 text-[10px] text-muted-foreground">{{ formatClock(log.timestamp_secs) }}</span>
            </div>
            <p v-if="!agentBridgeInfo?.recent_logs?.length" class="py-4 text-center text-[11px] text-muted-foreground">
              等待外部 AI 调用接口……试着把上方提示词发给 Cursor / Claude Code 让它查看并推进你的计划
            </p>
          </div>
        </div>
      </div>

      <!-- 可选内嵌 LLM API 配置（不作为必需项） -->
      <div v-else class="space-y-3 py-2 text-xs">
        <p class="rounded-xl bg-muted/40 p-2.5 text-muted-foreground">
          如果你平时都用外部 AI 客户端通过左侧接口操作计划，这里可以保持留空，完全不影响任何核心功能。
        </p>
        <div class="space-y-1">
          <label class="text-xs text-muted-foreground">Base URL</label>
          <Input v-model="apiConfig.baseUrl" placeholder="https://api.openai.com/v1" />
        </div>
        <div class="space-y-1">
          <label class="text-xs text-muted-foreground">Model</label>
          <Input v-model="apiConfig.model" placeholder="gpt-4o-mini" />
        </div>
        <div class="space-y-1">
          <label class="text-xs text-muted-foreground">API Key</label>
          <Input v-model="apiConfig.apiKey" type="password" placeholder="sk-..." />
        </div>
        <div class="flex justify-end">
          <Button
            size="sm"
            @click="
              emit('update:open', false);
              notify('内嵌模型配置已保存');
            "
          >
            保存并关闭
          </Button>
        </div>
      </div>
    </DialogContent>
  </Dialog>
</template>
