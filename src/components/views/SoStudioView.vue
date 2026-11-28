<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { EChartsOption } from "echarts";
import {
  AlertTriangleIcon,
  ArrowUpRightIcon,
  CopyPlusIcon,
  FolderSearchIcon,
  ImageIcon,
  LockIcon,
  SaveIcon,
  XIcon,
} from "@lucide/vue";
import EChartBox from "@/components/EChartBox.vue";
import KnowledgeBacklinksBar from "@/components/KnowledgeBacklinksBar.vue";
import SoAssetRefPicker from "@/components/so/SoAssetRefPicker.vue";
import SoTableEditor from "@/components/so/SoTableEditor.vue";
import {
  computeFieldStep,
  formatRefDisplay,
  getInstanceDisplayName,
  isImageAssetPath,
  isOutOfRange,
  isTruthyBool,
} from "@/components/so/soFieldUtils";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useWorkbench } from "@/composables/useWorkbench";
import type { SoFieldDef } from "@/types/unity";

const {
  project,
  isDark,
  activeView,
  selectedAssetPath,
  selectedSoSchemaIdx,
  selectedSoInstanceIdx,
  checkUnityLockfile,
  patchSo,
  cloneSo,
  readAssetThumbnail,
  refreshProject,
} = useWorkbench();

const searchInst = ref("");
const rightMode = ref<"form" | "table" | "yaml">("form");
const schemaScope = ref<"project" | "plugins" | "all">("project");
const draftValues = ref<Record<string, string>>({});
const localResolvedRefs = ref<Record<string, string>>({});
const thumbCache = ref<Record<string, string>>({});
const chartFieldKey = ref("");
const liveTableDrafts = ref<Record<string, Record<string, string>>>({});

const tableEditorRef = ref<InstanceType<typeof SoTableEditor> | null>(null);

const refPickerState = ref<{
  open: boolean;
  targetMode: "form" | "table";
  instRelPath: string;
  field: SoFieldDef | null;
  resolved: string;
}>({
  open: false,
  targetMode: "form",
  instRelPath: "",
  field: null,
  resolved: "",
});

const schemas = computed(() => project.value?.so_schemas ?? []);

const visibleSchemas = computed(() => {
  if (schemaScope.value === "all") return schemas.value;
  if (schemaScope.value === "plugins") {
    const withInst = schemas.value.filter((s) => !s.is_editor && s.instances.length > 0);
    return withInst.length ? withInst : schemas.value;
  }
  const projectCore = schemas.value.filter((s) => !s.is_editor && !s.is_third_party && s.instances.length > 0);
  if (projectCore.length) return projectCore;
  const projectAny = schemas.value.filter((s) => !s.is_editor && !s.is_third_party);
  if (projectAny.length) return projectAny;
  const fallback = schemas.value.filter((s) => !s.is_editor && s.instances.length > 0);
  return fallback.length ? fallback : schemas.value;
});

const currentSchema = computed(() => schemas.value[selectedSoSchemaIdx.value] ?? visibleSchemas.value[0] ?? null);

watch(
  visibleSchemas,
  (list) => {
    if (!list.length) return;
    const cur = schemas.value[selectedSoSchemaIdx.value];
    if (!cur || !list.some((s) => s.script_guid === cur.script_guid)) {
      selectedSoSchemaIdx.value = schemas.value.indexOf(list[0]);
      selectedSoInstanceIdx.value = 0;
    }
  },
  { immediate: true },
);

const filteredInstances = computed(() => {
  const list = currentSchema.value?.instances ?? [];
  const q = searchInst.value.trim().toLowerCase();
  if (!q) return list;
  return list.filter(
    (i) =>
      i.id.toLowerCase().includes(q) ||
      i.rel_path.toLowerCase().includes(q) ||
      getInstanceDisplayName(i).toLowerCase().includes(q),
  );
});

const currentInstance = computed(() => {
  const list = currentSchema.value?.instances ?? [];
  return list[selectedSoInstanceIdx.value] ?? list[0] ?? null;
});

