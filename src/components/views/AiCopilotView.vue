<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { EyeIcon, PaperclipIcon, SendIcon, Trash2Icon, XIcon } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { useWorkbench } from "@/composables/useWorkbench";
import { getAssetTypeBadgeClass, getAssetTypeDotClass } from "@/lib/assetTheme";
import type { SemanticInspectResult } from "@/types/unity";

interface ChatMsg {
  role: "user" | "assistant";
  content: string;
}

const { project, apiConfig, aiContextTargets, inspectAssetSemantic } = useWorkbench();

const messages = ref<ChatMsg[]>([
  {
    role: "assistant",
    content: "你好，我是 Unity Forge 工程助手。配置好右上角 API Key 后，你可以挂载场景/Prefab/SO，我会自动清洗冗长 UnityYAML（保留精简组件树）连同工程索引发给大模型。",
  },
]);
const inputMsg = ref("");
const sending = ref(false);

const pickerOpen = ref(false);
const pickerQuery = ref("");
const previewOpen = ref(false);
const semanticCache = ref<Record<string, SemanticInspectResult>>({});

const quickPrompts = [
  { title: "分析挂载的场景/Prefab 结构", prompt: "请分析当前已挂载的场景或 Prefab 组件挂载是否合理，有无 Missing Script 或命名/耦合隐患？" },
  { title: "检查工程异常与 SO 设计", prompt: "请结合当前工程的异常/孤儿清单及 ScriptableObject 结构，帮我列出优化优先级。" },
];

const selectableYamlAssets = computed(() => {
  if (!project.value) return [];
  const q = pickerQuery.value.trim().toLowerCase();
  return project.value.assets
    .filter((a) => ["Scene", "Prefab", "ScriptableObject", "Material"].includes(a.asset_type))
    .filter((a) => !q || a.name.toLowerCase().includes(q) || a.rel_path.toLowerCase().includes(q))
    .slice(0, 40);
});

watch(
  aiContextTargets,
  async (paths) => {
    for (const p of paths) {
      if (!semanticCache.value[p]) {
        const res = await inspectAssetSemantic(p);
        if (res) {
          semanticCache.value = { ...semanticCache.value, [p]: res };
        }
      }
    }
  },
  { immediate: true },
);

const assembledSemanticContext = computed(() => {
  const blocks: string[] = [];
  for (const p of aiContextTargets.value) {
    const cached = semanticCache.value[p];
    if (cached?.is_yaml) {
      blocks.push(cached.ai_clean_yaml);
    }
  }
  return blocks.join("\n\n");
});

function toggleTarget(relPath: string) {
  if (aiContextTargets.value.includes(relPath)) {
    aiContextTargets.value = aiContextTargets.value.filter((x) => x !== relPath);
  } else {
    aiContextTargets.value = [...aiContextTargets.value, relPath];
  }
}

function buildProjectContext(): string {
  if (!project.value) return "当前尚未加载 Unity 工程。";
  const p = project.value;
  const issues = p.assets.filter((a) => a.status !== "ok").slice(0, 15).map((a) => `${a.rel_path} (${a.status})`).join("; ");
  const sos = p.so_schemas.map((s) => `${s.name}[${s.instances.length}实例: ${s.fields.map((f) => f.key).join(",")}]`).join("; ");
  let ctx = `Unity工程: ${p.name}, 版本: ${p.unity_version}, 资产总数: ${p.assets.length}, 异常/孤儿: ${issues || "无"}, SO结构: ${sos || "无"}`;
  if (assembledSemanticContext.value) {
    ctx += `\n\n以下为通过 UnityYAML 语义清洗后的精准组件树上下文（已剔除 HideFlags 与冗余 fileID）：\n${assembledSemanticContext.value}`;
  }
  return ctx;
}

