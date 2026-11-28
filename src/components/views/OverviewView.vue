<script setup lang="ts">
import { computed, ref } from "vue";
import type { EChartsOption } from "echarts";
import { ArrowUpRightIcon, FolderOpenIcon, LayersIcon } from "@lucide/vue";
import EChartBox from "@/components/EChartBox.vue";
import ProjectActivityCalendar from "@/components/overview/ProjectActivityCalendar.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useWorkbench } from "@/composables/useWorkbench";

const { project, isDark, activeView, issueCount, focusTaskCount, revealAsset, navigateToRef } = useWorkbench();

const chartMode = ref<"count" | "size">("count");

const totalSoInstances = computed(() =>
  project.value ? project.value.so_schemas.reduce((acc, s) => acc + s.instances.length, 0) : 0,
);

const buildSceneCount = computed(() =>
  project.value ? project.value.scenes.filter((s) => s.build_enabled).length : 0,
);

const roadmapStats = computed(() => {
  const list = project.value?.roadmap ?? [];
  const done = list.filter((t) => t.done || t.status === "done").length;
  const pct = list.length ? Math.round((done / list.length) * 100) : 0;
  return { total: list.length, done, pct };
});

const activeFocusPreview = computed(() =>
  (project.value?.roadmap ?? [])
    .filter((t) => !t.done && (t.status === "doing" || t.status === "review"))
    .slice(0, 3),
);

const milestoneGroups = computed(() => {
  const list = project.value?.roadmap ?? [];
  const map = new Map<string, { total: number; done: number }>();
  for (const t of list) {
    const cur = map.get(t.milestone) ?? { total: 0, done: 0 };
    cur.total += 1;
    if (t.done || t.status === "done") cur.done += 1;
    map.set(t.milestone, cur);
  }
  return Array.from(map.entries()).map(([name, st]) => ({
    name,
    total: st.total,
    done: st.done,
    pct: st.total ? Math.round((st.done / st.total) * 100) : 0,
  }));
});

const totalSizeMB = computed(() => {
  const bytes = (project.value?.assets ?? []).reduce((sum, a) => sum + a.size_bytes, 0);
  return (bytes / (1024 * 1024)).toFixed(1);
});

const chartOption = computed<EChartsOption>(() => {
  const dark = isDark.value;
  const textColor = dark ? "#a1a1aa" : "#71717a";
  const gridLine = dark ? "rgba(255,255,255,0.06)" : "rgba(0,0,0,0.06)";

  if (chartMode.value === "count") {
    const counts: Record<string, number> = {};
    for (const a of project.value?.assets ?? []) {
      counts[a.asset_type] = (counts[a.asset_type] ?? 0) + 1;
    }
    const entries = Object.entries(counts).sort((a, b) => b[1] - a[1]).slice(0, 8);
    const palettePrimary = dark ? "#818cf8" : "#18181b";
    const paletteRest = dark ? "#3f3f46" : "#d4d4d8";

    return {
      tooltip: { trigger: "axis", axisPointer: { type: "none" } },
      grid: { left: 42, right: 20, top: 24, bottom: 28 },
      xAxis: {
        type: "category",
        data: entries.map(([k]) => k),
        axisLine: { lineStyle: { color: gridLine } },
        axisTick: { show: false },
        axisLabel: { color: textColor, fontSize: 11 },
      },
      yAxis: {
        type: "value",
        splitLine: { lineStyle: { type: "dashed", color: gridLine } },
        axisLabel: { color: textColor, fontSize: 11 },
      },
      series: [
        {
          type: "bar",
          barMaxWidth: 34,
          label: { show: true, position: "top", color: textColor, fontSize: 11, fontFamily: "monospace" },
          data: entries.map(([, v], idx) => ({
            value: v,
            itemStyle: {
              color: idx === 0 ? palettePrimary : paletteRest,
              borderRadius: [6, 6, 0, 0],
            },
          })),
        },
      ],
    };
  }

  const sums: Record<string, number> = {};
  for (const a of project.value?.assets ?? []) {
    sums[a.asset_type] = (sums[a.asset_type] ?? 0) + a.size_bytes;
  }
  const palette = dark
    ? ["#f4f4f5", "#818cf8", "#94a3b8", "#64748b", "#475569", "#334155"]
    : ["#18181b", "#4f46e5", "#64748b", "#94a3b8", "#cbd5e1", "#e4e4e7"];
  const entries = Object.entries(sums)
    .sort((a, b) => b[1] - a[1])
    .slice(0, 6)
    .map(([name, bytes], idx) => ({
      name,
      value: Math.max(0.1, Number((bytes / (1024 * 1024)).toFixed(2))),
      itemStyle: { color: palette[idx % palette.length] },
    }));

  return {
    tooltip: { trigger: "item", formatter: "{b}: {c} MB ({d}%)" },
    legend: {
      orient: "vertical",
      right: 16,
      top: "middle",
      itemWidth: 10,
      itemHeight: 10,
      textStyle: { color: textColor, fontSize: 11 },
    },
    series: [
      {
        type: "pie",
        radius: ["52%", "76%"],
        center: ["38%", "50%"],
        label: { show: false },
        itemStyle: { borderColor: dark ? "#141519" : "#ffffff", borderWidth: 2 },
        data: entries,
      },
    ],
  };
});
</script>