watch(
  currentInstance,
  async (inst) => {
    draftValues.value = inst ? { ...inst.values } : {};
    localResolvedRefs.value = inst ? { ...(inst.resolved_refs ?? {}) } : {};
    if (!inst) return;
    for (const val of Object.values(inst.resolved_refs ?? {})) {
      if (isImageAssetPath(val) && !thumbCache.value[val]) {
        const url = await readAssetThumbnail(val);
        if (url) thumbCache.value = { ...thumbCache.value, [val]: url };
      }
    }
  },
  { immediate: true },
);

const numericFields = computed(() =>
  (currentSchema.value?.fields ?? []).filter((f) => f.field_type === "number"),
);

watch(
  currentSchema,
  (s) => {
    const first = s?.fields.find((f) => f.field_type === "number");
    chartFieldKey.value = first?.key ?? "";
    liveTableDrafts.value = {};
  },
  { immediate: true },
);

const activeChartField = computed(
  () => numericFields.value.find((f) => f.key === chartFieldKey.value) ?? numericFields.value[0] ?? null,
);

const fieldSections = computed(() => {
  const fields = currentSchema.value?.fields ?? [];
  const sections: Array<{ header: string; fields: SoFieldDef[] }> = [];
  let curHeader = "";
  let bucket: SoFieldDef[] = [];

  for (const f of fields) {
    const h = f.header || "";
    if (h !== curHeader && bucket.length > 0) {
      sections.push({ header: curHeader, fields: bucket });
      bucket = [];
    }
    curHeader = h;
    bucket.push(f);
  }
  if (bucket.length > 0) {
    sections.push({ header: curHeader, fields: bucket });
  }
  return sections;
});

const dirtyUpdates = computed(() => {
  const inst = currentInstance.value;
  if (!inst) return {};
  const updates: Record<string, string> = {};
  for (const [k, v] of Object.entries(draftValues.value)) {
    if (k !== "m_Name" && String(inst.values[k] ?? "") !== String(v ?? "")) {
      updates[k] = String(v);
    }
  }
  return updates;
});

const dirtyCount = computed(() => Object.keys(dirtyUpdates.value).length);

const soCompareOption = computed<EChartsOption>(() => {
  const s = currentSchema.value;
  const nf = activeChartField.value;
  const dark = isDark.value;
  if (!s || !nf || !s.instances.length) return {};

  const labels = s.instances.map((i) => getInstanceDisplayName(i));
  const data = s.instances.map((i, idx) => {
    let rawVal = i.values[nf.key] ?? 0;
    if (rightMode.value === "table" && liveTableDrafts.value[i.rel_path]?.[nf.key] !== undefined) {
      rawVal = liveTableDrafts.value[i.rel_path][nf.key];
    } else if (idx === selectedSoInstanceIdx.value && draftValues.value[nf.key] !== undefined) {
      rawVal = draftValues.value[nf.key];
    }
    return {
      value: Number(rawVal) || 0,
      itemStyle: {
        color: idx === selectedSoInstanceIdx.value ? (dark ? "#818cf8" : "#4f46e5") : dark ? "#3f3f46" : "#d4d4d8",
        borderRadius: [6, 6, 0, 0],
      },
    };
  });

  return {
    tooltip: { trigger: "axis" },
    grid: { left: 42, right: 16, top: 18, bottom: 26 },
    xAxis: {
      type: "category",
      data: labels,
      axisLine: { show: false },
      axisTick: { show: false },
      axisLabel: { color: dark ? "#a1a1aa" : "#52525b", fontSize: 11 },
    },
    yAxis: {
      type: "value",
      splitLine: { lineStyle: { color: dark ? "rgba(255,255,255,0.06)" : "rgba(0,0,0,0.06)" } },
      axisLabel: { color: dark ? "#a1a1aa" : "#52525b", fontSize: 11 },
    },
    series: [{ name: nf.label, type: "bar", barWidth: 26, data }],
  };
});

function cycleSchemaScope() {
  if (schemaScope.value === "project") schemaScope.value = "plugins";
  else if (schemaScope.value === "plugins") schemaScope.value = "all";
  else schemaScope.value = "project";
}

