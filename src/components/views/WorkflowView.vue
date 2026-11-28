<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import {
  ArrowLeftIcon,
  ArrowRightIcon,
  ArrowUpRightIcon,
  CheckIcon,
  ChevronRightIcon,
  FileCode2Icon,
  LayersIcon,
  PencilIcon,
  PlusIcon,
  SparklesIcon,
  Trash2Icon,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useWorkbench } from "@/composables/useWorkbench";
import type { RoadmapStatus, RoadmapTask } from "@/types/unity";

const {
  project,
  activeView,
  activeDocId,
  saveRoadmap,
  navigateToRef,
  openInspector,
  notify,
} = useWorkbench();

const DISCIPLINES = ["程序", "场景", "SO数值", "资源"] as const;

const TAG_DOT_MAP: Record<string, string> = {
  程序: "bg-sky-500",
  场景: "bg-emerald-500",
  SO数值: "bg-violet-500",
  资源: "bg-amber-500",
};

const selectedMilestone = ref("all");
const deckTab = ref<"todo" | "done" | "all">("todo");
const deckTagFilter = ref("all");
const quickDeckTitle = ref("");
const quickDeckInputRef = ref<HTMLElement | null>(null);
const draggingTaskId = ref<number | null>(null);
const dragOverLane = ref<RoadmapStatus | null>(null);

// 新建 / 编辑弹窗状态（同一表单复用）
const taskDialogOpen = ref(false);
const editingTaskId = ref<number | null>(null);
const formTitle = ref("");
const formMilestone = ref("M1 核心战斗");
const formStatus = ref<RoadmapStatus>("todo");
const formTag = ref("");
const formRef = ref("");
const refQuery = ref("");

const allTasks = computed(() => project.value?.roadmap ?? []);

const milestonePipeline = computed(() => {
  const map = new Map<string, { total: number; done: number; active: number }>();
  for (const t of allTasks.value) {
    const ms = t.milestone || "M1 核心战斗";
    const cur = map.get(ms) ?? { total: 0, done: 0, active: 0 };
    cur.total += 1;
    if (t.done || t.status === "done") cur.done += 1;
    else if (t.status === "doing" || t.status === "review") cur.active += 1;
    map.set(ms, cur);
  }
  return Array.from(map.entries()).map(([name, s]) => ({
    name,
    ...s,
    pct: s.total ? Math.round((s.done / s.total) * 100) : 0,
  }));
});

const overallStats = computed(() => {
  const total = allTasks.value.length;
  const done = allTasks.value.filter((t) => t.done || t.status === "done").length;
  return {
    total,
    done,
    pct: total ? Math.round((done / total) * 100) : 0,
  };
});

const scopedTasks = computed(() =>
  selectedMilestone.value === "all"
    ? allTasks.value
    : allTasks.value.filter((t) => t.milestone === selectedMilestone.value),
);

const doingTasks = computed(() => scopedTasks.value.filter((t) => !t.done && t.status === "doing"));
const reviewTasks = computed(() => scopedTasks.value.filter((t) => !t.done && t.status === "review"));
const todoTasks = computed(() =>
  scopedTasks.value.filter((t) => !t.done && t.status !== "doing" && t.status !== "review"),
);
const doneTasks = computed(() => scopedTasks.value.filter((t) => t.done || t.status === "done"));

const deckTasks = computed(() => {
  const base =
    deckTab.value === "todo"
      ? todoTasks.value
      : deckTab.value === "done"
        ? doneTasks.value
        : scopedTasks.value;
  if (deckTagFilter.value === "all") return base;
  return base.filter((t) => t.tag === deckTagFilter.value);
});

const refSuggestions = computed(() => {
  if (!project.value) return [];
  const q = refQuery.value.trim().toLowerCase();
  const scenes = project.value.scenes.map((s) => ({
    label: s.name,
    sub: s.rel_path,
    token: `@asset:${s.rel_path}`,
    kind: "场景",
  }));
  const sos = project.value.so_schemas.flatMap((sc) =>
    sc.instances.map((i) => ({
      label: i.id,
      sub: `${sc.name} · ${i.rel_path}`,
      token: `@so:${i.id}`,
      kind: "SO",
    })),
  );
  const assets = project.value.assets
    .filter((a) => ["Prefab", "Script", "Material"].includes(a.asset_type))
    .slice(0, 80)
    .map((a) => ({
      label: a.name,
      sub: a.rel_path,
      token: `@asset:${a.rel_path}`,
      kind: a.asset_type,
    }));
  const pool = [...scenes, ...sos, ...assets];
  if (!q) return pool.slice(0, 12);
  return pool.filter((x) => x.label.toLowerCase().includes(q) || x.sub.toLowerCase().includes(q)).slice(0, 12);
});