<template>
  <div v-if="project" class="flex h-full min-h-0 flex-col gap-3.5 overflow-hidden">
    <!-- 顶部极简工程上下文条（无厚重外框，不与 TopNav 重复） -->
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 px-1">
      <div class="flex min-w-0 items-center gap-2 text-xs text-muted-foreground">
        <span class="truncate font-mono">{{ project.root_path }}</span>
        <span class="opacity-40">/</span>
        <span class="shrink-0">{{ project.serialization_mode }}</span>
        <span class="opacity-40">/</span>
        <span class="shrink-0 font-mono tabular-nums">{{ totalSizeMB }} MB</span>
      </div>

      <div class="flex shrink-0 items-center gap-2">
        <Button variant="outline" size="xs" class="gap-1.5 bg-card" @click="revealAsset('Assets')">
          <FolderOpenIcon class="size-3.5" />
          <span>打开目录</span>
        </Button>
        <Button variant="outline" size="xs" class="bg-card" @click="activeView = 'docs'">文档中心</Button>
        <Button size="xs" class="gap-1" @click="activeView = 'workflow'">
          <span>进入工作流</span>
          <ArrowUpRightIcon class="size-3.5" />
        </Button>
      </div>
    </div>

    <!-- 一体化四格数据条（1px 细线分隔，告别 4 张鼓包阴影卡片） -->
    <div class="grid shrink-0 grid-cols-2 divide-y divide-border/70 overflow-hidden rounded-2xl border border-border/75 bg-card lg:grid-cols-4 lg:divide-x lg:divide-y-0">
      <button
        type="button"
        class="flex flex-col justify-between gap-2 p-4 text-left transition-colors hover:bg-muted/35"
        @click="activeView = 'assets'"
      >
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-medium text-muted-foreground">工程资产</span>
          <Badge :variant="issueCount ? 'destructive' : 'secondary'" class="h-5 px-1.5 text-[10px]">
            {{ issueCount ? `${issueCount} 待检` : "良好" }}
          </Badge>
        </div>
        <div class="flex items-baseline justify-between gap-2">
          <span class="font-mono text-2xl font-semibold tracking-tight tabular-nums">{{ project.assets.length }}</span>
          <span class="text-[11px] text-muted-foreground">{{ totalSizeMB }} MB</span>
        </div>
      </button>

      <button
        type="button"
        class="flex flex-col justify-between gap-2 p-4 text-left transition-colors hover:bg-muted/35"
        @click="activeView = 'scenes'"
      >
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-medium text-muted-foreground">游戏场景 (.unity)</span>
          <Badge variant="secondary" class="h-5 px-1.5 text-[10px]">{{ buildSceneCount }} 在 Build</Badge>
        </div>
        <div class="flex items-baseline justify-between gap-2">
          <span class="font-mono text-2xl font-semibold tracking-tight tabular-nums">{{ project.scenes.length }}</span>
          <span class="text-[11px] text-muted-foreground">查看节点与依赖</span>
        </div>
      </button>

      <button
        type="button"
        class="flex flex-col justify-between gap-2 p-4 text-left transition-colors hover:bg-muted/35"
        @click="activeView = 'so'"
      >
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-medium text-muted-foreground">ScriptableObject</span>
          <Badge variant="outline" class="h-5 px-1.5 text-[10px]">{{ project.so_schemas.length }} 类脚本</Badge>
        </div>
        <div class="flex items-baseline justify-between gap-2">
          <span class="font-mono text-2xl font-semibold tracking-tight tabular-nums">{{ totalSoInstances }}</span>
          <span class="text-[11px] text-muted-foreground">进入数值工作台</span>
        </div>
      </button>

      <button
        type="button"
        class="flex flex-col justify-between gap-2 p-4 text-left transition-colors hover:bg-muted/35"
        @click="activeView = 'workflow'"
      >
        <div class="flex items-center justify-between gap-2">
          <span class="text-xs font-medium text-muted-foreground">工作流完成率</span>
          <Badge :variant="focusTaskCount ? 'default' : 'secondary'" class="h-5 px-1.5 text-[10px]">
            {{ focusTaskCount ? `${focusTaskCount} 推进中` : `${roadmapStats.done}/${roadmapStats.total}` }}
          </Badge>
        </div>
        <div class="space-y-1.5">
          <div class="flex items-baseline justify-between">
            <span class="font-mono text-2xl font-semibold tracking-tight tabular-nums">{{ roadmapStats.pct }}%</span>
            <span class="text-[11px] text-muted-foreground">{{ project.docs.length }} 篇文档</span>
          </div>
          <Progress :model-value="roadmapStats.pct" class="h-1" />
        </div>
      </button>
    </div>

    <!-- 主体双栏工作面：左（研发活跃日历热力图 + 资产结构图表） · 右（焦点推进 + 健康快照） -->
    <div class="grid min-h-0 flex-1 grid-cols-1 gap-4 overflow-hidden lg:grid-cols-[1.35fr_1fr]">
      <!-- 左主面板：上日历热力图 · 下资产统计图表 -->
      <div class="flex h-full min-h-0 flex-col gap-3.5 overflow-hidden">
        <ProjectActivityCalendar />

        <section class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl border border-border/75 bg-card">
          <div class="flex shrink-0 items-center justify-between gap-3 border-b border-border/60 px-5 py-3">
            <div>
              <h2 class="text-sm font-semibold">工程资产结构分析</h2>
              <p class="text-xs text-muted-foreground">
                {{ chartMode === "count" ? "按资源类型统计磁盘条目数量" : "按资源类型统计磁盘存储占用 (MB)" }}
              </p>
            </div>
            <Tabs v-model="chartMode">
              <TabsList>
                <TabsTrigger value="count" class="px-2.5 text-xs">数量分布</TabsTrigger>
                <TabsTrigger value="size" class="px-2.5 text-xs">体积占比</TabsTrigger>
              </TabsList>
            </Tabs>
          </div>

          <div class="min-h-0 flex-1 p-3">
            <EChartBox :option="chartOption" :dark="isDark" />
          </div>
        </section>
      </div>

      <!-- 右副面板：上半部分工作流焦点与里程碑 · 下半部分仓库健康与文档（全平铺展示） -->
      <section class="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl border border-border/75 bg-card">
        <div class="flex shrink-0 items-center justify-between gap-2 border-b border-border/60 px-5 py-3.5">
          <div>
            <h2 class="text-sm font-semibold">工作流推进与里程碑</h2>
            <p class="text-xs text-muted-foreground">同步自 .devhub/ROADMAP.md</p>
          </div>
          <Button variant="ghost" size="xs" class="gap-1" @click="activeView = 'workflow'">
            <span>打开工作流</span>
            <ArrowUpRightIcon class="size-3.5" />
          </Button>
        </div>

        <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-5 py-3.5">
          <div v-if="activeFocusPreview.length" class="space-y-1.5">
            <p class="text-[11px] font-medium text-muted-foreground">今日焦点</p>
            <div
              v-for="t in activeFocusPreview"
              :key="t.id"
              class="flex items-center justify-between gap-2 rounded-xl border border-border/60 bg-muted/25 px-3 py-2 text-xs"
            >
              <div class="flex min-w-0 items-center gap-2">
                <span
                  class="size-1.5 shrink-0 rounded-full"
                  :class="t.status === 'review' ? 'bg-amber-500' : 'bg-primary'"
                />
                <span class="truncate font-medium">{{ t.title }}</span>
              </div>
              <Button
                v-if="t.ref_id"
                variant="ghost"
                size="xs"
                class="h-5 shrink-0 px-1.5 font-mono text-[10px]"
                @click="navigateToRef(t.ref_kind || 'asset', t.ref_id)"
              >
                {{ t.ref_id.split("/").pop() }}
              </Button>
              <Badge v-else variant="outline" class="shrink-0 text-[10px]">
                {{ t.status === "review" ? "待联调" : "推进中" }}
              </Badge>
            </div>
          </div>

          <div v-if="milestoneGroups.length" class="space-y-2.5">
            <p class="text-[11px] font-medium text-muted-foreground">阶段里程碑</p>
            <div v-for="ms in milestoneGroups" :key="ms.name" class="space-y-1">
              <div class="flex justify-between text-xs">
                <span class="font-medium">{{ ms.name }}</span>
                <span class="font-mono text-muted-foreground tabular-nums">{{ ms.done }}/{{ ms.total }} ({{ ms.pct }}%)</span>
              </div>
              <Progress :model-value="ms.pct" class="h-1.5" />
            </div>
          </div>

          <div v-else class="flex flex-1 flex-col items-center justify-center gap-2 py-4 text-center text-xs text-muted-foreground">
            <LayersIcon class="size-5 opacity-40" />
            <p>尚未在工作流中添加阶段任务</p>
            <Button variant="outline" size="xs" @click="activeView = 'workflow'">创建第一个目标</Button>
          </div>
        </div>

        <!-- 底部固定健康与文档摘要（完整展示无滚动条） -->
        <div class="shrink-0 space-y-1.5 border-t border-border/60 bg-muted/20 px-5 py-3">
          <button
            type="button"
            class="flex w-full items-center justify-between rounded-lg px-2 py-1.5 text-xs transition-colors hover:bg-muted/60"
            @click="activeView = 'assets'"
          >
            <span class="text-muted-foreground">.meta / Prefab 体检建议</span>
            <Badge :variant="project.meta_audits.length ? 'secondary' : 'outline'" class="font-mono text-[11px]">
              {{ project.meta_audits.length }} 条
            </Badge>
          </button>
          <div class="flex items-center justify-between rounded-lg px-2 py-1.5 text-xs">
            <span class="text-muted-foreground">Git 工作区未提交改动</span>
            <span class="font-mono text-xs font-medium tabular-nums">{{ project.git_changes.length }} 项</span>
          </div>
          <button
            type="button"
            class="flex w-full items-center justify-between rounded-lg px-2 py-1.5 text-xs transition-colors hover:bg-muted/60"
            @click="activeView = 'docs'"
          >
            <span class="text-muted-foreground">项目 README 与研发文档</span>
            <Badge :variant="project.docs.some((d) => d.is_root_readme) ? 'secondary' : 'outline'" class="text-[11px]">
              {{ project.docs.some((d) => d.is_root_readme) ? `已就绪 · ${project.docs.length} 篇` : "未创建 README" }}
            </Badge>
          </button>
        </div>
      </section>
    </div>
  </div>
</template>
