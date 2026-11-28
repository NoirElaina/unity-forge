<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { CheckCircle2Icon, CopyIcon, GitMergeIcon, Loader2Icon, SparklesIcon, WrenchIcon } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useWorkbench } from "@/composables/useWorkbench";
import type { GitChange, SemanticDiffResult, SmartMergeStatus } from "@/types/unity";

const open = defineModel<boolean>("open", { default: false });

const { project, diffGitUnityAsset, getSmartMergeStatus, applySmartMergeGitattributes, notify } = useWorkbench();

const selectedFile = ref<GitChange | null>(null);
const diffLoading = ref(false);
const diffResult = ref<SemanticDiffResult | null>(null);
const diffMode = ref<"semantic" | "raw">("semantic");
const mergeStatus = ref<SmartMergeStatus | null>(null);
const applyingAttrs = ref(false);

const changes = computed(() => project.value?.git_changes ?? []);

const CHANGE_BADGE_MAP: Record<string, { label: string; cls: string }> = {
  added: { label: "新增", cls: "border-emerald-500/40 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400" },
  removed: { label: "移除", cls: "border-rose-500/40 bg-rose-500/10 text-rose-600 dark:text-rose-400" },
  modified: { label: "修改", cls: "border-amber-500/40 bg-amber-500/10 text-amber-600 dark:text-amber-400" },
};

async function loadAll() {
  mergeStatus.value = await getSmartMergeStatus();
  const first = changes.value[0] ?? null;
  selectedFile.value = first;
  if (first) {
    await loadDiff(first);
  } else {
    diffResult.value = null;
  }
}

async function loadDiff(g: GitChange) {
  selectedFile.value = g;
  diffLoading.value = true;
  try {
    const res = await diffGitUnityAsset(g.path, g.status);
    diffResult.value = res;
    if (res && !res.is_unity_yaml) {
      diffMode.value = "raw";
    } else {
      diffMode.value = "semantic";
    }
  } finally {
    diffLoading.value = false;
  }
}

watch(open, (val) => {
  if (val && project.value) {
    void loadAll();
  }
});

async function handleApplyGitattributes() {
  applyingAttrs.value = true;
  try {
    mergeStatus.value = await applySmartMergeGitattributes();
  } finally {
    applyingAttrs.value = false;
  }
}