function parseRefInput(raw: string): { ref_kind: string; ref_id: string } {
  const clean = raw.trim();
  if (!clean) return { ref_kind: "", ref_id: "" };
  if (clean.startsWith("@so:")) return { ref_kind: "so", ref_id: clean.slice(4) };
  if (clean.startsWith("@doc:")) return { ref_kind: "doc", ref_id: clean.slice(5) };
  if (clean.startsWith("@asset:")) return { ref_kind: "asset", ref_id: clean.slice(7) };
  const isSo = Boolean(project.value?.so_schemas.some((s) => s.instances.some((i) => i.id === clean)));
  return { ref_kind: isSo ? "so" : "asset", ref_id: clean };
}

async function moveTaskStatus(task: RoadmapTask, nextStatus: RoadmapStatus) {
  if (!project.value) return;
  const nextDone = nextStatus === "done";
  const next = project.value.roadmap.map((t) =>
    t.id === task.id ? { ...t, status: nextStatus, done: nextDone } : t,
  );
  await saveRoadmap(next);
  const msgMap: Record<RoadmapStatus, string> = {
    doing: "已推入今日焦点",
    review: "已送至待联调验收",
    todo: "已退回阶段卡组",
    done: "已完成",
  };
  notify(`${msgMap[nextStatus]}：${task.title}`);
}

async function toggleTaskDone(task: RoadmapTask) {
  await moveTaskStatus(task, task.done || task.status === "done" ? "todo" : "done");
}

async function removeTask(id: number) {
  if (!project.value) return;
  const next = project.value.roadmap.filter((t) => t.id !== id);
  await saveRoadmap(next);
  notify("已删除任务卡");
}

function openCreateDialog(initialStatus: RoadmapStatus = "todo") {
  editingTaskId.value = null;
  formTitle.value = "";
  formMilestone.value = selectedMilestone.value === "all" ? milestonePipeline.value[0]?.name || "M1 核心战斗" : selectedMilestone.value;
  formStatus.value = initialStatus;
  formTag.value = deckTagFilter.value === "all" ? "程序" : deckTagFilter.value;
  formRef.value = "";
  refQuery.value = "";
  taskDialogOpen.value = true;
}

function openEditDialog(task: RoadmapTask) {
  editingTaskId.value = task.id;
  formTitle.value = task.title;
  formMilestone.value = task.milestone;
  formStatus.value = task.done ? "done" : task.status || "todo";
  formTag.value = task.tag || "";
  formRef.value = task.ref_id ? `@${task.ref_kind || "asset"}:${task.ref_id}` : "";
  refQuery.value = "";
  taskDialogOpen.value = true;
}

async function submitTaskForm() {
  if (!project.value) return;
  const title = formTitle.value.trim();
  if (!title) {
    notify("请输入任务标题");
    return;
  }
  const milestone = formMilestone.value.trim() || "M1 核心战斗";
  const { ref_kind, ref_id } = parseRefInput(formRef.value);
  const done = formStatus.value === "done";

  if (editingTaskId.value !== null) {
    const next = project.value.roadmap.map((t) =>
      t.id === editingTaskId.value
        ? { ...t, title, milestone, status: formStatus.value, tag: formTag.value, ref_kind, ref_id, done }
        : t,
    );
    taskDialogOpen.value = false;
    await saveRoadmap(next);
    notify("已更新任务并同步 ROADMAP.md");
    return;
  }

  const created: RoadmapTask = {
    id: Date.now(),
    milestone,
    title,
    status: formStatus.value,
    tag: formTag.value,
    ref_kind,
    ref_id,
    done,
  };
  taskDialogOpen.value = false;
  await saveRoadmap([created, ...project.value.roadmap]);
  notify("已创建任务并写入 .devhub/ROADMAP.md");
}