function scopeLabel(): string {
  if (schemaScope.value === "project") return "自研核心";
  if (schemaScope.value === "plugins") return "含插件";
  return "全部";
}

function isResolvedLocalAsset(key: string): boolean {
  const resolved = localResolvedRefs.value[key];
  return Boolean(resolved && resolved.startsWith("Assets/"));
}

function getFieldResolved(key: string): string {
  return formatRefDisplay(draftValues.value, localResolvedRefs.value, key);
}

function jumpToAssetPath(relPath: string) {
  if (!relPath.startsWith("Assets/")) return;
  selectedAssetPath.value = relPath;
  activeView.value = "assets";
}

function toggleBool(key: string) {
  draftValues.value[key] = isTruthyBool(draftValues.value[key]) ? "0" : "1";
}

function openFormRefPicker(field: SoFieldDef) {
  if (!currentInstance.value) return;
  refPickerState.value = {
    open: true,
    targetMode: "form",
    instRelPath: currentInstance.value.rel_path,
    field,
    resolved: getFieldResolved(field.key),
  };
}

function openTableRefPicker(payload: { instRelPath: string; field: SoFieldDef; resolved: string }) {
  refPickerState.value = {
    open: true,
    targetMode: "table",
    instRelPath: payload.instRelPath,
    field: payload.field,
    resolved: payload.resolved,
  };
}

function clearFormRef(field: SoFieldDef) {
  draftValues.value[field.key] = "{fileID: 0}";
  localResolvedRefs.value[field.key] = "未赋值 (None)";
}

async function handlePickedAssetRef(payload: { yamlRef: string; resolvedPath: string }) {
  const f = refPickerState.value.field;
  if (!f) return;
  if (payload.resolvedPath && isImageAssetPath(payload.resolvedPath) && !thumbCache.value[payload.resolvedPath]) {
    const url = await readAssetThumbnail(payload.resolvedPath);
    if (url) thumbCache.value = { ...thumbCache.value, [payload.resolvedPath]: url };
  }
  if (refPickerState.value.targetMode === "table") {
    tableEditorRef.value?.applyPickedCellRef(
      refPickerState.value.instRelPath,
      f.key,
      payload.yamlRef,
      payload.resolvedPath,
    );
    return;
  }
  draftValues.value[f.key] = payload.yamlRef;
  localResolvedRefs.value[f.key] = payload.resolvedPath || "未赋值 (None)";
}

async function savePatch() {
  if (!currentInstance.value || !dirtyCount.value) return;
  await checkUnityLockfile();
  await patchSo(currentInstance.value.rel_path, dirtyUpdates.value);
  await refreshProject();
}

async function handleClone() {
  if (!currentInstance.value) return;
  const newName = `${currentInstance.value.id}_Copy${(currentSchema.value?.instances.length ?? 0) + 1}`;
  await cloneSo(currentInstance.value.rel_path, newName);
}

function handleBarClick(params: unknown) {
  const p = params as { dataIndex?: number };
  if (typeof p?.dataIndex === "number") {
    selectedSoInstanceIdx.value = p.dataIndex;
  }
}

function selectInstanceFromTable(idx: number) {
  if (idx >= 0) {
    selectedSoInstanceIdx.value = idx;
    rightMode.value = "form";
  }
}
</script>