async function sendPrompt(text?: string) {
  const content = (text ?? inputMsg.value).trim();
  if (!content || sending.value) return;
  if (!text) inputMsg.value = "";
  messages.value.push({ role: "user", content });

  if (!apiConfig.value.apiKey || !apiConfig.value.baseUrl) {
    messages.value.push({
      role: "assistant",
      content: "尚未配置 API Key。请点击右上角「API 设置」填入兼容 OpenAI / DeepSeek / 本地 Ollama 的接口配置后再发起对话。",
    });
    return;
  }

  sending.value = true;
  messages.value.push({ role: "assistant", content: "正在请求模型..." });
  try {
    const url = `${apiConfig.value.baseUrl.replace(/\/$/, "")}/chat/completions`;
    const resp = await fetch(url, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Authorization: `Bearer ${apiConfig.value.apiKey}`,
      },
      body: JSON.stringify({
        model: apiConfig.value.model,
        messages: [
          { role: "system", content: `你是专注 Unity 独立游戏开发的助手。真实工程上下文：\n${buildProjectContext()}` },
          { role: "user", content },
        ],
      }),
    });
    const data = await resp.json();
    const reply = data?.choices?.[0]?.message?.content ?? JSON.stringify(data);
    messages.value[messages.value.length - 1] = { role: "assistant", content: reply };
  } catch (err) {
    messages.value[messages.value.length - 1] = { role: "assistant", content: `API 请求失败：${String(err)}` };
  } finally {
    sending.value = false;
  }
}
</script>