async function quickAddToDeck() {
  if (!project.value) return;
  const title = quickDeckTitle.value.trim();
  if (!title) {
    openCreateDialog("todo");
    return;
  }
  quickDeckTitle.value = "";
  const created: RoadmapTask = {
    id: Date.now(),
    milestone: selectedMilestone.value === "all" ? milestonePipeline.value[0]?.name || "M1 核心战斗" : selectedMilestone.value,
    title,
    status: "todo",
    tag: deckTagFilter.value === "all" ? "" : deckTagFilter.value,
    ref_kind: "",
    ref_id: "",
    done: false,
  };
  if (deckTab.value === "done") deckTab.value = "todo";
  await saveRoadmap([created, ...project.value.roadmap]);
  notify("已放入阶段卡组");
}

function onQuickEnter(e: KeyboardEvent) {
  if (e.isComposing) return;
  void quickAddToDeck();
}

async function drawNextTodoToFocus() {
  const candidate = todoTasks.value[0];
  if (!candidate) return;
  await moveTaskStatus(candidate, "doing");
}

function openRoadmapMarkdown() {
  activeDocId.value = ".devhub/ROADMAP.md";
  activeView.value = "docs";
}

function formatRefShort(task: RoadmapTask): string {
  return task.ref_id.split("/").pop() || task.ref_id;
}

const disciplineStats = computed(() =>
  DISCIPLINES.map((tag) => {
    const group = scopedTasks.value.filter((t) => t.tag === tag);
    const done = group.filter((t) => t.done || t.status === "done").length;
    return { tag, total: group.length, active: group.length - done };
  }),
);

function onCardDragStart(e: DragEvent, task: RoadmapTask) {
  draggingTaskId.value = task.id;
  if (e.dataTransfer) {
    e.dataTransfer.effectAllowed = "move";
    e.dataTransfer.setData("text/plain", String(task.id));
  }
}

function onCardDragEnd() {
  draggingTaskId.value = null;
  dragOverLane.value = null;
}

function onLaneDragOver(lane: RoadmapStatus) {
  dragOverLane.value = lane;
}

async function onLaneDrop(lane: RoadmapStatus) {
  const id = draggingTaskId.value;
  draggingTaskId.value = null;
  dragOverLane.value = null;
  if (id === null || !project.value) return;
  const task = project.value.roadmap.find((t) => t.id === id);
  if (!task || task.status === lane) return;
  await moveTaskStatus(task, lane);
}

function onWorkflowKeyDown(e: KeyboardEvent) {
  if (taskDialogOpen.value || e.ctrlKey || e.metaKey || e.altKey) return;
  const el = e.target as HTMLElement | null;
  if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable)) {
    return;
  }
  const key = e.key.toLowerCase();
  if (key === "n" || key === "c") {
    e.preventDefault();
    openCreateDialog("doing");
  } else if (key === "f") {
    e.preventDefault();
    void drawNextTodoToFocus();
  } else if (e.key === "/") {
    e.preventDefault();
    const input = quickDeckInputRef.value?.querySelector("input") ?? (quickDeckInputRef.value as HTMLInputElement | null);
    input?.focus();
  }
}

onMounted(() => window.addEventListener("keydown", onWorkflowKeyDown));
onUnmounted(() => window.removeEventListener("keydown", onWorkflowKeyDown));
</script>