<template>
  <div v-if="!project" class="flex h-full items-center justify-center text-sm text-muted-foreground">
    请先打开一个本地 Unity 工程目录。
  </div>

  <div v-else-if="!schemas.length" class="flex h-full items-center justify-center text-sm text-muted-foreground">
    当前工程 Assets/ 内暂未检测到继承 ScriptableObject 的 .cs 脚本。
  </div>

  <!-- 卡片模式下三栏 · 整表模式下展开宽表格（左脚本卡 + 宽策划数据表） -->
  <div
    v-else
    class="grid h-full min-h-0 grid-cols-1 gap-4 overflow-hidden"
    :class="rightMode === 'table' ? 'lg:grid-cols-[220px_1fr]' : 'lg:grid-cols-[220px_265px_1fr]'"
  >
    <!-- 左栏：SO 脚本卡片（自动置顶自研业务 SO，可切换插件/全部） -->
    <Card size="sm" class="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
      <CardHeader class="shrink-0">
        <CardTitle>SO 脚本</CardTitle>
        <CardDescription>.cs 静态解析 · {{ visibleSchemas.length }}/{{ schemas.length }}</CardDescription>
        <CardAction>
          <Button
            variant="secondary"
            size="xs"
            class="h-6 px-2 text-[11px]"
            title="点击切换筛选范围：自研核心 → 含插件/教程 → 全部（含 Editor/空类）"
            @click="cycleSchemaScope"
          >
            {{ scopeLabel() }}
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent class="flex min-h-0 flex-1 flex-col overflow-hidden">
        <div class="min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
          <button
            v-for="s in visibleSchemas"
            :key="s.script_guid"
            type="button"
            class="w-full min-w-0 rounded-2xl border p-3 text-left transition-colors"
            :class="
              currentSchema?.script_guid === s.script_guid
                ? 'border-primary/40 bg-muted'
                : 'border-transparent bg-muted/40 hover:bg-muted/70'
            "
            @click="
              selectedSoSchemaIdx = schemas.indexOf(s);
              selectedSoInstanceIdx = 0;
            "
          >
            <div class="flex items-center justify-between gap-2">
              <span class="truncate text-sm font-medium">{{ s.name }}</span>
              <div class="flex shrink-0 items-center gap-1">
                <Badge v-if="s.is_editor" variant="secondary" class="h-4 px-1 text-[9px]">Editor</Badge>
                <Badge v-else-if="s.is_third_party" variant="outline" class="h-4 px-1 text-[9px] text-muted-foreground">
                  插件
                </Badge>
                <Badge variant="outline" class="text-[11px]">{{ s.instances.length }}</Badge>
              </div>
            </div>
            <p class="mt-1 truncate font-mono text-[11px] text-muted-foreground" :title="s.cs_path">
              {{ s.cs_path.split("/").slice(-2).join("/") }}
            </p>
          </button>
        </div>
      </CardContent>
    </Card>

    <!-- 中栏：实例卡片（整表模式下自动让出宽度） -->
    <Card
      v-if="rightMode !== 'table'"
      size="sm"
      class="flex h-full min-h-0 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75"
    >
      <CardHeader class="shrink-0">
        <CardTitle>{{ currentSchema?.instances.length === 1 ? "配置单例" : "实例卡片" }}</CardTitle>
        <CardDescription class="truncate font-mono text-[11px]">{{ currentSchema?.cs_path }}</CardDescription>
        <CardAction>
          <Button v-if="currentInstance" variant="outline" size="xs" @click="handleClone">
            <CopyPlusIcon class="size-3.5" />
            <span>克隆</span>
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
        <Input v-model="searchInst" placeholder="筛选实例..." class="shrink-0" />
        <div class="min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
          <button
            v-for="inst in filteredInstances"
            :key="inst.guid"
            type="button"
            class="w-full min-w-0 rounded-2xl border p-3 text-left transition-colors"
            :class="
              currentInstance?.guid === inst.guid
                ? 'border-primary/40 bg-muted'
                : 'border-transparent bg-muted/40 hover:bg-muted/70'
            "
            @click="selectedSoInstanceIdx = currentSchema?.instances.indexOf(inst) ?? 0"
          >
            <p class="truncate text-sm font-medium">{{ getInstanceDisplayName(inst) }}</p>
            <p class="mt-0.5 truncate font-mono text-[11px] text-muted-foreground">{{ inst.id }}</p>
          </button>
          <p v-if="!filteredInstances.length" class="py-8 text-center text-xs text-muted-foreground">
            该脚本下暂无 .asset 实例
          </p>
        </div>
      </CardContent>
    </Card>

    <!-- 右栏：数值策划引擎 / 分组字段卡片 + 实时 ECharts 对比 -->
    <div class="flex h-full min-h-0 flex-col gap-3 overflow-hidden">
      <Card size="sm" class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
        <CardHeader class="shrink-0">
          <div class="flex min-w-0 items-center gap-2">
            <CardTitle class="truncate">
              {{
                rightMode === "table"
                  ? `${currentSchema?.name || ""} · 数值策划整表 (${currentSchema?.instances.length ?? 0})`
                  : currentInstance
                    ? currentInstance.id
                    : "未选择实例"
              }}
            </CardTitle>
            <Badge
              v-if="project.unity_running"
              variant="outline"
              class="shrink-0 gap-1 border-amber-500/40 text-[10px] text-amber-600 dark:text-amber-400"
              title="检测到 Temp/UnityLockfile：保存修改前会自动备份至 .devhub/backups，切回 Unity 窗口即可重载"
            >
              <LockIcon class="size-2.5" />
              <span>Unity 运行中</span>
            </Badge>
          </div>
          <CardDescription class="truncate font-mono text-[11px]">
            {{ rightMode === "table" ? currentSchema?.cs_path : currentInstance ? currentInstance.rel_path : "-" }}
          </CardDescription>
          <CardAction>
            <div class="flex flex-wrap items-center gap-2">
              <Tabs v-model="rightMode">
                <TabsList>
                  <TabsTrigger value="form" class="px-2.5 text-xs">字段卡片</TabsTrigger>
                  <TabsTrigger value="table" class="px-2.5 text-xs">整表引擎</TabsTrigger>
                  <TabsTrigger value="yaml" class="px-2.5 text-xs">原始</TabsTrigger>
                </TabsList>
              </Tabs>
              <Button v-if="rightMode !== 'table'" size="xs" :disabled="dirtyCount === 0" @click="savePatch">
                <SaveIcon class="size-3.5" />
                <span>保存 ({{ dirtyCount }})</span>
              </Button>
            </div>
          </CardAction>
        </CardHeader>

        <CardContent
          class="flex min-h-0 flex-1 flex-col gap-3"
          :class="rightMode === 'table' ? 'overflow-hidden' : 'overflow-y-auto pr-1'"
        >
          <KnowledgeBacklinksBar
            v-if="currentInstance && rightMode !== 'table'"
            :rel-path="currentInstance.rel_path"
            :so-id="currentInstance.id"
            class="shrink-0"
          />

          <!-- 模式 1：按 C# [Header] 自动分组的字段卡片 -->
          <div v-if="rightMode === 'form' && currentSchema && currentInstance" class="space-y-4">
            <div v-for="(sec, sIdx) in fieldSections" :key="`${sec.header}-${sIdx}`" class="space-y-2.5">
              <div
                v-if="sec.header"
                class="flex items-center gap-2 border-b border-border/60 pb-1 text-[11px] font-semibold tracking-wide text-muted-foreground"
              >
                <span>{{ sec.header }}</span>
              </div>

              <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div
                  v-for="f in sec.fields"
                  :key="f.key"
                  class="min-w-0 space-y-1.5 rounded-2xl border p-3 transition-colors"
                  :class="[
                    isOutOfRange(draftValues[f.key], f)
                      ? 'border-destructive/60 bg-destructive/5'
                      : 'border-transparent bg-muted/40',
                    { 'sm:col-span-2': f.field_type === 'array' || (draftValues[f.key] ?? '').includes('\n') },
                  ]"
                >
                  <div class="flex items-center justify-between gap-2 text-xs text-muted-foreground">
                    <span class="truncate font-medium text-foreground/90" :title="f.tooltip || f.key">
                      {{ f.label }}
                    </span>
                    <div class="flex shrink-0 items-center gap-1.5 font-mono text-[10px]">
                      <AlertTriangleIcon
                        v-if="isOutOfRange(draftValues[f.key], f)"
                        class="size-3 text-destructive"
                        :title="`建议范围 [${f.range_min} ~ ${f.range_max}]`"
                      />
                      <span>{{ f.raw_type || f.field_type }}</span>
                    </div>
                  </div>
                  <p v-if="f.tooltip" class="truncate text-[11px] text-muted-foreground/85" :title="f.tooltip">
                    {{ f.tooltip }}
                  </p>

                  <!-- 布尔开关 -->
                  <div v-if="f.field_type === 'bool'" class="flex items-center justify-between pt-1">
                    <span class="text-xs text-muted-foreground">
                      {{ isTruthyBool(draftValues[f.key]) ? "已启用 (true)" : "未启用 (false)" }}
                    </span>
                    <Button
                      type="button"
                      size="xs"
                      :variant="isTruthyBool(draftValues[f.key]) ? 'default' : 'outline'"
                      @click="toggleBool(f.key)"
                    >
                      {{ isTruthyBool(draftValues[f.key]) ? "开启" : "关闭" }}
                    </Button>
                  </div>

                  <!-- 枚举下拉（来自 .cs enum 定义 + 注释提示） -->
                  <Select
                    v-else-if="f.field_type === 'enum' && f.enum_options?.length"
                    :model-value="String(draftValues[f.key] ?? '0')"
                    @update:model-value="draftValues[f.key] = String($event)"
                  >
                    <SelectTrigger class="h-8 w-full bg-background text-xs">
                      <SelectValue placeholder="选择枚举值" />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem
                        v-for="opt in f.enum_options"
                        :key="opt.value"
                        :value="String(opt.value)"
                        class="text-xs"
                      >
                        {{ opt.label }} ({{ opt.value }})
                      </SelectItem>
                    </SelectContent>
                  </Select>

                  <!-- 多行列表 / 嵌套结构 -->
                  <div
                    v-else-if="f.field_type === 'array' || (draftValues[f.key] ?? '').includes('\n')"
                    class="max-h-40 space-y-1 overflow-auto rounded-xl bg-background/80 p-2.5 font-mono text-[11px] leading-relaxed text-muted-foreground"
                  >
                    <template v-if="localResolvedRefs[f.key]">
                      <div
                        v-for="(line, li) in localResolvedRefs[f.key].split('\n')"
                        :key="li"
                        class="flex items-center justify-between gap-2"
                      >
                        <span class="min-w-0 truncate text-foreground">{{ line }}</span>
                        <Button
                          v-if="line.startsWith('Assets/')"
                          type="button"
                          variant="ghost"
                          size="icon-xs"
                          class="h-5 w-5 shrink-0"
                          title="前往查看该引用资产"
                          @click="jumpToAssetPath(line)"
                        >
                          <ArrowUpRightIcon class="size-3" />
                        </Button>
                      </div>
                    </template>
                    <pre v-else class="whitespace-pre-wrap">{{ draftValues[f.key] || "空列表" }}</pre>
                  </div>

                  <!-- 资产引用（支持贴图缩略图 + 绑定工程资产 + 清空 + 跳转） -->
                  <div v-else-if="f.field_type === 'ref'" class="flex items-center justify-between gap-2 rounded-xl bg-background/80 px-2.5 py-2">
                    <div class="flex min-w-0 items-center gap-2">
                      <div
                        v-if="isResolvedLocalAsset(f.key) && isImageAssetPath(localResolvedRefs[f.key])"
                        class="flex size-8 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-border/60 bg-muted/40"
                      >
                        <img
                          v-if="thumbCache[localResolvedRefs[f.key]]"
                          :src="thumbCache[localResolvedRefs[f.key]]"
                          :alt="f.label"
                          class="size-full object-contain"
                        />
                        <ImageIcon v-else class="size-3.5 text-muted-foreground" />
                      </div>
                      <span class="min-w-0 truncate font-mono text-xs" :title="draftValues[f.key]">
                        {{ getFieldResolved(f.key) }}
                      </span>
                    </div>

                    <div class="flex shrink-0 items-center gap-0.5">
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon-xs"
                        title="绑定工程内的资产引用"
                        @click="openFormRefPicker(f)"
                      >
                        <FolderSearchIcon class="size-3.5" />
                      </Button>
                      <Button
                        v-if="getFieldResolved(f.key) !== 'None' && !getFieldResolved(f.key).startsWith('未赋值')"
                        type="button"
                        variant="ghost"
                        size="icon-xs"
                        title="置空 (None)"
                        @click="clearFormRef(f)"
                      >
                        <XIcon class="size-3" />
                      </Button>
                      <Button
                        v-if="isResolvedLocalAsset(f.key)"
                        type="button"
                        variant="ghost"
                        size="icon-xs"
                        title="前往查看该资产"
                        @click="jumpToAssetPath(localResolvedRefs[f.key])"
                      >
                        <ArrowUpRightIcon class="size-3.5" />
                      </Button>
                    </div>
                  </div>

                  <!-- 数值输入（带 [Range] 滑块） -->
                  <div v-else-if="f.field_type === 'number'" class="space-y-1.5">
                    <div class="flex items-center gap-2">
                      <Input
                        v-model="draftValues[f.key]"
                        type="number"
                        :step="computeFieldStep(f)"
                        class="h-8 bg-background font-mono text-xs"
                      />
                      <span
                        v-if="typeof f.range_min === 'number' && typeof f.range_max === 'number'"
                        class="shrink-0 font-mono text-[10px] text-muted-foreground"
                      >
                        {{ f.range_min }}~{{ f.range_max }}
                      </span>
                    </div>
                    <input
                      v-if="typeof f.range_min === 'number' && typeof f.range_max === 'number'"
                      v-model="draftValues[f.key]"
                      type="range"
                      :min="f.range_min"
                      :max="f.range_max"
                      :step="computeFieldStep(f)"
                      class="h-1.5 w-full cursor-pointer accent-primary"
                    />
                  </div>

                  <!-- 常规文本 / Vector3 / 只读名 -->
                  <Input
                    v-else
                    v-model="draftValues[f.key]"
                    :readonly="f.field_type === 'readonly'"
                    type="text"
                    class="h-8 bg-background text-xs"
                  />
                </div>
              </div>
            </div>
          </div>

          <!-- 模式 2：数值策划整表引擎 -->
          <SoTableEditor
            v-else-if="rightMode === 'table' && currentSchema"
            ref="tableEditorRef"
            :schema="currentSchema"
            :active-instance-rel-path="currentInstance?.rel_path || ''"
            @select-instance="selectInstanceFromTable"
            @open-ref-picker="openTableRefPicker"
            @live-drafts="liveTableDrafts = $event"
          />

          <!-- 模式 3：原始键值对视图 -->
          <div v-else-if="rightMode === 'yaml' && currentInstance">
            <pre class="max-h-96 overflow-auto rounded-2xl bg-muted/50 p-3 font-mono text-[11px] text-muted-foreground">{{
              Object.entries(draftValues)
                .map(([k, v]) => `${k}: ${v}`)
                .join("\n")
            }}</pre>
          </div>
        </CardContent>
      </Card>

      <!-- 底部实时数值横向对比图（支持切换任意数值字段） -->
      <Card v-if="activeChartField" size="sm" class="flex h-[200px] shrink-0 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
        <CardHeader class="shrink-0">
          <CardTitle>同类实例对比 ({{ activeChartField.label }})</CardTitle>
          <CardDescription>支持实时联动整表/单卡修改，点击柱子可切换选中实例</CardDescription>
          <CardAction>
            <Select v-model="chartFieldKey">
              <SelectTrigger class="h-7 w-44 text-xs">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem v-for="nf in numericFields" :key="nf.key" :value="nf.key" class="text-xs">
                  {{ nf.label }}
                </SelectItem>
              </SelectContent>
            </Select>
          </CardAction>
        </CardHeader>
        <CardContent class="min-h-0 flex-1">
          <EChartBox :option="soCompareOption" :dark="isDark" @chart-click="handleBarClick" />
        </CardContent>
      </Card>
    </div>

    <SoAssetRefPicker
      :open="refPickerState.open"
      :field="refPickerState.field"
      :current-resolved="refPickerState.resolved"
      @update:open="refPickerState.open = $event"
      @select="handlePickedAssetRef"
    />
  </div>
</template>
