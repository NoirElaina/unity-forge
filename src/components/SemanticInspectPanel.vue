<script setup lang="ts">
import { ref, watch } from "vue";
import { CopyIcon, Loader2Icon, SparklesIcon } from "@lucide/vue";
import SemanticTreeNode from "@/components/SemanticTreeNode.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useWorkbench } from "@/composables/useWorkbench";
import type { SemanticInspectResult } from "@/types/unity";

const props = defineProps<{
  relPath: string;
}>();

const { inspectAssetSemantic, navigateToRef, attachAssetToAi, notify } = useWorkbench();

const mode = ref<"tree" | "ai">("tree");
const loading = ref(false);
const errorMsg = ref<string | null>(null);
const result = ref<SemanticInspectResult | null>(null);

async function loadSemantic(relPath: string) {
  if (!relPath) {
    result.value = null;
    return;
  }
  loading.value = true;
  errorMsg.value = null;
  try {
    result.value = await inspectAssetSemantic(relPath);
  } catch (err) {
    errorMsg.value = String(err);
    result.value = null;
  } finally {
    loading.value = false;
  }
}

watch(
  () => props.relPath,
  (p) => {
    void loadSemantic(p);
  },
  { immediate: true },
);

function copyAiYaml() {
  if (!result.value?.ai_clean_yaml) return;
  void navigator.clipboard?.writeText(result.value.ai_clean_yaml);
  notify("已复制 AI 清洗语义上下文");
}

function handleJumpRef(payload: { kind: string; target: string }) {
  navigateToRef(payload.kind, payload.target);
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col gap-2.5 overflow-hidden">
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
      <div class="flex items-center gap-1.5 text-[11px] text-muted-foreground">
        <template v-if="result?.is_yaml">
          <Badge variant="secondary" class="font-mono text-[10px]">{{ result.object_count }} 个节点对象</Badge>
          <Badge variant="outline" class="font-mono text-[10px]">
            {{ result.raw_lines }} → {{ result.clean_lines }} 行（精简 {{ result.reduction_pct }}%）
          </Badge>
        </template>
        <span v-else-if="loading">正在解析语义树...</span>
      </div>

      <div class="flex items-center gap-1.5">
        <Tabs v-model="mode">
          <TabsList class="h-7">
            <TabsTrigger value="tree" class="px-2 text-[11px]">组件语义树</TabsTrigger>
            <TabsTrigger value="ai" class="px-2 text-[11px]">AI 清洗结构</TabsTrigger>
          </TabsList>
        </Tabs>
        <Button v-if="result?.is_yaml" variant="outline" size="xs" class="h-7 gap-1" @click="copyAiYaml">
          <CopyIcon class="size-3" />
          <span>复制</span>
        </Button>
        <Button v-if="result?.is_yaml" size="xs" class="h-7 gap-1" @click="attachAssetToAi(relPath)">
          <SparklesIcon class="size-3" />
          <span>问 AI</span>
        </Button>
      </div>
    </div>

    <div v-if="loading" class="flex flex-1 items-center justify-center text-xs text-muted-foreground">
      <Loader2Icon class="mr-2 size-4 animate-spin" />
      <span>正在解析 GameObject / Component 树...</span>
    </div>

    <div v-else-if="errorMsg" class="flex flex-1 items-center justify-center text-xs text-destructive">
      {{ errorMsg }}
    </div>

    <div
      v-else-if="!result || !result.is_yaml"
      class="flex flex-1 items-center justify-center rounded-xl border border-dashed border-border/60 p-6 text-center text-xs text-muted-foreground"
    >
      {{ result?.ai_clean_yaml || "当前资产不是 Unity Text YAML 格式（仅支持 .prefab / .unity / .asset / .mat 等文本资产）" }}
    </div>

    <div v-else-if="mode === 'tree'" class="min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
      <SemanticTreeNode
        v-for="node in result.tree"
        :key="node.file_id"
        :node="node"
        :depth="0"
        @jump-ref="handleJumpRef"
      />
      <p v-if="!result.tree.length" class="py-10 text-center text-xs text-muted-foreground">
        未解析出可显示的层级对象
      </p>
    </div>

    <pre
      v-else
      class="min-h-0 flex-1 overflow-auto rounded-xl border border-border/60 bg-muted/35 p-3 font-mono text-[11px] leading-relaxed text-foreground"
    >{{ result.ai_clean_yaml }}</pre>
  </div>
</template>
