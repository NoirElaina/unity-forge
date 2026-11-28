<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { marked } from "marked";
import {
  AtSignIcon,
  BoldIcon,
  CodeIcon,
  Columns2Icon,
  EyeIcon,
  FileCode2Icon,
  Heading1Icon,
  Heading2Icon,
  ItalicIcon,
  LinkIcon,
  ListChecksIcon,
  ListIcon,
  PencilIcon,
  QuoteIcon,
  SaveIcon,
  SparklesIcon,
  TableIcon,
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
import { useWorkbench } from "@/composables/useWorkbench";

const props = defineProps<{
  modelValue: string;
  filename: string;
  saving?: boolean;
  dirty?: boolean;
}>();

const emit = defineEmits<{
  (e: "update:modelValue", val: string): void;
  (e: "save"): void;
}>();

const { project, openInspector } = useWorkbench();

const viewMode = ref<"preview" | "split" | "edit">("preview");
const textareaRef = ref<HTMLTextAreaElement | null>(null);
const previewRef = ref<HTMLElement | null>(null);
const activeHeadingIdx = ref(0);
const showOutline = ref(true);
const refPickerOpen = ref(false);
const refSearch = ref("");

const localText = ref(props.modelValue);

watch(
  () => props.modelValue,
  (val) => {
    if (val !== localText.value) localText.value = val;
  },
);

function updateContent(next: string) {
  localText.value = next;
  emit("update:modelValue", next);
}

const stats = computed(() => {
  const lines = localText.value ? localText.value.split("\n").length : 0;
  const chars = localText.value.length;
  return { lines, chars };
});

interface OutlineHeading {
  level: 1 | 2 | 3;
  text: string;
  charOffset: number;
}

const headings = computed<OutlineHeading[]>(() => {
  const out: OutlineHeading[] = [];
  let inFence = false;
  let offset = 0;
  for (const raw of localText.value.split("\n")) {
    const trimmed = raw.trim();
    if (trimmed.startsWith("```") || trimmed.startsWith("~~~")) {
      inFence = !inFence;
      offset += raw.length + 1;
      continue;
    }
    if (!inFence) {
      const m = trimmed.match(/^(#{1,3})\s+(.+)$/);
      if (m) {
        const cleanText = m[2].replace(/[`*_~]/g, "").replace(/\[([^\]]+)\]\([^)]+\)/g, "$1").trim();
        if (cleanText) {
          out.push({
            level: m[1].length as 1 | 2 | 3,
            text: cleanText,
            charOffset: offset,
          });
        }
      }
    }
    offset += raw.length + 1;
  }
  return out;
});

watch(
  () => props.filename,
  () => {
    activeHeadingIdx.value = 0;
    if (previewRef.value) previewRef.value.scrollTop = 0;
  },
);

function jumpToHeading(idx: number) {
  activeHeadingIdx.value = idx;
  if (previewRef.value) {
    const els = previewRef.value.querySelectorAll("h1, h2, h3");
    const target = els[idx] as HTMLElement | undefined;
    target?.scrollIntoView({ behavior: "smooth", block: "start" });
  }
  const h = headings.value[idx];
  if (h && textareaRef.value && (viewMode.value === "edit" || viewMode.value === "split")) {
    textareaRef.value.focus();
    textareaRef.value.setSelectionRange(h.charOffset, h.charOffset);
  }
}

function onPreviewScroll() {
  const container = previewRef.value;
  if (!container || !headings.value.length) return;
  const topEdge = container.getBoundingClientRect().top + 56;
  const els = container.querySelectorAll("h1, h2, h3");
  let cur = 0;
  for (let i = 0; i < els.length; i++) {
    const rect = els[i].getBoundingClientRect();
    if (rect.top <= topEdge) {
      cur = i;
    } else {
      break;
    }
  }
  activeHeadingIdx.value = cur;
}

const renderedHtml = computed(() => {
  const raw = marked.parse(localText.value || "*暂无内容，切换到编辑或分栏模式开始撰写...*", {
    async: false,
  }) as string;
  return raw
    .replace(/@(asset|so|doc):([^\s<)\]]+)/g, (_, k, t) => {
      return `<button data-ref-kind="${k}" data-ref-target="${t}" class="inline-flex items-center rounded-md bg-secondary px-1.5 py-0.5 font-mono text-xs font-medium text-primary hover:bg-accent cursor-pointer">@${k}:${t}</button>`;
    })
    .replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (_, target, alias) => {
      const display = (alias || target).trim();
      const cleanTarget = target.trim();
      return `<button data-ref-kind="doc" data-ref-target="${cleanTarget}" class="inline-flex items-center gap-1 rounded-md border border-border/70 bg-muted/60 px-1.5 py-0.5 text-xs font-medium text-foreground hover:bg-accent cursor-pointer">[[${display}]]</button>`;
    });
});

function handlePreviewClick(e: MouseEvent) {
  const target = (e.target as HTMLElement).closest("[data-ref-kind]") as HTMLElement | null;
  if (!target) return;
  const kind = target.dataset.refKind as "asset" | "so" | "doc";
  const refTarget = target.dataset.refTarget ?? "";
  openInspector(kind, refTarget);
}

function insertAroundSelection(before: string, after = "", placeholder = "文本") {
  const el = textareaRef.value;
  if (!el) {
    updateContent(localText.value + before + placeholder + after);
    return;
  }
  const start = el.selectionStart ?? localText.value.length;
  const end = el.selectionEnd ?? localText.value.length;
  const selected = localText.value.slice(start, end) || placeholder;
  const next = localText.value.slice(0, start) + before + selected + after + localText.value.slice(end);
  updateContent(next);
  void nextTick(() => {
    el.focus();
    const cursorStart = start + before.length;
    el.setSelectionRange(cursorStart, cursorStart + selected.length);
  });
}

function insertLinePrefix(prefix: string) {
  const el = textareaRef.value;
  if (!el) {
    updateContent(`${localText.value}\n${prefix}`);
    return;
  }
  const start = el.selectionStart ?? localText.value.length;
  const lineStart = localText.value.lastIndexOf("\n", Math.max(0, start - 1)) + 1;
  const next = localText.value.slice(0, lineStart) + prefix + localText.value.slice(lineStart);
  updateContent(next);
  void nextTick(() => {
    el.focus();
    const pos = start + prefix.length;
    el.setSelectionRange(pos, pos);
  });
}

function insertBlock(snippet: string) {
  const el = textareaRef.value;
  if (!el) {
    updateContent(localText.value + "\n" + snippet);
    return;
  }
  const start = el.selectionStart ?? localText.value.length;
  const end = el.selectionEnd ?? localText.value.length;
  const prefix = start > 0 && localText.value[start - 1] !== "\n" ? "\n" : "";
  const next = localText.value.slice(0, start) + prefix + snippet + localText.value.slice(end);
  updateContent(next);
  void nextTick(() => {
    el.focus();
    const pos = start + prefix.length + snippet.length;
    el.setSelectionRange(pos, pos);
  });
}

function insertProjectSummary() {
  if (!project.value) return;
  const p = project.value;
  const soNames = p.so_schemas.map((s) => `\`${s.name}\` (${s.instances.length})`).join("、") || "无";
  const buildScenes =
    p.scenes
      .filter((s) => s.build_enabled)
      .map((s) => `- [#${s.build_index}] @asset:${s.rel_path}`)
      .join("\n") || "- 暂无已启用 Build 场景";
  const block = `## 工程概览（自动生成）

- **Unity 版本**：\`${p.unity_version}\`（${p.serialization_mode}）
- **资产统计**：共 ${p.assets.length} 项资产 · ${p.scenes.length} 个场景
- **ScriptableObject**：${soNames}

### Build 场景列表
${buildScenes}
`;
  if (viewMode.value === "preview") viewMode.value = "split";
  void nextTick(() => insertBlock(block));
}

function onEditorKeydown(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
    e.preventDefault();
    emit("save");
    return;
  }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
    e.preventDefault();
    insertAroundSelection("**", "**", "加粗文本");
    return;
  }
  if (e.key === "Tab") {
    e.preventDefault();
    insertAroundSelection("  ", "", "");
  }
}

const refCandidates = computed(() => {
  if (!project.value) return [];
  const q = refSearch.value.trim().toLowerCase();
  const docItems = project.value.docs.map((d) => ({
    kind: "doc" as const,
    label: d.title,
    sub: d.rel_path,
    token: `[[${d.title}]]`,
  }));
  const soItems = project.value.so_schemas.flatMap((s) =>
    s.instances.map((i) => ({
      kind: "so" as const,
      label: i.id,
      sub: s.name,
      token: `@so:${i.id}`,
    })),
  );
  const assetItems = project.value.assets
    .filter((a) => matchesRefType(a.asset_type))
    .slice(0, 150)
    .map((a) => ({
      kind: "asset" as const,
      label: a.name,
      sub: a.rel_path,
      token: `@asset:${a.rel_path}`,
    }));
  const all = [...docItems, ...soItems, ...assetItems];
  if (!q) return all.slice(0, 24);
  return all.filter((x) => x.label.toLowerCase().includes(q) || x.sub.toLowerCase().includes(q)).slice(0, 24);
});

function matchesRefType(t: string): boolean {
  return ["Prefab", "Scene", "ScriptableObject", "Material", "Script"].includes(t);
}

function pickRefToken(token: string) {
  refPickerOpen.value = false;
  if (viewMode.value === "preview") viewMode.value = "split";
  void nextTick(() => insertAroundSelection(`${token} `, "", ""));
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col gap-3">
    <!-- 顶部编辑工具栏 + 视图切换 -->
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 rounded-xl border border-border/60 bg-muted/25 px-3 py-1.5">
      <div v-if="viewMode !== 'preview'" class="flex flex-wrap items-center gap-0.5">
        <Button type="button" variant="ghost" size="icon-xs" title="一级标题" @click="insertLinePrefix('# ')">
          <Heading1Icon class="size-3.5" />
        </Button>
        <Button type="button" variant="ghost" size="icon-xs" title="二级标题" @click="insertLinePrefix('## ')">
          <Heading2Icon class="size-3.5" />
        </Button>
        <Button type="button" variant="ghost" size="icon-xs" title="加粗 (Ctrl+B)" @click="insertAroundSelection('**', '**', '加粗内容')">
          <BoldIcon class="size-3.5" />
        </Button>
        <Button type="button" variant="ghost" size="icon-xs" title="斜体" @click="insertAroundSelection('*', '*', '斜体内容')">
          <ItalicIcon class="size-3.5" />
        </Button>
        <Button type="button" variant="ghost" size="icon-xs" title="行内代码" @click="insertAroundSelection('`', '`', 'code')">
          <CodeIcon class="size-3.5" />
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="icon-xs"
          title="代码块"
          @click="insertBlock('```csharp\n// code\n```\n')"
        >
          <FileCode2Icon class="size-3.5" />
        </Button>
        <Button type="button" variant="ghost" size="icon-xs" title="无序列表" @click="insertLinePrefix('- ')">
          <ListIcon class="size-3.5" />
        </Button>
        <Button type="button" variant="ghost" size="icon-xs" title="待办复选框" @click="insertLinePrefix('- [ ] ')">
          <ListChecksIcon class="size-3.5" />
        </Button>
        <Button type="button" variant="ghost" size="icon-xs" title="引用" @click="insertLinePrefix('> ')">
          <QuoteIcon class="size-3.5" />
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="icon-xs"
          title="插入表格"
          @click="insertBlock('| 模块 | 说明 | 状态 |\n| --- | --- | --- |\n| 核心玩法 | 待补充 | 进行中 |\n')"
        >
          <TableIcon class="size-3.5" />
        </Button>
        <Button type="button" variant="ghost" size="icon-xs" title="链接" @click="insertAroundSelection('[', '](https://)', '链接名称')">
          <LinkIcon class="size-3.5" />
        </Button>

        <Button
          type="button"
          variant="secondary"
          size="xs"
          class="ml-1 gap-1"
          title="从工程挑选 Asset 或 SO 插入活引用"
          @click="
            refSearch = '';
            refPickerOpen = true;
          "
        >
          <AtSignIcon class="size-3" />
          <span>引用资产</span>
        </Button>

        <Button
          v-if="project"
          type="button"
          variant="ghost"
          size="xs"
          class="gap-1 text-muted-foreground"
          title="自动写入当前工程版本、Build 场景与 SO 摘要"
          @click="insertProjectSummary"
        >
          <SparklesIcon class="size-3" />
          <span>工程摘要</span>
        </Button>
      </div>

      <div v-else class="flex items-center gap-2 text-xs text-muted-foreground">
        <span class="font-medium text-foreground">阅读模式</span>
        <span class="hidden md:inline">点击文内 @asset: / @so: 活引用可检查工程</span>
        <span class="font-mono text-[11px] opacity-75">· {{ stats.lines }} 行 · {{ stats.chars }} 字</span>
      </div>

      <div class="flex items-center gap-2">
        <Badge v-if="dirty" variant="outline" class="border-amber-500/40 text-[11px] text-amber-500">
          未保存
        </Badge>
        <Button
          v-if="headings.length && viewMode === 'preview'"
          type="button"
          variant="ghost"
          size="xs"
          class="hidden text-[11px] text-muted-foreground lg:inline-flex"
          @click="showOutline = !showOutline"
        >
          {{ showOutline ? "隐藏节点流" : "显示节点流" }}
        </Button>
        <Tabs v-model="viewMode">
          <TabsList>
            <TabsTrigger value="preview" class="gap-1 px-2 text-xs">
              <EyeIcon class="size-3" />
              <span>阅读</span>
            </TabsTrigger>
            <TabsTrigger value="split" class="gap-1 px-2 text-xs">
              <Columns2Icon class="size-3" />
              <span>分栏</span>
            </TabsTrigger>
            <TabsTrigger value="edit" class="gap-1 px-2 text-xs">
              <PencilIcon class="size-3" />
              <span>编辑</span>
            </TabsTrigger>
          </TabsList>
        </Tabs>
        <Button v-if="viewMode !== 'preview' || dirty" type="button" size="xs" :disabled="saving" class="gap-1" @click="emit('save')">
          <SaveIcon class="size-3.5" />
          <span>保存</span>
        </Button>
      </div>
    </div>

    <!-- 主编辑 / 预览 + 右侧竖向节点流线 -->
    <div class="flex min-h-0 flex-1 gap-3 overflow-hidden">
      <div
        class="grid min-h-0 flex-1 gap-3 overflow-hidden"
        :class="viewMode === 'split' ? 'grid-cols-1 grid-rows-2 xl:grid-cols-2 xl:grid-rows-1' : 'grid-cols-1'"
      >
        <textarea
          v-if="viewMode === 'edit' || viewMode === 'split'"
          ref="textareaRef"
          :value="localText"
          class="h-full min-h-0 w-full resize-none rounded-2xl border border-border/60 bg-muted/30 p-4 font-mono text-xs leading-6 text-foreground outline-none transition-colors focus:border-ring focus:bg-background"
          placeholder="在此编写 README / 设计文档（支持 Tab 缩进、Ctrl+S 保存、@asset: 与 @so: 活引用）..."
          @input="updateContent(($event.target as HTMLTextAreaElement).value)"
          @keydown="onEditorKeydown"
        />

        <div
          v-if="viewMode === 'preview' || viewMode === 'split'"
          ref="previewRef"
          class="h-full min-h-0 overflow-y-auto rounded-2xl border border-border/60 bg-background/60 p-5"
          @scroll="onPreviewScroll"
        >
          <div
            class="space-y-3 text-sm leading-7 text-muted-foreground [&_blockquote]:border-l-2 [&_blockquote]:border-primary/40 [&_blockquote]:pl-3 [&_code]:rounded [&_code]:bg-muted [&_code]:px-1.5 [&_code]:py-0.5 [&_code]:font-mono [&_code]:text-xs [&_code]:text-foreground [&_h1]:border-b [&_h1]:border-border/50 [&_h1]:pb-2 [&_h1]:text-xl [&_h1]:font-bold [&_h1]:text-foreground [&_h2]:pt-2 [&_h2]:text-base [&_h2]:font-semibold [&_h2]:text-foreground [&_h3]:text-sm [&_h3]:font-semibold [&_h3]:text-foreground [&_hr]:border-border/60 [&_li]:my-1 [&_ol]:list-decimal [&_ol]:pl-5 [&_pre]:overflow-x-auto [&_pre]:rounded-xl [&_pre]:bg-muted [&_pre]:p-3 [&_table]:w-full [&_table]:border-collapse [&_td]:border [&_td]:border-border/60 [&_td]:px-2.5 [&_td]:py-1.5 [&_th]:border [&_th]:border-border/60 [&_th]:bg-muted/50 [&_th]:px-2.5 [&_th]:py-1.5 [&_th]:text-left [&_th]:text-foreground [&_ul]:list-disc [&_ul]:pl-5"
            @click="handlePreviewClick"
            v-html="renderedHtml"
          />
        </div>
      </div>

      <!-- 右侧竖向文档节点流线 -->
      <aside
        v-if="viewMode === 'preview' && showOutline && headings.length"
        class="hidden h-full min-h-0 w-56 shrink-0 flex-col overflow-hidden rounded-2xl border border-border/60 bg-muted/15 px-3.5 py-3 lg:flex"
      >
        <div class="mb-2.5 flex shrink-0 items-center justify-between text-[11px] text-muted-foreground">
          <span class="font-medium text-foreground">文档节点</span>
          <span class="font-mono">{{ headings.length }}</span>
        </div>

        <div class="min-h-0 flex-1 overflow-y-auto pr-1">
          <div class="relative ml-2 space-y-1 border-l border-border/80 pl-3.5">
            <button
              v-for="(h, i) in headings"
              :key="`${i}-${h.text}`"
              type="button"
              class="group relative flex w-full items-start py-1 text-left transition-colors"
              :class="{ 'pl-2.5': h.level === 3, 'pl-1': h.level === 2 }"
              :title="h.text"
              @click="jumpToHeading(i)"
            >
              <span
                class="absolute rounded-full transition-all"
                :class="
                  activeHeadingIdx === i
                    ? '-left-[18.5px] top-2 size-2 bg-primary ring-4 ring-primary/15'
                    : h.level === 1
                      ? '-left-[18px] top-2 size-[7px] border-2 border-foreground/70 bg-background group-hover:border-primary'
                      : h.level === 2
                        ? '-left-[17.5px] top-2 size-1.5 bg-muted-foreground/50 group-hover:bg-foreground'
                        : '-left-[17px] top-[9px] size-1 bg-muted-foreground/35 group-hover:bg-muted-foreground'
                "
              />
              <span
                class="line-clamp-2 leading-snug"
                :class="[
                  activeHeadingIdx === i
                    ? 'font-semibold text-foreground'
                    : 'text-muted-foreground group-hover:text-foreground',
                  h.level === 1 ? 'text-xs font-medium' : h.level === 2 ? 'text-xs' : 'text-[11px]',
                ]"
              >
                {{ h.text }}
              </span>
            </button>
          </div>
        </div>
      </aside>
    </div>

    <!-- 插入工程资产 / SO 引用弹窗 -->
    <Dialog v-model:open="refPickerOpen">
      <DialogContent>
        <DialogHeader>
          <DialogTitle>插入工程资产或 SO 引用</DialogTitle>
          <DialogDescription>选择后将插入 @asset: 或 @so: 活标签，在阅读视图可直接点击查看。</DialogDescription>
        </DialogHeader>
        <div class="space-y-3 py-2">
          <Input v-model="refSearch" placeholder="搜索 Prefab、Scene、SO ID..." />
          <div class="max-h-72 space-y-1.5 overflow-y-auto pr-1">
            <button
              v-for="item in refCandidates"
              :key="item.token"
              type="button"
              class="flex w-full items-center justify-between gap-2 rounded-xl bg-muted/40 px-3 py-2 text-left text-xs hover:bg-muted"
              @click="pickRefToken(item.token)"
            >
              <div class="min-w-0">
                <p class="truncate font-medium">{{ item.label }}</p>
                <p class="truncate font-mono text-[11px] text-muted-foreground">{{ item.sub }}</p>
              </div>
              <Badge variant="outline" class="shrink-0 font-mono text-[10px]">{{ item.kind }}</Badge>
            </button>
            <p v-if="!refCandidates.length" class="py-8 text-center text-xs text-muted-foreground">
              暂无匹配项
            </p>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  </div>
</template>
