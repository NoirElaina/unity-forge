<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { FileCode2Icon, FileTextIcon, PlusIcon, RefreshCwIcon, Trash2Icon } from "@lucide/vue";
import MarkdownEditor from "@/components/MarkdownEditor.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { useKnowledgeLinks } from "@/composables/useKnowledgeLinks";
import { useWorkbench } from "@/composables/useWorkbench";
import type { RoadmapTask } from "@/types/unity";

const {
  project,
  activeView,
  activeDocId,
  saveRoadmap,
  saveDoc,
  deleteDoc,
  openInspector,
  navigateToRef,
  notify,
} = useWorkbench();

const { extractOutboundRefs, getBacklinksForDoc } = useKnowledgeLinks();

const docDraft = ref("");
const docSaving = ref(false);
const newDocDialogOpen = ref(false);
const newDocFilename = ref("");
const newDocTemplateKey = ref("gdd");

const DOC_TEMPLATES: Record<string, { label: string; defaultName: string; content: string }> = {
  readme: {
    label: "项目 README.md",
    defaultName: "README.md",
    content: "# 项目说明 (README)\n\n## 游戏简介\n一句话描述你的核心玩法与风格。\n\n## 开发进度\n- [ ] 完成核心战斗原型\n\n## 目录约定\n- `Assets/`：工程核心资产\n- `.devhub/docs/`：研发设计与系统文档\n",
  },
  gdd: {
    label: "GDD 核心玩法",
    defaultName: "01_GDD_核心循环.md",
    content: "# 核心玩法设计 (GDD)\n\n## 核心循环\n1. 探索与触发战斗\n2. 收集资源 / 装备强化\n\n## 待办拆解\n- [ ] 确定核心角色操作手感\n",
  },
  spec: {
    label: "系统规格书",
    defaultName: "02_系统规格说明.md",
    content: "# 系统规格说明书\n\n## 关联脚本与配置\n- 驱动数据：可通过上方「@ 引用资产」插入 SO\n\n## 验收标准\n- [ ] 完成基础功能联调\n",
  },
  bug: {
    label: "Bug 复盘笔记",
    defaultName: "03_问题复盘.md",
    content: "# 问题排查与复盘\n\n## 现象描述\n\n## 根因与修复计划\n- [ ] 定位问题预制体并修复\n",
  },
  devlog: {
    label: "Devlog 日志",
    defaultName: "Devlog_开发日志.md",
    content: "# 开发日志 (Devlog)\n\n## 本次进展\n- 推进了核心功能迭代\n\n## 下一步计划\n- [ ] 整理阶段待办任务\n",
  },
};

const currentDoc = computed(() => {
  if (!project.value) return null;
  return project.value.docs.find((d) => d.id === activeDocId.value) ?? project.value.docs[0] ?? null;
});

const hasRootReadme = computed(() => Boolean(project.value?.docs.some((d) => d.is_root_readme)));
const isDocDirty = computed(() => Boolean(currentDoc.value && docDraft.value !== currentDoc.value.content));

watch(
  currentDoc,
  (doc) => {
    docDraft.value = doc?.content ?? "";
  },
  { immediate: true },
);

const docRefs = computed(() => extractOutboundRefs(docDraft.value));

const docBacklinks = computed(() =>
  currentDoc.value ? getBacklinksForDoc(currentDoc.value) : { docs: [], tasks: [] },
);

async function createRootReadme() {
  if (!project.value) return;
  const tpl = DOC_TEMPLATES.readme.content.replace("# 项目说明 (README)", `# ${project.value.name}`);
  await saveDoc("README.md", tpl);
}

function openNewDocModal() {
  newDocTemplateKey.value = "gdd";
  newDocFilename.value = `0${(project.value?.docs.length ?? 0) + 1}_GDD_核心循环.md`;
  newDocDialogOpen.value = true;
}

function selectDocTemplate(key: string) {
  newDocTemplateKey.value = key;
  newDocFilename.value = DOC_TEMPLATES[key].defaultName;
}

async function submitNewDoc() {
  const tpl = DOC_TEMPLATES[newDocTemplateKey.value] ?? DOC_TEMPLATES.gdd;
  let name = (newDocFilename.value.trim() || tpl.defaultName).replace(/\\/g, "/");
  if (!name.toLowerCase().endsWith(".md")) name += ".md";
  const relPath = name.toLowerCase() === "readme.md" ? "README.md" : `.devhub/docs/${name.split("/").pop()}`;
  newDocDialogOpen.value = false;
  await saveDoc(relPath, tpl.content);
}