<template>
  <div class="mx-auto flex h-full min-h-0 w-full max-w-4xl flex-col gap-3 overflow-hidden">
    <div class="grid shrink-0 grid-cols-1 gap-3 sm:grid-cols-2">
      <button
        v-for="qp in quickPrompts"
        :key="qp.title"
        type="button"
        class="rounded-2xl border border-border/75 bg-card p-3.5 text-left transition-colors hover:bg-muted/50"
        @click="sendPrompt(qp.prompt)"
      >
        <p class="text-sm font-medium">{{ qp.title }}</p>
        <p class="mt-1 text-xs text-muted-foreground">{{ qp.prompt }}</p>
      </button>
    </div>

    <Card size="sm" class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
      <CardHeader class="shrink-0">
        <CardTitle>AI 工程助手</CardTitle>
        <CardDescription>
          {{
            apiConfig.apiKey
              ? `内嵌模型：${apiConfig.model}`
              : "推荐使用右上角「外部 AI 接口 (MCP/HTTP)」直接驱动你的外部 AI；若需在窗口内对话也可填写可选 Key"
          }}
        </CardDescription>
        <CardAction>
          <div class="flex items-center gap-1.5">
            <Button v-if="project" variant="outline" size="xs" class="gap-1" @click="pickerOpen = true">
              <PaperclipIcon class="size-3.5" />
              <span>挂载组件树 ({{ aiContextTargets.length }})</span>
            </Button>
            <Button v-if="assembledSemanticContext" variant="ghost" size="xs" class="gap-1" @click="previewOpen = true">
              <EyeIcon class="size-3.5" />
              <span>查看清洗语料</span>
            </Button>
            <Button variant="ghost" size="xs" @click="messages.splice(1)">
              <Trash2Icon class="size-3.5" />
              <span>清空</span>
            </Button>
          </div>
        </CardAction>
      </CardHeader>

      <CardContent class="min-h-0 flex-1 overflow-y-auto pr-2">
        <div class="flex flex-col gap-3">
          <div
            v-for="(m, idx) in messages"
            :key="idx"
            class="max-w-[85%] rounded-2xl px-4 py-2.5 text-sm leading-relaxed whitespace-pre-wrap"
            :class="
              m.role === 'user'
                ? 'self-end bg-primary text-primary-foreground'
                : 'self-start bg-muted text-foreground'
            "
          >
            {{ m.content }}
          </div>
        </div>
      </CardContent>

      <CardFooter class="shrink-0 flex-col items-stretch gap-2 border-t border-border/60 pt-2.5">
        <div v-if="aiContextTargets.length" class="flex flex-wrap items-center gap-1.5">
          <span class="text-[11px] text-muted-foreground">已挂载清洗上下文：</span>
          <Badge
            v-for="path in aiContextTargets"
            :key="path"
            variant="secondary"
            class="gap-1 pr-1 font-mono text-[10px]"
          >
            <span>{{ path.split("/").pop() }}</span>
            <span v-if="semanticCache[path]?.is_yaml" class="text-muted-foreground">
              (-{{ semanticCache[path].reduction_pct }}%)
            </span>
            <button type="button" class="rounded p-0.5 hover:bg-background" @click="toggleTarget(path)">
              <XIcon class="size-2.5" />
            </button>
          </Badge>
        </div>

        <div class="flex w-full gap-2">
          <Input
            v-model="inputMsg"
            placeholder="基于当前工程索引或挂载的组件语义树提问..."
            @keydown.enter="sendPrompt()"
          />
          <Button :disabled="sending" @click="sendPrompt()">
            <SendIcon class="size-4" />
          </Button>
        </div>
      </CardFooter>
    </Card>

    <!-- 挂载 Prefab / Scene / SO 语义上下文弹窗 -->
    <Dialog v-model:open="pickerOpen">
      <DialogContent class="max-w-lg">
        <DialogHeader>
          <DialogTitle>挂载 UnityYAML 清洗上下文</DialogTitle>
          <DialogDescription>选择场景、Prefab、SO 或材质，系统会自动剥离 HideFlags 等噪音后发给 AI</DialogDescription>
        </DialogHeader>
        <div class="space-y-2.5 py-1">
          <Input v-model="pickerQuery" placeholder="搜索 Scene、Prefab 或 SO..." />
          <div class="max-h-72 space-y-1.5 overflow-y-auto pr-1">
            <button
              v-for="a in selectableYamlAssets"
              :key="a.guid"
              type="button"
              class="flex w-full items-center justify-between gap-2 rounded-xl border px-3 py-2 text-left text-xs transition-colors"
              :class="
                aiContextTargets.includes(a.rel_path)
                  ? 'border-primary/50 bg-muted font-medium'
                  : 'border-border/50 bg-muted/25 hover:bg-muted/60'
              "
              @click="toggleTarget(a.rel_path)"
            >
              <div class="min-w-0">
                <p class="truncate">{{ a.name }}</p>
                <p class="truncate font-mono text-[10px] text-muted-foreground">{{ a.rel_path }}</p>
              </div>
              <Badge
                variant="outline"
                class="shrink-0 gap-1 text-[10px]"
                :class="aiContextTargets.includes(a.rel_path) ? 'border-primary/40 bg-primary/10 text-primary' : getAssetTypeBadgeClass(a.asset_type)"
              >
                <span
                  v-if="!aiContextTargets.includes(a.rel_path)"
                  class="size-1.5 rounded-full"
                  :class="getAssetTypeDotClass(a.asset_type)"
                />
                <span>{{ aiContextTargets.includes(a.rel_path) ? "已挂载" : a.asset_type }}</span>
              </Badge>
            </button>
          </div>
        </div>
      </DialogContent>
    </Dialog>

    <!-- 清洗后语料预览弹窗 -->
    <Dialog v-model:open="previewOpen">
      <DialogContent class="flex h-[70vh] max-w-2xl flex-col overflow-hidden sm:max-w-2xl">
        <DialogHeader class="shrink-0">
          <DialogTitle>发送给大模型的清洗后语义语料</DialogTitle>
          <DialogDescription>已自动剔除 HideFlags 与无关内部 fileID 并还原 GUID 引用</DialogDescription>
        </DialogHeader>
        <pre class="min-h-0 flex-1 overflow-auto rounded-xl border border-border/60 bg-muted/30 p-3 font-mono text-[11px] leading-relaxed">{{ assembledSemanticContext }}</pre>
      </DialogContent>
    </Dialog>
  </div>
</template>