<template>
  <div v-if="project" class="flex h-full min-h-0 flex-col gap-3 overflow-hidden">
    <!-- 顶部：里程碑阶段管道条 -->
    <Card size="sm" class="shrink-0 rounded-2xl shadow-none ring-border/75">
      <CardContent class="flex flex-wrap items-center justify-between gap-3 py-2.5">
        <div class="flex min-w-0 flex-1 items-center gap-1.5 overflow-x-auto pb-0.5">
          <button
            type="button"
            class="flex shrink-0 flex-col gap-1 rounded-2xl border px-3 py-1.5 text-left transition-colors"
            :class="
              selectedMilestone === 'all'
                ? 'border-primary bg-primary text-primary-foreground'
                : 'border-border/70 bg-muted/40 hover:bg-muted'
            "
            @click="selectedMilestone = 'all'"
          >
            <div class="flex items-center gap-2 text-xs font-semibold">
              <span>全部阶段</span>
              <span class="font-mono text-[11px] opacity-80">{{ overallStats.done }}/{{ overallStats.total }}</span>
            </div>
            <Progress :model-value="overallStats.pct" class="h-1 w-24" />
          </button>

          <template v-for="ms in milestonePipeline" :key="ms.name">
            <ChevronRightIcon class="size-3.5 shrink-0 text-muted-foreground/50" />
            <button
              type="button"
              class="flex shrink-0 flex-col gap-1 rounded-2xl border px-3 py-1.5 text-left transition-colors"
              :class="
                selectedMilestone === ms.name
                  ? 'border-primary/60 bg-muted font-medium'
                  : 'border-border/60 bg-background hover:bg-muted/60'
              "
              @click="selectedMilestone = ms.name"
            >
              <div class="flex items-center gap-2 text-xs">
                <span class="max-w-36 truncate font-medium">{{ ms.name }}</span>
                <span class="font-mono text-[11px] text-muted-foreground">{{ ms.done }}/{{ ms.total }}</span>
                <span v-if="ms.active" class="size-1.5 rounded-full bg-primary" title="该阶段有正在推进中的任务" />
              </div>
              <Progress :model-value="ms.pct" class="h-1 w-28" />
            </button>
          </template>
        </div>

        <div class="flex shrink-0 items-center gap-2">
          <Button variant="outline" size="xs" class="gap-1.5" @click="openRoadmapMarkdown">
            <FileCode2Icon class="size-3.5" />
            <span>ROADMAP.md</span>
          </Button>
          <Button size="xs" class="gap-1" @click="openCreateDialog('todo')">
            <PlusIcon class="size-3.5" />
            <span>新建任务</span>
          </Button>
        </div>
      </CardContent>
    </Card>

    <!-- 主体：Codecks 风格左「阶段卡组池」 + 右「今日焦点工作区」 -->
    <div class="grid min-h-0 flex-1 grid-cols-1 gap-4 overflow-hidden lg:grid-cols-[360px_1fr]">
      <!-- 左栏：阶段卡组（Backlog / Done） -->
      <Card size="sm" class="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
        <CardHeader class="shrink-0">
          <CardTitle>阶段卡组</CardTitle>
          <CardDescription>挑选待办推入右侧今日焦点</CardDescription>
          <CardAction>
            <Tabs v-model="deckTab">
              <TabsList>
                <TabsTrigger value="todo" class="px-2 text-xs">待办 {{ todoTasks.length }}</TabsTrigger>
                <TabsTrigger value="done" class="px-2 text-xs">完成 {{ doneTasks.length }}</TabsTrigger>
                <TabsTrigger value="all" class="px-2 text-xs">全部</TabsTrigger>
              </TabsList>
            </Tabs>
          </CardAction>
        </CardHeader>

        <CardContent class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-hidden">
          <div class="flex shrink-0 flex-wrap gap-1">
            <Button
              size="xs"
              :variant="deckTagFilter === 'all' ? 'default' : 'outline'"
              class="h-6 px-2 text-[11px]"
              @click="deckTagFilter = 'all'"
            >
              全学科
            </Button>
            <Button
              v-for="tag in DISCIPLINES"
              :key="tag"
              size="xs"
              :variant="deckTagFilter === tag ? 'default' : 'outline'"
              class="h-6 gap-1 px-2 text-[11px]"
              @click="deckTagFilter = tag"
            >
              <span class="size-1.5 rounded-full" :class="TAG_DOT_MAP[tag]" />
              <span>{{ tag }}</span>
            </Button>
          </div>

          <div ref="quickDeckInputRef" class="flex shrink-0 gap-2">
            <Input
              v-model="quickDeckTitle"
              placeholder="输入新目标，回车入卡组（按 / 聚焦）..."
              class="h-8 text-xs"
              @keydown.enter="onQuickEnter"
            />
            <Button type="button" size="sm" class="h-8 shrink-0" title="添加（空输入打开完整创建框）" @click="quickAddToDeck">
              <PlusIcon class="size-4" />
            </Button>
          </div>

          <div
            class="min-h-0 flex-1 space-y-2 overflow-y-auto rounded-xl pr-1 transition-colors"
            :class="{ 'bg-primary/5 ring-1 ring-primary/30': dragOverLane === 'todo' }"
            @dragover.prevent="onLaneDragOver('todo')"
            @drop="onLaneDrop('todo')"
          >
            <div
              v-for="task in deckTasks"
              :key="task.id"
              draggable="true"
              class="group cursor-grab rounded-2xl border border-border/50 bg-muted/35 p-3 transition-colors hover:bg-muted/65 active:cursor-grabbing"
              :class="{ 'opacity-50': draggingTaskId === task.id }"
              @dragstart="onCardDragStart($event, task)"
              @dragend="onCardDragEnd"
            >
              <div class="flex items-start gap-2.5">
                <Checkbox
                  :model-value="task.done || task.status === 'done'"
                  class="mt-0.5"
                  @update:model-value="toggleTaskDone(task)"
                />
                <div class="min-w-0 flex-1 space-y-1.5">
                  <button
                    type="button"
                    class="w-full text-left text-sm leading-snug font-medium hover:underline"
                    :class="{ 'text-muted-foreground line-through': task.done || task.status === 'done' }"
                    @click="openEditDialog(task)"
                  >
                    {{ task.title }}
                  </button>
                  <div class="flex flex-wrap items-center gap-1.5">
                    <Badge variant="outline" class="text-[10px]">{{ task.milestone }}</Badge>
                    <Badge v-if="task.tag" variant="secondary" class="gap-1 text-[10px]">
                      <span class="size-1.5 rounded-full" :class="TAG_DOT_MAP[task.tag] || 'bg-muted-foreground'" />
                      {{ task.tag }}
                    </Badge>
                    <Badge v-if="task.status === 'doing'" class="text-[10px]">焦点中</Badge>
                    <Badge v-else-if="task.status === 'review'" variant="secondary" class="text-[10px]">待联调</Badge>
                    <Button
                      v-if="task.ref_id"
                      variant="ghost"
                      size="xs"
                      class="h-5 gap-1 px-1.5 font-mono text-[10px] text-muted-foreground hover:text-foreground"
                      title="跳转到对应 Unity 模块"
                      @click="navigateToRef(task.ref_kind || 'asset', task.ref_id)"
                    >
                      <span>{{ formatRefShort(task) }}</span>
                      <ArrowUpRightIcon class="size-2.5" />
                    </Button>
                  </div>
                </div>
              </div>

              <div class="mt-2 flex items-center justify-between border-t border-border/40 pt-2">
                <div class="flex items-center gap-1">
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    class="opacity-70 hover:opacity-100"
                    title="编辑卡片"
                    @click="openEditDialog(task)"
                  >
                    <PencilIcon class="size-3" />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    class="opacity-70 hover:text-destructive hover:opacity-100"
                    title="删除卡片"
                    @click="removeTask(task.id)"
                  >
                    <Trash2Icon class="size-3" />
                  </Button>
                </div>

                <Button
                  v-if="task.status !== 'doing' && !task.done"
                  variant="secondary"
                  size="xs"
                  class="h-6 gap-1 px-2 text-[11px]"
                  @click="moveTaskStatus(task, 'doing')"
                >
                  <span>推入焦点</span>
                  <ArrowRightIcon class="size-3" />
                </Button>
              </div>
            </div>

            <div
              v-if="!deckTasks.length"
              class="flex flex-col items-center justify-center gap-2 py-12 text-center text-xs text-muted-foreground"
            >
              <LayersIcon class="size-6 opacity-40" />
              <p>当前卡组筛选下暂无任务</p>
            </div>
          </div>
        </CardContent>
      </Card>

      <!-- 右栏：今日焦点工作区（正在推进 + 待联调验收） -->
      <Card size="sm" class="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
        <CardHeader class="shrink-0">
          <div class="flex flex-wrap items-center gap-2">
            <CardTitle>今日焦点工作区</CardTitle>
            <Badge variant="secondary" class="font-mono text-[11px]">推进中 {{ doingTasks.length }}</Badge>
            <Badge variant="outline" class="font-mono text-[11px]">待联调 {{ reviewTasks.length }}</Badge>
            <span class="hidden text-[11px] text-muted-foreground xl:inline">
              · N 新建 · F 抽一卡 · 支持拖拽跨栏流转
            </span>
          </div>
          <CardDescription>
            <span class="inline-flex flex-wrap items-center gap-2">
              <span>专注当前手头目标</span>
              <button
                v-for="ds in disciplineStats"
                :key="ds.tag"
                type="button"
                class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] transition-colors hover:bg-muted"
                :class="deckTagFilter === ds.tag ? 'bg-muted font-medium text-foreground' : ''"
                @click="deckTagFilter = deckTagFilter === ds.tag ? 'all' : ds.tag"
              >
                <span class="size-1.5 rounded-full" :class="TAG_DOT_MAP[ds.tag]" />
                <span>{{ ds.tag }} {{ ds.active }}</span>
              </button>
            </span>
          </CardDescription>
          <CardAction>
            <div class="flex items-center gap-2">
              <Button
                v-if="todoTasks.length"
                variant="outline"
                size="xs"
                class="gap-1"
                @click="drawNextTodoToFocus"
              >
                <SparklesIcon class="size-3.5" />
                <span>抽一张待办 (F)</span>
              </Button>
              <Button size="xs" class="gap-1" @click="openCreateDialog('doing')">
                <PlusIcon class="size-3.5" />
                <span>焦点任务 (N)</span>
              </Button>
            </div>
          </CardAction>
        </CardHeader>

        <CardContent class="grid min-h-0 flex-1 grid-cols-1 gap-3 overflow-hidden xl:grid-cols-[1.2fr_0.85fr]">
          <!-- 推进中队列 -->
          <div
            class="flex min-h-0 flex-col overflow-hidden rounded-2xl border bg-muted/20 p-3 transition-colors"
            :class="dragOverLane === 'doing' ? 'border-primary bg-primary/5' : 'border-primary/20'"
            @dragover.prevent="onLaneDragOver('doing')"
            @drop="onLaneDrop('doing')"
          >
            <div class="mb-2.5 flex shrink-0 items-center justify-between">
              <div class="flex items-center gap-2">
                <span class="size-2 rounded-full bg-primary" />
                <span class="text-xs font-semibold">正在推进 ({{ doingTasks.length }})</span>
              </div>
              <span class="text-[11px] text-muted-foreground">拖入此处开始推进</span>
            </div>

            <div class="min-h-0 flex-1 space-y-2.5 overflow-y-auto pr-1">
              <div
                v-for="task in doingTasks"
                :key="task.id"
                draggable="true"
                class="cursor-grab rounded-2xl border border-border/80 bg-card p-3.5 shadow-xs transition-colors hover:border-primary/40 active:cursor-grabbing"
                :class="{ 'opacity-50': draggingTaskId === task.id }"
                @dragstart="onCardDragStart($event, task)"
                @dragend="onCardDragEnd"
              >
                <div class="flex items-start justify-between gap-2">
                  <div class="flex flex-wrap items-center gap-1.5">
                    <Badge variant="outline" class="text-[11px]">{{ task.milestone }}</Badge>
                    <Badge v-if="task.tag" variant="secondary" class="gap-1 text-[11px]">
                      <span class="size-1.5 rounded-full" :class="TAG_DOT_MAP[task.tag] || 'bg-muted-foreground'" />
                      {{ task.tag }}
                    </Badge>
                  </div>
                  <Button variant="ghost" size="icon-xs" title="编辑任务" @click="openEditDialog(task)">
                    <PencilIcon class="size-3.5 text-muted-foreground" />
                  </Button>
                </div>

                <p class="mt-2.5 text-sm leading-snug font-semibold">{{ task.title }}</p>

                <div
                  v-if="task.ref_id"
                  class="mt-2.5 flex items-center justify-between gap-2 rounded-xl bg-muted/50 px-2.5 py-1.5 text-xs"
                >
                  <button
                    type="button"
                    class="min-w-0 truncate text-left font-mono text-[11px] text-muted-foreground hover:text-foreground"
                    @click="openInspector((task.ref_kind as 'asset' | 'so' | 'doc') || 'asset', task.ref_id)"
                  >
                    @{{ task.ref_kind || "asset" }}:{{ task.ref_id }}
                  </button>
                  <Button
                    variant="secondary"
                    size="xs"
                    class="h-6 shrink-0 gap-1 px-2 text-[11px]"
                    @click="navigateToRef(task.ref_kind || 'asset', task.ref_id)"
                  >
                    <span>定位模块</span>
                    <ArrowUpRightIcon class="size-3" />
                  </Button>
                </div>

                <div class="mt-3 flex flex-wrap items-center justify-between gap-2 border-t border-border/50 pt-2.5">
                  <Button
                    variant="ghost"
                    size="xs"
                    class="h-7 gap-1 text-xs text-muted-foreground"
                    @click="moveTaskStatus(task, 'todo')"
                  >
                    <ArrowLeftIcon class="size-3" />
                    <span>退回卡组</span>
                  </Button>
                  <div class="flex items-center gap-1.5">
                    <Button
                      variant="outline"
                      size="xs"
                      class="h-7 gap-1 text-xs"
                      @click="moveTaskStatus(task, 'review')"
                    >
                      <span>送去联调</span>
                      <ArrowRightIcon class="size-3" />
                    </Button>
                    <Button size="xs" class="h-7 gap-1 text-xs" @click="moveTaskStatus(task, 'done')">
                      <CheckIcon class="size-3.5" />
                      <span>完成</span>
                    </Button>
                  </div>
                </div>
              </div>

              <div
                v-if="!doingTasks.length"
                class="flex h-full min-h-40 flex-col items-center justify-center gap-2.5 rounded-2xl border border-dashed border-border/70 p-6 text-center"
              >
                <p class="text-sm font-medium text-muted-foreground">今日焦点队列为空</p>
                <p class="text-xs text-muted-foreground">从左侧阶段卡组「推入焦点」，或直接新建当前专注目标</p>
                <div class="flex gap-2 pt-1">
                  <Button v-if="todoTasks.length" variant="outline" size="xs" @click="drawNextTodoToFocus">
                    抽取下一张待办
                  </Button>
                  <Button size="xs" @click="openCreateDialog('doing')">创建焦点任务</Button>
                </div>
              </div>
            </div>
          </div>

          <!-- 待联调 / 验收队列 -->
          <div
            class="flex min-h-0 flex-col overflow-hidden rounded-2xl border bg-muted/15 p-3 transition-colors"
            :class="dragOverLane === 'review' ? 'border-amber-500 bg-amber-500/5' : 'border-border/60'"
            @dragover.prevent="onLaneDragOver('review')"
            @drop="onLaneDrop('review')"
          >
            <div class="mb-2.5 flex shrink-0 items-center justify-between">
              <div class="flex items-center gap-2">
                <span class="size-2 rounded-full bg-amber-500" />
                <span class="text-xs font-semibold">待联调 / 验收 ({{ reviewTasks.length }})</span>
              </div>
              <span class="text-[11px] text-muted-foreground">拖入待测或实测关闭</span>
            </div>

            <div class="min-h-0 flex-1 space-y-2.5 overflow-y-auto pr-1">
              <div
                v-for="task in reviewTasks"
                :key="task.id"
                draggable="true"
                class="cursor-grab rounded-2xl border border-border/60 bg-card/85 p-3 transition-colors hover:border-border active:cursor-grabbing"
                :class="{ 'opacity-50': draggingTaskId === task.id }"
                @dragstart="onCardDragStart($event, task)"
                @dragend="onCardDragEnd"
              >
                <div class="flex items-center justify-between gap-2">
                  <div class="flex flex-wrap items-center gap-1.5">
                    <Badge variant="outline" class="text-[10px]">{{ task.milestone }}</Badge>
                    <Badge v-if="task.tag" variant="secondary" class="text-[10px]">{{ task.tag }}</Badge>
                  </div>
                  <Button variant="ghost" size="icon-xs" title="编辑" @click="openEditDialog(task)">
                    <PencilIcon class="size-3 text-muted-foreground" />
                  </Button>
                </div>

                <p class="mt-2 text-sm leading-snug font-medium">{{ task.title }}</p>

                <Button
                  v-if="task.ref_id"
                  variant="ghost"
                  size="xs"
                  class="mt-1.5 h-6 max-w-full gap-1 px-1.5 font-mono text-[11px] text-muted-foreground"
                  @click="navigateToRef(task.ref_kind || 'asset', task.ref_id)"
                >
                  <span class="truncate">{{ formatRefShort(task) }}</span>
                  <ArrowUpRightIcon class="size-3 shrink-0" />
                </Button>

                <div class="mt-2.5 flex items-center justify-between gap-2 border-t border-border/40 pt-2">
                  <Button
                    variant="ghost"
                    size="xs"
                    class="h-6 gap-1 px-2 text-[11px] text-muted-foreground"
                    @click="moveTaskStatus(task, 'doing')"
                  >
                    <ArrowLeftIcon class="size-3" />
                    <span>回炉继续</span>
                  </Button>
                  <Button size="xs" variant="secondary" class="h-6 gap-1 px-2 text-[11px]" @click="moveTaskStatus(task, 'done')">
                    <CheckIcon class="size-3" />
                    <span>验收通过</span>
                  </Button>
                </div>
              </div>

              <div
                v-if="!reviewTasks.length"
                class="flex h-full min-h-40 flex-col items-center justify-center gap-1.5 rounded-2xl border border-dashed border-border/50 p-5 text-center text-xs text-muted-foreground"
              >
                <p>暂无待联调项目</p>
                <p class="opacity-80">将「正在推进」中写完的模块送来这里统一实测验收</p>
              </div>
            </div>
          </div>
        </CardContent>
      </Card>
    </div>

    <!-- 新建 / 编辑任务卡弹窗 -->
    <Dialog v-model:open="taskDialogOpen">
      <DialogContent class="max-w-lg">
        <DialogHeader>
          <DialogTitle>{{ editingTaskId !== null ? "编辑工作流卡片" : "新建工作流卡片" }}</DialogTitle>
          <DialogDescription>将按标准 Markdown 分区（## 阶段 / ### 状态）写入 .devhub/ROADMAP.md</DialogDescription>
        </DialogHeader>

        <div class="space-y-3 py-1">
          <div class="space-y-1">
            <label class="text-xs text-muted-foreground">任务目标</label>
            <Input v-model="formTitle" placeholder="例如：优化主角翻滚无敌帧与耐力消耗" @keydown.enter="submitTaskForm" />
          </div>

          <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div class="space-y-1">
              <label class="text-xs text-muted-foreground">所属里程碑阶段</label>
              <Input v-model="formMilestone" placeholder="例如：M1 核心战斗" />
              <div v-if="milestonePipeline.length" class="flex flex-wrap gap-1 pt-1">
                <Button
                  v-for="ms in milestonePipeline"
                  :key="ms.name"
                  type="button"
                  variant="ghost"
                  size="xs"
                  class="h-5 px-1.5 text-[10px]"
                  @click="formMilestone = ms.name"
                >
                  {{ ms.name }}
                </Button>
              </div>
            </div>

            <div class="space-y-1">
              <label class="text-xs text-muted-foreground">状态列</label>
              <div class="grid grid-cols-2 gap-1.5">
                <Button
                  v-for="st in [
                    { key: 'todo', label: '待办卡组' },
                    { key: 'doing', label: '正在推进' },
                    { key: 'review', label: '待联调' },
                    { key: 'done', label: '已完成' },
                  ]"
                  :key="st.key"
                  type="button"
                  size="xs"
                  :variant="formStatus === st.key ? 'default' : 'outline'"
                  @click="formStatus = st.key as RoadmapStatus"
                >
                  {{ st.label }}
                </Button>
              </div>
            </div>
          </div>

          <div class="space-y-1">
            <label class="text-xs text-muted-foreground">研发学科标签</label>
            <div class="flex flex-wrap gap-1.5">
              <Button
                type="button"
                size="xs"
                :variant="formTag === '' ? 'default' : 'outline'"
                @click="formTag = ''"
              >
                无标签
              </Button>
              <Button
                v-for="tag in DISCIPLINES"
                :key="tag"
                type="button"
                size="xs"
                :variant="formTag === tag ? 'default' : 'outline'"
                class="gap-1.5"
                @click="formTag = tag"
              >
                <span class="size-1.5 rounded-full" :class="TAG_DOT_MAP[tag]" />
                <span>{{ tag }}</span>
              </Button>
            </div>
          </div>

          <div class="space-y-1.5">
            <label class="text-xs text-muted-foreground">关联场景 / 资产 / ScriptableObject（可选）</label>
            <Input v-model="formRef" placeholder="例如：@so:Weapon_IronSword 或 @asset:Assets/Scenes/Main.unity" class="font-mono text-xs" />
            <Input v-model="refQuery" placeholder="从当前工程索引搜索快速填入..." class="h-7 text-xs" />
            <div class="max-h-28 space-y-1 overflow-y-auto rounded-xl border border-border/50 p-1.5">
              <button
                v-for="cand in refSuggestions"
                :key="cand.token"
                type="button"
                class="flex w-full items-center justify-between gap-2 rounded-lg px-2 py-1 text-left text-xs hover:bg-muted"
                @click="formRef = cand.token"
              >
                <span class="truncate font-medium">{{ cand.label }}</span>
                <Badge variant="outline" class="shrink-0 font-mono text-[10px]">{{ cand.kind }}</Badge>
              </button>
              <p v-if="!refSuggestions.length" class="py-2 text-center text-[11px] text-muted-foreground">
                暂无匹配资产
              </p>
            </div>
          </div>
        </div>

        <DialogFooter>
          <Button type="button" variant="ghost" @click="taskDialogOpen = false">取消</Button>
          <Button type="button" @click="submitTaskForm">{{ editingTaskId !== null ? "保存修改" : "创建卡片" }}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>
