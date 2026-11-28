<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { EChartsOption } from "echarts";
import { AlertTriangleIcon, CheckCircle2Icon, FolderOpenIcon, Loader2Icon, RefreshCwIcon } from "@lucide/vue";
import EChartBox from "@/components/EChartBox.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useWorkbench } from "@/composables/useWorkbench";
import type { AsmdefAnalysisResult } from "@/types/unity";

const { project, isDark, analyzeProjectAsmdef, revealAsset } = useWorkbench();

const subTab = ref<"graph" | "list" | "issues">("graph");
const loading = ref(false);
const errorMsg = ref<string | null>(null);
const analysis = ref<AsmdefAnalysisResult | null>(null);
const selectedAsmName = ref("");

async function runAnalysis() {
  if (!project.value) {
    analysis.value = null;
    return;
  }
  loading.value = true;
  errorMsg.value = null;
  try {
    analysis.value = await analyzeProjectAsmdef();
    selectedAsmName.value = analysis.value?.nodes[0]?.name ?? "";
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    loading.value = false;
  }
}

watch(
  () => project.value?.root_path,
  () => {
    void runAnalysis();
  },
  { immediate: true },
);

const cycleNodeSet = computed(() => {
  const s = new Set<string>();
  for (const cyc of analysis.value?.cycles ?? []) {
    for (const n of cyc) s.add(n);
  }
  return s;
});

const cycleEdgeSet = computed(() => {
  const s = new Set<string>();
  for (const cyc of analysis.value?.cycles ?? []) {
    for (let i = 0; i + 1 < cyc.length; i++) {
      s.add(`${cyc[i]}->${cyc[i + 1]}`);
    }
  }
  return s;
});

const asmGraphOption = computed<EChartsOption>(() => {
  const res = analysis.value;
  const dark = isDark.value;
  if (!res || !res.nodes.length) return {};

  const nodes = res.nodes.map((n) => {
    const inCycle = cycleNodeSet.value.has(n.name);
    const isSel = n.name === selectedAsmName.value;
    const color = inCycle
      ? "#ef4444"
      : n.is_editor
        ? "#f59e0b"
        : isSel
          ? dark ? "#818cf8" : "#4f46e5"
          : dark ? "#71717a" : "#18181b";
    return {
      name: n.name,
      value: `${n.script_count} 脚本 · ${n.total_cs_lines} 行`,
      symbolSize: Math.min(46, Math.max(22, 18 + Math.round(Math.sqrt(n.script_count + 1) * 4))),
      itemStyle: {
        color,
        borderWidth: isSel ? 2.5 : 0,
        borderColor: dark ? "#f4f4f5" : "#4f46e5",
      },
    };
  });

  const links = res.edges.map(([src, dst]) => {
    const inCycle = cycleEdgeSet.value.has(`${src}->${dst}`);
    return {
      source: src,
      target: dst,
      lineStyle: {
        color: inCycle ? "#ef4444" : dark ? "#52525b" : "#a1a1aa",
        width: inCycle ? 2.2 : 1.2,
        curveness: 0.12,
      },
    };
  });

  return {
    tooltip: {
      formatter: (p: unknown) => {
        const item = p as { dataType?: string; name?: string; data?: { value?: string; source?: string; target?: string } };
        if (item.dataType === "edge") {
          return `${item.data?.source} → ${item.data?.target}`;
        }
        return `${item.name}<br/>${item.data?.value || ""}`;
      },
    },
    series: [
      {
        type: "graph",
        layout: res.nodes.length <= 16 ? "circular" : "force",
        roam: true,
        draggable: true,
        circular: { rotateLabel: true },
        force: { repulsion: 420, edgeLength: 120 },
        edgeSymbol: ["none", "arrow"],
        edgeSymbolSize: [4, 9],
        label: {
          show: true,
          position: "bottom",
          color: dark ? "#e4e4e7" : "#18181b",
          fontSize: 11,
        },
        data: nodes,
        links,
      },
    ],
  };
});