function copyGitConfigCmd() {
  if (!mergeStatus.value?.recommended_git_config) return;
  void navigator.clipboard?.writeText(mergeStatus.value.recommended_git_config);
  notify("已复制 UnityYAMLMerge Git Driver 配置命令");
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="flex h-[78vh] max-w-4xl flex-col overflow-hidden sm:max-w-4xl">
      <DialogHeader class="shrink-0">
        <div class="flex flex-wrap items-center justify-between gap-2 pr-6">
          <div>
            <DialogTitle>Git 语义 Diff 与 SmartMerge 检查</DialogTitle>
            <DialogDescription>将 UnityYAML 变更解析为组件属性树对比，并检查 UnityYAMLMerge 合并驱动配置</DialogDescription>
          </div>
          <Badge variant="secondary" class="font-mono text-xs">{{ changes.length }} 项未提交改动</Badge>
        </div>
      </DialogHeader>

      <!-- SmartMerge 检测与一键配置栏 -->
      <div
        v-if="mergeStatus"
        class="flex shrink-0 flex-wrap items-center justify-between gap-2 rounded-xl border border-border/70 bg-muted/30 px-3 py-2 text-xs"
      >
        <div class="flex flex-wrap items-center gap-2">
          <GitMergeIcon class="size-3.5 text-muted-foreground" />
          <span class="font-medium">Unity SmartMerge:</span>
          <Badge
            :variant="mergeStatus.gitattributes_configured ? 'secondary' : 'outline'"
            class="gap-1 text-[10px]"
          >
            <CheckCircle2Icon v-if="mergeStatus.gitattributes_configured" class="size-3 text-emerald-500" />
            <span>{{ mergeStatus.gitattributes_configured ? ".gitattributes 已就绪" : `缺少 ${mergeStatus.missing_extensions.length} 项后缀规则` }}</span>
          </Badge>
          <Badge :variant="mergeStatus.git_driver_configured ? 'secondary' : 'outline'" class="text-[10px]">
            {{ mergeStatus.git_driver_configured ? "Git Merge Driver 已绑定" : "Git Driver 未绑定" }}
          </Badge>
          <span v-if="mergeStatus.unity_yaml_merge_path" class="hidden font-mono text-[10px] text-muted-foreground lg:inline">
            已检测到本地 UnityYAMLMerge.exe
          </span>
        </div>

        <div class="flex items-center gap-1.5">
          <Button
            v-if="!mergeStatus.gitattributes_configured"
            size="xs"
            variant="outline"
            :disabled="applyingAttrs"
            class="h-6 gap-1 text-[11px]"
            @click="handleApplyGitattributes"
          >
            <WrenchIcon class="size-3" />
            <span>写入 .gitattributes</span>
          </Button>
          <Button
            v-if="!mergeStatus.git_driver_configured"
            size="xs"
            variant="ghost"
            class="h-6 gap-1 text-[11px]"
            @click="copyGitConfigCmd"
          >
            <CopyIcon class="size-3" />
            <span>复制 git config</span>
          </Button>
        </div>
      </div>

      <!-- 主体双栏：左文件列表 · 右语义 Diff 视图 -->
      <div
        v-if="!changes.length"
        class="flex flex-1 flex-col items-center justify-center gap-2 rounded-2xl border border-dashed border-border/70 text-center text-xs text-muted-foreground"
      >
        <SparklesIcon class="size-6 opacity-40" />
        <p>当前工作区干净（无未提交改动）或尚未初始化 Git 仓库</p>
      </div>

      <div v-else class="grid min-h-0 flex-1 grid-cols-1 gap-3 overflow-hidden md:grid-cols-[260px_1fr]">
        <div class="min-h-0 space-y-1.5 overflow-y-auto rounded-xl border border-border/60 bg-muted/20 p-2">
          <button
            v-for="(g, i) in changes"
            :key="i"
            type="button"
            class="flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-xs transition-colors"
            :class="
              selectedFile?.path === g.path
                ? 'bg-background font-medium shadow-xs'
                : 'text-muted-foreground hover:bg-muted/60 hover:text-foreground'
            "
            @click="loadDiff(g)"
          >
            <span class="min-w-0 truncate font-mono text-[11px]">{{ g.path }}</span>
            <Badge variant="outline" class="shrink-0 font-mono text-[10px]">{{ g.status || "M" }}</Badge>
          </button>
        </div>

        <div class="flex min-h-0 flex-col gap-2 overflow-hidden rounded-xl border border-border/60 bg-background p-3">
          <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border/50 pb-2">
            <div class="min-w-0">
              <p class="truncate font-mono text-xs font-semibold">{{ selectedFile?.path }}</p>
              <p class="text-[11px] text-muted-foreground">{{ diffResult?.summary || "等待加载..." }}</p>
            </div>
            <Tabs v-model="diffMode">
              <TabsList class="h-7">
                <TabsTrigger value="semantic" :disabled="!diffResult?.is_unity_yaml" class="px-2 text-[11px]">
                  组件语义 Diff
                </TabsTrigger>
                <TabsTrigger value="raw" class="px-2 text-[11px]">原始 Diff</TabsTrigger>
              </TabsList>
            </Tabs>
          </div>

          <div v-if="diffLoading" class="flex flex-1 items-center justify-center text-xs text-muted-foreground">
            <Loader2Icon class="mr-2 size-4 animate-spin" />
            <span>正在比对 UnityYAML 组件结构...</span>
          </div>

          <div
            v-else-if="diffMode === 'semantic' && diffResult?.is_unity_yaml"
            class="min-h-0 flex-1 space-y-2.5 overflow-y-auto pr-1"
          >
            <div
              v-for="nd in diffResult.node_diffs"
              :key="nd.file_id + nd.change_type"
              class="rounded-xl border border-border/60 bg-muted/20 p-3 text-xs"
            >
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="flex min-w-0 items-center gap-2">
                  <Badge variant="outline" class="text-[10px]" :class="CHANGE_BADGE_MAP[nd.change_type]?.cls">
                    {{ CHANGE_BADGE_MAP[nd.change_type]?.label || nd.change_type }}
                  </Badge>
                  <span class="truncate font-semibold">{{ nd.node_name }}</span>
                  <Badge variant="secondary" class="font-mono text-[10px]">{{ nd.component_kind }}</Badge>
                </div>
                <span class="font-mono text-[10px] text-muted-foreground">#{{ nd.file_id }}</span>
              </div>

              <div v-if="nd.prop_diffs.length" class="mt-2 space-y-1 border-t border-border/40 pt-2">
                <div
                  v-for="pd in nd.prop_diffs"
                  :key="pd.key"
                  class="grid grid-cols-[140px_1fr] items-start gap-2 rounded-lg bg-background/80 px-2.5 py-1.5 font-mono text-[11px]"
                >
                  <span class="truncate text-muted-foreground">{{ pd.key }}</span>
                  <div class="flex flex-wrap items-center gap-1.5 break-all">
                    <span v-if="pd.old_value !== null" class="rounded bg-rose-500/10 px-1 text-rose-600 line-through dark:text-rose-400">
                      {{ pd.old_value }}
                    </span>
                    <span v-if="pd.old_value !== null && pd.new_value !== null" class="text-muted-foreground">→</span>
                    <span v-if="pd.new_value !== null" class="rounded bg-emerald-500/10 px-1 text-emerald-600 dark:text-emerald-400">
                      {{ pd.new_value }}
                    </span>
                  </div>
                </div>
              </div>
            </div>

            <p v-if="!diffResult.node_diffs.length" class="py-12 text-center text-xs text-muted-foreground">
              {{ diffResult.summary }}
            </p>
          </div>

          <pre
            v-else
            class="min-h-0 flex-1 overflow-auto rounded-lg bg-muted/30 p-3 font-mono text-[11px] leading-relaxed text-muted-foreground"
          >{{ diffResult?.raw_diff || "暂无文本差异" }}</pre>
        </div>
      </div>
    </DialogContent>
  </Dialog>
</template>