async function syncCheckboxesToRoadmap() {
  if (!project.value) return;
  const lines = docDraft.value
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.startsWith("- [ ] "));
  if (!lines.length) {
    notify("当前文档没有 - [ ] 待办行");
    return;
  }
  const existingTitles = new Set(project.value.roadmap.map((t) => t.title));
  const additions: RoadmapTask[] = [];
  for (const line of lines) {
    const title = line.slice(6).trim();
    if (title && !existingTitles.has(title)) {
      additions.push({
        id: Date.now() + additions.length,
        milestone: "M1 核心战斗",
        title,
        status: "todo",
        tag: "",
        ref_kind: "doc",
        ref_id: currentDoc.value?.rel_path ?? "",
        done: false,
      });
    }
  }
  if (!additions.length) {
    notify("文档内待办均已在工作流中");
    return;
  }
  await saveRoadmap([...additions, ...project.value.roadmap]);
  notify(`已同步 ${additions.length} 条待办至工作流`);
}

async function saveCurrentDoc() {
  if (!currentDoc.value) return;
  docSaving.value = true;
  try {
    await saveDoc(currentDoc.value.rel_path, docDraft.value);
  } finally {
    docSaving.value = false;
  }
}
</script>

<template>
  <div v-if="project" class="grid h-full min-h-0 grid-cols-1 gap-4 overflow-hidden lg:grid-cols-[260px_1fr]">
    <!-- 左栏：工程文档导航 + 活引用校验证书 -->
    <Card size="sm" class="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
      <CardHeader class="shrink-0">
        <CardTitle>文档目录</CardTitle>
        <CardDescription>README · ROADMAP · .devhub/docs</CardDescription>
        <CardAction>
          <Button variant="outline" size="xs" @click="openNewDocModal">
            <PlusIcon class="size-3.5" />
            <span>新建</span>
          </Button>
        </CardAction>
      </CardHeader>

      <CardContent class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
        <div class="min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
          <button
            v-for="d in project.docs"
            :key="d.id"
            type="button"
            class="flex w-full min-w-0 items-center gap-2.5 rounded-2xl border px-3 py-2.5 text-left transition-colors"
            :class="
              currentDoc?.id === d.id
                ? 'border-primary/40 bg-muted'
                : 'border-transparent bg-muted/40 hover:bg-muted/70'
            "
            @click="activeDocId = d.id"
          >
            <FileCode2Icon v-if="d.rel_path === '.devhub/ROADMAP.md'" class="size-3.5 shrink-0 text-primary" />
            <FileTextIcon v-else class="size-3.5 shrink-0 text-muted-foreground" />
            <div class="min-w-0 flex-1">
              <p class="truncate text-xs font-semibold">{{ d.title }}</p>
              <p class="truncate font-mono text-[10px] text-muted-foreground">{{ d.rel_path }}</p>
            </div>
            <Badge v-if="d.is_root_readme" variant="outline" class="shrink-0 text-[10px]">根目录</Badge>
            <Badge v-else-if="d.rel_path === '.devhub/ROADMAP.md'" variant="secondary" class="shrink-0 text-[10px]">
              工作流
            </Badge>
          </button>

          <Button v-if="!hasRootReadme" variant="outline" size="xs" class="mt-2 w-full" @click="createRootReadme">
            <PlusIcon class="size-3" />
            <span>创建根目录 README.md</span>
          </Button>
        </div>

        <div
          v-if="docRefs.length || docBacklinks.docs.length || docBacklinks.tasks.length"
          class="max-h-52 shrink-0 space-y-2.5 overflow-y-auto border-t border-border/60 pt-2.5"
        >
          <div v-if="docRefs.length" class="space-y-1.5">
            <p class="text-[11px] font-medium text-muted-foreground">出链校验 ({{ docRefs.length }})</p>
            <div class="flex flex-wrap gap-1.5">
              <Button
                v-for="(r, idx) in docRefs"
                :key="idx"
                :variant="r.ok ? 'secondary' : 'destructive'"
                size="xs"
                class="h-6 font-mono text-[10px]"
                @click="openInspector(r.kind, r.target)"
              >
                {{ r.ok ? "✓" : "✕ 失效" }} {{ r.label }}
              </Button>
            </div>
          </div>

          <div v-if="docBacklinks.docs.length || docBacklinks.tasks.length" class="space-y-1.5">
            <p class="text-[11px] font-medium text-muted-foreground">
              反向引用 Backlinks ({{ docBacklinks.docs.length + docBacklinks.tasks.length }})
            </p>
            <div class="space-y-1">
              <button
                v-for="bl in docBacklinks.docs"
                :key="bl.doc.id"
                type="button"
                class="w-full rounded-lg border border-border/50 bg-muted/30 px-2 py-1.5 text-left text-[11px] transition-colors hover:bg-muted/70"
                @click="navigateToRef('doc', bl.doc.rel_path)"
              >
                <p class="truncate font-medium text-foreground">[[{{ bl.doc.title }}]]</p>
                <p v-if="bl.excerpt" class="truncate font-mono text-[10px] text-muted-foreground">{{ bl.excerpt }}</p>
              </button>
              <button
                v-for="tk in docBacklinks.tasks"
                :key="tk.id"
                type="button"
                class="flex w-full items-center justify-between gap-2 rounded-lg border border-border/50 bg-muted/30 px-2 py-1 text-left text-[11px] hover:bg-muted/70"
                @click="activeView = 'workflow'"
              >
                <span class="truncate">{{ tk.title }}</span>
                <Badge variant="outline" class="shrink-0 text-[9px]">
                  {{ tk.done ? "完成" : tk.status === "doing" ? "焦点" : tk.status === "review" ? "联调" : "待办" }}
                </Badge>
              </button>
            </div>
          </div>
        </div>
      </CardContent>
    </Card>

    <!-- 右栏：全幅 README / Markdown 编辑器 -->
    <Card size="sm" class="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
      <CardHeader class="shrink-0">
        <CardTitle class="truncate">
          {{ currentDoc ? currentDoc.rel_path : "README 与研发文档" }}
        </CardTitle>
        <CardDescription>支持直接编辑 README.md、ROADMAP.md（保存即双向同步工作流）与研发文档</CardDescription>
        <CardAction>
          <div class="flex items-center gap-1.5">
            <Button
              v-if="currentDoc && currentDoc.rel_path !== '.devhub/ROADMAP.md'"
              variant="ghost"
              size="xs"
              @click="syncCheckboxesToRoadmap"
            >
              <RefreshCwIcon class="size-3.5" />
              <span>同步 [ ] 到工作流</span>
            </Button>
            <Button
              v-if="currentDoc && !currentDoc.is_root_readme && currentDoc.rel_path !== '.devhub/ROADMAP.md'"
              variant="ghost"
              size="icon-xs"
              title="删除此文档"
              @click="deleteDoc(currentDoc.rel_path)"
            >
              <Trash2Icon class="size-3.5 text-muted-foreground" />
            </Button>
          </div>
        </CardAction>
      </CardHeader>

      <CardContent class="flex min-h-0 flex-1 flex-col overflow-hidden">
        <div v-if="!currentDoc" class="flex flex-1 flex-col items-center justify-center gap-3 text-center">
          <FileTextIcon class="size-8 text-muted-foreground/40" />
          <p class="text-sm text-muted-foreground">当前工程暂无 README.md 或研发文档</p>
          <div class="flex gap-2">
            <Button size="sm" @click="createRootReadme">创建项目 README.md</Button>
            <Button variant="outline" size="sm" @click="openNewDocModal">从模板新建文档</Button>
          </div>
        </div>

        <MarkdownEditor
          v-else
          v-model="docDraft"
          class="min-h-0 flex-1"
          :filename="currentDoc.rel_path"
          :saving="docSaving"
          :dirty="isDocDirty"
          @save="saveCurrentDoc"
        />
      </CardContent>
    </Card>

    <!-- 从模板新建文档弹窗 -->
    <Dialog v-model:open="newDocDialogOpen">
      <DialogContent>
        <DialogHeader>
          <DialogTitle>新建研发文档</DialogTitle>
          <DialogDescription>选择适合游戏开发的模板，保存在 .devhub/docs/ 或根目录 README.md</DialogDescription>
        </DialogHeader>
        <div class="space-y-3 py-2">
          <div class="flex flex-wrap gap-2">
            <Button
              v-for="(tpl, key) in DOC_TEMPLATES"
              :key="key"
              type="button"
              size="xs"
              :variant="newDocTemplateKey === key ? 'default' : 'outline'"
              @click="selectDocTemplate(String(key))"
            >
              {{ tpl.label }}
            </Button>
          </div>
          <div class="space-y-1">
            <label class="text-xs text-muted-foreground">文件名 (.md)</label>
            <Input v-model="newDocFilename" placeholder="例如：01_GDD_核心循环.md" @keydown.enter="submitNewDoc" />
          </div>
        </div>
        <DialogFooter>
          <Button type="button" variant="ghost" @click="newDocDialogOpen = false">取消</Button>
          <Button type="button" @click="submitNewDoc">创建并编辑</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>