function handleGraphClick(params: unknown) {
  const p = params as { dataType?: string; name?: string };
  if (p?.dataType === "node" && p.name) {
    selectedAsmName.value = p.name;
  }
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col gap-2.5 overflow-hidden">
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-1.5 text-[11px]">
        <template v-if="analysis">
          <Badge variant="secondary" class="font-mono text-[10px]">{{ analysis.nodes.length }} 程序集</Badge>
          <Badge variant="outline" class="font-mono text-[10px]">{{ analysis.edges.length }} 依赖边</Badge>
          <Badge
            :variant="analysis.cycles.length ? 'destructive' : 'secondary'"
            class="gap-1 font-mono text-[10px]"
          >
            <AlertTriangleIcon v-if="analysis.cycles.length" class="size-3" />
            <CheckCircle2Icon v-else class="size-3 text-emerald-500" />
            <span>{{ analysis.cycles.length ? `${analysis.cycles.length} 循环引用` : "无循环" }}</span>
          </Badge>
          <Badge v-if="analysis.loose_script_count" variant="outline" class="font-mono text-[10px]">
            全局 Assembly-CSharp: {{ analysis.loose_script_count }} 脚本
          </Badge>
        </template>
      </div>

      <div class="flex items-center gap-1.5">
        <Tabs v-model="subTab">
          <TabsList class="h-7">
            <TabsTrigger value="graph" class="px-2 text-[11px]">装配图谱</TabsTrigger>
            <TabsTrigger value="list" class="px-2 text-[11px]">程序集</TabsTrigger>
            <TabsTrigger value="issues" class="px-2 text-[11px]">
              治理 ({{ analysis?.issues.length ?? 0 }})
            </TabsTrigger>
          </TabsList>
        </Tabs>
        <Button variant="ghost" size="icon-xs" :disabled="loading" title="重新分析 .asmdef" @click="runAnalysis">
          <RefreshCwIcon class="size-3.5" :class="{ 'animate-spin': loading }" />
        </Button>
      </div>
    </div>

    <div v-if="loading" class="flex flex-1 items-center justify-center text-xs text-muted-foreground">
      <Loader2Icon class="mr-2 size-4 animate-spin" />
      <span>正在分析工程 .asmdef 装配边界与循环引用...</span>
    </div>

    <div v-else-if="errorMsg" class="flex flex-1 items-center justify-center text-xs text-destructive">
      {{ errorMsg }}
    </div>

    <div
      v-else-if="!analysis || !analysis.nodes.length"
      class="flex flex-1 flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-border/60 p-6 text-center text-xs text-muted-foreground"
    >
      <p>当前工程 Assets/ 下暂未定义 .asmdef 文件</p>
      <p class="opacity-80">所有 {{ analysis?.loose_script_count ?? 0 }} 个 C# 脚本均编译在默认的全局 Assembly-CSharp 中</p>
    </div>

    <div v-else-if="subTab === 'graph'" class="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden">
      <div class="flex shrink-0 items-center justify-between text-[11px] text-muted-foreground">
        <span>深色=Runtime · 琥珀=Editor · 红色=存在循环引用（点击节点高亮）</span>
        <span class="font-mono">总 C# 行数 {{ analysis.total_cs_lines }}</span>
      </div>
      <div class="min-h-0 flex-1">
        <EChartBox :option="asmGraphOption" :dark="isDark" @chart-click="handleGraphClick" />
      </div>
    </div>

    <div v-else-if="subTab === 'list'" class="min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
      <div
        v-for="node in analysis.nodes"
        :key="node.rel_path"
        class="rounded-xl border border-border/60 bg-muted/25 p-3 text-xs"
      >
        <div class="flex items-center justify-between gap-2">
          <div class="flex min-w-0 items-center gap-2">
            <span class="truncate font-semibold">{{ node.name }}</span>
            <Badge v-if="node.is_editor" variant="outline" class="border-amber-500/40 text-[10px] text-amber-600 dark:text-amber-400">
              Editor
            </Badge>
            <Badge v-if="node.allow_unsafe" variant="destructive" class="text-[10px]">unsafe</Badge>
          </div>
          <div class="flex shrink-0 items-center gap-2 font-mono text-[10px] text-muted-foreground">
            <span>{{ node.script_count }} 脚本 · {{ node.total_cs_lines }} 行</span>
            <Button variant="ghost" size="icon-xs" title="在资源管理器中定位" @click="revealAsset(node.rel_path)">
              <FolderOpenIcon class="size-3" />
            </Button>
          </div>
        </div>

        <p class="mt-0.5 truncate font-mono text-[10.5px] text-muted-foreground">{{ node.rel_path }}</p>

        <div v-if="node.references.length || node.external_refs.length" class="mt-2 flex flex-wrap gap-1">
          <Badge v-for="r in node.references" :key="r" variant="secondary" class="font-mono text-[10px]">
            → {{ r }}
          </Badge>
          <Badge v-for="er in node.external_refs" :key="er" variant="outline" class="font-mono text-[10px] text-muted-foreground">
            ↗ {{ er }}
          </Badge>
        </div>
      </div>
    </div>

    <div v-else class="min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
      <div
        v-for="(issue, idx) in analysis.issues"
        :key="idx"
        class="rounded-xl border p-3 text-xs"
        :class="
          issue.level === 'error'
            ? 'border-destructive/40 bg-destructive/5'
            : issue.level === 'warn'
              ? 'border-amber-500/40 bg-amber-500/5'
              : 'border-border/60 bg-muted/25'
        "
      >
        <div class="flex items-center justify-between gap-2">
          <span class="font-semibold">{{ issue.title }}</span>
          <Badge :variant="issue.level === 'error' ? 'destructive' : 'outline'" class="text-[10px]">
            {{ issue.kind }}
          </Badge>
        </div>
        <p class="mt-1 text-muted-foreground">{{ issue.message }}</p>
        <p class="mt-1 font-mono text-[10px] text-muted-foreground">{{ issue.asmdef_path }}</p>
      </div>

      <p v-if="!analysis.issues.length" class="py-12 text-center text-xs text-muted-foreground">
        代码装配结构健康：未检测到循环引用、Runtime→Editor 跨界或散落大脚本。
      </p>
    </div>
  </div>
</template>
