<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  AlertTriangleIcon,
  ArrowUpRightIcon,
  CalculatorIcon,
  DownloadIcon,
  RotateCcwIcon,
  SaveIcon,
  UploadIcon,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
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
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { Textarea } from "@/components/ui/textarea";
import { useWorkbench } from "@/composables/useWorkbench";
import type { SoFieldDef, SoInstance, SoSchema } from "@/types/unity";
import {
  clampNumericToField,
  computeFieldStep,
  formatNumericByField,
  formatRefDisplay,
  getShortRefName,
  isOutOfRange,
  isTruthyBool,
  parseCsvOrTsv,
} from "./soFieldUtils";

const props = defineProps<{
  schema: SoSchema;
  activeInstanceRelPath: string;
}>();

const emit = defineEmits<{
  (e: "select-instance", idx: number): void;
  (e: "open-ref-picker", payload: { instRelPath: string; field: SoFieldDef; resolved: string }): void;
  (e: "live-drafts", drafts: Record<string, Record<string, string>>): void;
}>();

const { batchPatchSo, batchCreateSo, checkUnityLockfile, refreshProject, notify } = useWorkbench();

const rowFilter = ref("");
const activeHeader = ref("all");
const selectedPaths = ref<Set<string>>(new Set());
const tableDrafts = ref<Record<string, Record<string, string>>>({});
const tableResolvedRefs = ref<Record<string, Record<string, string>>>({});
const saving = ref(false);

// Batch math controls
const batchFieldKey = ref("");
const batchOp = ref<"mul" | "add" | "sub" | "set">("mul");
const batchValue = ref("1.1");
const clampToRange = ref(true);

// CSV import modal
const csvOpen = ref(false);
const csvText = ref("");
const csvTemplateRelPath = ref("");
const csvImporting = ref(false);

function resetDraftsFromSchema(schema: SoSchema) {
  const nextDrafts: Record<string, Record<string, string>> = {};
  const nextRefs: Record<string, Record<string, string>> = {};
  for (const inst of schema.instances) {
    nextDrafts[inst.rel_path] = { ...inst.values };
    nextRefs[inst.rel_path] = { ...(inst.resolved_refs ?? {}) };
  }
  tableDrafts.value = nextDrafts;
  tableResolvedRefs.value = nextRefs;
  selectedPaths.value = new Set(schema.instances.map((i) => i.rel_path));
  csvTemplateRelPath.value = schema.instances[0]?.rel_path ?? "";
  const firstNum = schema.fields.find((f) => f.field_type === "number");
  batchFieldKey.value = firstNum?.key ?? "";
  activeHeader.value = "all";
  rowFilter.value = "";
}

watch(
  () => props.schema,
  (schema) => {
    resetDraftsFromSchema(schema);
  },
  { immediate: true },
);

watch(
  tableDrafts,
  (val) => {
    emit("live-drafts", val);
  },
  { deep: true },
);

/** Allows parent picker callback to write a resolved asset ref into a specific table cell. */
function applyPickedCellRef(relPath: string, fieldKey: string, yamlRef: string, resolvedPath: string) {
  if (!tableDrafts.value[relPath]) return;
  tableDrafts.value[relPath] = { ...tableDrafts.value[relPath], [fieldKey]: yamlRef };
  tableResolvedRefs.value[relPath] = {
    ...(tableResolvedRefs.value[relPath] ?? {}),
    [fieldKey]: resolvedPath || "未赋值 (None)",
  };
}

defineExpose({ applyPickedCellRef });

const headerGroups = computed(() => {
  const groups: string[] = [];
  for (const f of props.schema.fields) {
    if (f.header && !groups.includes(f.header)) {
      groups.push(f.header);
    }
  }
  return groups;
});

const visibleFields = computed(() => {
  if (activeHeader.value === "all") return props.schema.fields;
  return props.schema.fields.filter((f) => f.key === "m_Name" || f.header === activeHeader.value);
});

const numericFields = computed(() => props.schema.fields.filter((f) => f.field_type === "number"));

const filteredInstances = computed(() => {
  const q = rowFilter.value.trim().toLowerCase();
  if (!q) return props.schema.instances;
  return props.schema.instances.filter((inst) => {
    const d = tableDrafts.value[inst.rel_path] ?? inst.values;
    return (
      inst.id.toLowerCase().includes(q) ||
      inst.rel_path.toLowerCase().includes(q) ||
      Object.values(d).some((v) => v.toLowerCase().includes(q))
    );
  });
});

const allFilteredSelected = computed(
  () =>
    filteredInstances.value.length > 0 &&
    filteredInstances.value.every((inst) => selectedPaths.value.has(inst.rel_path)),
);

function toggleAllFiltered(checked: boolean | "indeterminate") {
  const next = new Set(selectedPaths.value);
  if (checked === true) {
    for (const inst of filteredInstances.value) next.add(inst.rel_path);
  } else {
    for (const inst of filteredInstances.value) next.delete(inst.rel_path);
  }
  selectedPaths.value = next;
}

function toggleRowSelect(relPath: string, checked: boolean | "indeterminate") {
  const next = new Set(selectedPaths.value);
  if (checked === true) next.add(relPath);
  else next.delete(relPath);
  selectedPaths.value = next;
}

function isCellDirty(inst: SoInstance, key: string): boolean {
  if (key === "m_Name") return false;
  const draft = tableDrafts.value[inst.rel_path]?.[key] ?? "";
  const orig = inst.values[key] ?? "";
  return draft !== orig;
}

const dirtyPatchList = computed(() => {
  const patches: Array<{ rel_path: string; updates: Record<string, string> }> = [];
  for (const inst of props.schema.instances) {
    const draft = tableDrafts.value[inst.rel_path];
    if (!draft) continue;
    const updates: Record<string, string> = {};
    for (const f of props.schema.fields) {
      if (f.key === "m_Name" || f.field_type === "readonly" || f.field_type === "array") continue;
      const cur = draft[f.key] ?? "";
      const orig = inst.values[f.key] ?? "";
      if (cur !== orig) {
        updates[f.key] = cur;
      }
    }
    if (Object.keys(updates).length > 0) {
      patches.push({ rel_path: inst.rel_path, updates });
    }
  }
  return patches;
});

const rangeViolationCount = computed(() => {
  let count = 0;
  for (const inst of props.schema.instances) {
    const draft = tableDrafts.value[inst.rel_path] ?? inst.values;
    for (const f of props.schema.fields) {
      if (isOutOfRange(draft[f.key], f)) count++;
    }
  }
  return count;
});

function setCell(relPath: string, key: string, val: string) {
  if (!tableDrafts.value[relPath]) return;
  tableDrafts.value[relPath] = { ...tableDrafts.value[relPath], [key]: val };
}

function toggleBoolCell(relPath: string, key: string) {
  const cur = tableDrafts.value[relPath]?.[key];
  setCell(relPath, key, isTruthyBool(cur) ? "0" : "1");
}

function applyBatchMath() {
  const field = props.schema.fields.find((f) => f.key === batchFieldKey.value);
  const operand = Number(batchValue.value);
  if (!field || !Number.isFinite(operand)) {
    notify("请输入有效数字并选择数值列");
    return;
  }
  const targets = props.schema.instances.filter((i) => selectedPaths.value.has(i.rel_path));
  if (!targets.length) {
    notify("请先在表格左侧勾选至少一行");
    return;
  }

  for (const inst of targets) {
    const curVal = Number(tableDrafts.value[inst.rel_path]?.[field.key] ?? 0);
    const base = Number.isFinite(curVal) ? curVal : 0;
    let computedVal = base;
    if (batchOp.value === "mul") computedVal = base * operand;
    else if (batchOp.value === "add") computedVal = base + operand;
    else if (batchOp.value === "sub") computedVal = base - operand;
    else computedVal = operand;

    if (clampToRange.value) {
      computedVal = clampNumericToField(computedVal, field);
    }
    setCell(inst.rel_path, field.key, formatNumericByField(computedVal, field));
  }
  notify(`已对 ${targets.length} 行的「${field.label}」执行批量预算（预览中，点右上批量保存后写入磁盘）`);
}

async function saveBatchChanges() {
  if (!dirtyPatchList.value.length || saving.value) return;
  saving.value = true;
  try {
    const running = await checkUnityLockfile();
    await batchPatchSo(dirtyPatchList.value);
    if (running) {
      notify("已写入磁盘并备份 .bak；Unity 正在运行，切回编辑器聚焦后将自动刷新");
    }
    await refreshProject();
  } catch (err) {
    notify(`批量保存失败: ${String(err)}`);
  } finally {
    saving.value = false;
  }
}

function exportCsv() {
  const fields = props.schema.fields.filter((f) => f.field_type !== "array");
  const escapeCell = (v: string) => `"${v.replace(/"/g, '""').replace(/\n/g, " ")}"`;
  const header = fields.map((f) => escapeCell(f.key)).join(",");
  const rows = props.schema.instances.map((inst) => {
    const draft = tableDrafts.value[inst.rel_path] ?? inst.values;
    return fields.map((f) => escapeCell(draft[f.key] ?? "")).join(",");
  });
  const csv = [header, ...rows].join("\n");

  const blob = new Blob([`\uFEFF${csv}`], { type: "text/csv;charset=utf-8;" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `${props.schema.name}.csv`;
  a.click();
  URL.revokeObjectURL(url);
  navigator.clipboard?.writeText(csv).catch(() => {});
  notify(`已下载 ${props.schema.name}.csv（同时复制到了剪贴板）`);
}

function loadCsvTemplateSample() {
  const scalarFields = props.schema.fields
    .filter((f) => f.key !== "m_Name" && ["text", "number", "bool", "enum"].includes(f.field_type))
    .slice(0, 8);
  const headers = ["m_Name", ...scalarFields.map((f) => f.key)];
  const sampleInst = props.schema.instances[0];
  const sampleRow = headers.map((k) => {
    if (k === "m_Name") return `${props.schema.name}_New01`;
    return sampleInst?.values[k] ?? "";
  });
  csvText.value = [headers.join(","), sampleRow.join(",")].join("\n");
}

function onCsvFileChosen(e: Event) {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  const reader = new FileReader();
  reader.onload = () => {
    csvText.value = String(reader.result ?? "");
  };
  reader.readAsText(file, "utf-8");
  input.value = "";
}

const parsedCsvPlan = computed(() => {
  const grid = parseCsvOrTsv(csvText.value);
  if (grid.length < 2) return null;
  const headers = grid[0];
  const nameColIdx = headers.findIndex((h) => ["m_Name", "name", "资产名"].includes(h));
  const keyColIdx = nameColIdx >= 0 ? nameColIdx : 0;

  const editableKeySet = new Set(
    props.schema.fields
      .filter((f) => f.key !== "m_Name" && f.field_type !== "readonly" && f.field_type !== "array")
      .map((f) => f.key),
  );
  const matchedHeaders = headers.filter((h, idx) => idx !== keyColIdx && editableKeySet.has(h));

  const instByName = new Map(props.schema.instances.map((i) => [i.id.toLowerCase(), i]));
  const updates: Array<{ rel_path: string; name: string; updates: Record<string, string>; changeCount: number }> = [];
  const creates: Array<{ name: string; updates: Record<string, string>; fieldCount: number }> = [];

  for (const row of grid.slice(1)) {
    const rawName = (row[keyColIdx] || "").trim().replace(/\.asset$/i, "");
    if (!rawName) continue;
    const rowUpdates: Record<string, string> = {};
    for (let ci = 0; ci < headers.length; ci++) {
      if (ci === keyColIdx) continue;
      const colKey = headers[ci];
      if (!editableKeySet.has(colKey)) continue;
      if (row[ci] !== undefined && row[ci] !== "") {
        rowUpdates[colKey] = row[ci];
      }
    }

    const existing = instByName.get(rawName.toLowerCase());
    if (existing) {
      const diffUpdates: Record<string, string> = {};
      for (const [k, v] of Object.entries(rowUpdates)) {
        if ((existing.values[k] ?? "") !== v) diffUpdates[k] = v;
      }
      updates.push({
        rel_path: existing.rel_path,
        name: existing.id,
        updates: diffUpdates,
        changeCount: Object.keys(diffUpdates).length,
      });
    } else {
      creates.push({
        name: rawName,
        updates: rowUpdates,
        fieldCount: Object.keys(rowUpdates).length,
      });
    }
  }
  return { matchedHeaders, updates, creates };
});

async function executeCsvImport() {
  const plan = parsedCsvPlan.value;
  if (!plan || csvImporting.value) return;
  const realUpdates = plan.updates.filter((u) => u.changeCount > 0);
  if (!realUpdates.length && !plan.creates.length) {
    notify("没有检测到需要写入或新建的数据行");
    return;
  }
  if (plan.creates.length && !csvTemplateRelPath.value) {
    notify("批量新建 .asset 需选择一个现有模板实例");
    return;
  }

  csvImporting.value = true;
  try {
    if (realUpdates.length) {
      await batchPatchSo(realUpdates.map((u) => ({ rel_path: u.rel_path, updates: u.updates })));
    }
    if (plan.creates.length) {
      await batchCreateSo(
        csvTemplateRelPath.value,
        plan.creates.map((c) => ({ name: c.name, updates: c.updates })),
      );
    }
    csvOpen.value = false;
    csvText.value = "";
    await refreshProject();
    notify(`CSV 导入完成：更新 ${realUpdates.length} 个，新建 ${plan.creates.length} 个 .asset`);
  } catch (err) {
    notify(`CSV 写入失败: ${String(err)}`);
  } finally {
    csvImporting.value = false;
  }
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col gap-2.5 overflow-hidden">
    <!-- 顶部栏：分组滤镜 + 行搜索 + 批量保存 & CSV 工具 -->
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
      <div class="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
        <Input v-model="rowFilter" placeholder="筛选实例行..." class="h-7 w-40 text-xs" />
        <Button
          :variant="activeHeader === 'all' ? 'secondary' : 'ghost'"
          size="xs"
          class="h-7 px-2 text-[11px]"
          @click="activeHeader = 'all'"
        >
          全部列 ({{ schema.fields.length }})
        </Button>
        <Button
          v-for="hg in headerGroups"
          :key="hg"
          :variant="activeHeader === hg ? 'secondary' : 'ghost'"
          size="xs"
          class="h-7 px-2 text-[11px]"
          @click="activeHeader = hg"
        >
          {{ hg }}
        </Button>
        <Badge v-if="rangeViolationCount" variant="destructive" class="h-6 gap-1 px-2 text-[10px]">
          <AlertTriangleIcon class="size-3" />
          <span>{{ rangeViolationCount }} 项越界</span>
        </Badge>
      </div>

      <div class="flex shrink-0 flex-wrap items-center gap-1.5">
        <Button variant="outline" size="xs" class="gap-1" @click="csvOpen = true">
          <UploadIcon class="size-3.5" />
          <span>导入 CSV</span>
        </Button>
        <Button variant="outline" size="xs" class="gap-1" @click="exportCsv">
          <DownloadIcon class="size-3.5" />
          <span>导出 CSV</span>
        </Button>
        <Button
          variant="ghost"
          size="xs"
          :disabled="!dirtyPatchList.length"
          title="撤销整表未保存改动"
          @click="resetDraftsFromSchema(schema)"
        >
          <RotateCcwIcon class="size-3.5" />
        </Button>
        <Button size="xs" :disabled="!dirtyPatchList.length || saving" @click="saveBatchChanges">
          <SaveIcon class="size-3.5" />
          <span>批量保存 ({{ dirtyPatchList.length }})</span>
        </Button>
      </div>
    </div>

    <!-- 批量数值计算工具条 -->
    <div
      v-if="numericFields.length"
      class="flex shrink-0 flex-wrap items-center justify-between gap-2 rounded-xl border border-border/70 bg-muted/30 px-3 py-2 text-xs"
    >
      <div class="flex flex-wrap items-center gap-2">
        <span class="inline-flex items-center gap-1 font-medium text-muted-foreground">
          <CalculatorIcon class="size-3.5" />
          <span>批量刷数 ({{ selectedPaths.size }}/{{ filteredInstances.length }}行)</span>
        </span>

        <Select v-model="batchFieldKey">
          <SelectTrigger class="h-7 w-40 bg-background text-xs">
            <SelectValue placeholder="选择数值列" />
          </SelectTrigger>
          <SelectContent>
            <SelectItem v-for="nf in numericFields" :key="nf.key" :value="nf.key" class="text-xs">
              {{ nf.label }}
            </SelectItem>
          </SelectContent>
        </Select>

        <Select v-model="batchOp">
          <SelectTrigger class="h-7 w-28 bg-background text-xs">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="mul" class="text-xs">× 倍率</SelectItem>
            <SelectItem value="add" class="text-xs">+ 增加</SelectItem>
            <SelectItem value="sub" class="text-xs">- 减少</SelectItem>
            <SelectItem value="set" class="text-xs">= 统一设为</SelectItem>
          </SelectContent>
        </Select>

        <Input v-model="batchValue" type="number" step="0.05" class="h-7 w-24 bg-background font-mono text-xs" />

        <label class="flex cursor-pointer items-center gap-1.5 text-[11px] text-muted-foreground">
          <Checkbox :model-value="clampToRange" @update:model-value="clampToRange = $event === true" />
          <span>限入 [Range]</span>
        </label>

        <Button variant="secondary" size="xs" @click="applyBatchMath">应用预览</Button>
      </div>
    </div>

    <!-- 高密度可编辑表格 -->
    <div class="min-h-0 flex-1 overflow-auto rounded-xl border border-border/70">
      <Table>
        <TableHeader class="sticky top-0 z-10 bg-muted/95 backdrop-blur">
          <TableRow>
            <TableHead class="w-9 px-2">
              <Checkbox :model-value="allFilteredSelected" @update:model-value="toggleAllFiltered" />
            </TableHead>
            <TableHead
              v-for="f in visibleFields"
              :key="f.key"
              class="min-w-28 whitespace-nowrap text-xs"
              :title="f.tooltip || f.key"
            >
              <div class="flex flex-col gap-0.5 py-0.5">
                <span class="font-semibold">{{ f.label }}</span>
                <span class="font-mono text-[9.5px] font-normal text-muted-foreground">
                  {{ f.raw_type || f.field_type }}
                  <template v-if="typeof f.range_min === 'number' && typeof f.range_max === 'number'">
                    [{{ f.range_min }}~{{ f.range_max }}]
                  </template>
                </span>
              </div>
            </TableHead>
          </TableRow>
        </TableHeader>

        <TableBody>
          <TableRow
            v-for="inst in filteredInstances"
            :key="inst.guid"
            :class="{ 'bg-muted/40': inst.rel_path === activeInstanceRelPath }"
          >
            <TableCell class="px-2">
              <Checkbox
                :model-value="selectedPaths.has(inst.rel_path)"
                @update:model-value="toggleRowSelect(inst.rel_path, $event)"
              />
            </TableCell>

            <TableCell v-for="f in visibleFields" :key="f.key" class="p-1.5">
              <!-- 实例名与跳转单卡 -->
              <div v-if="f.key === 'm_Name'" class="flex items-center justify-between gap-1">
                <span class="max-w-44 truncate font-mono text-xs font-medium" :title="inst.rel_path">
                  {{ inst.id }}
                </span>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-xs"
                  class="h-6 w-6 shrink-0"
                  title="打开该实例字段卡片"
                  @click="emit('select-instance', schema.instances.indexOf(inst))"
                >
                  <ArrowUpRightIcon class="size-3" />
                </Button>
              </div>

              <!-- 枚举下拉 -->
              <select
                v-else-if="f.field_type === 'enum' && f.enum_options?.length"
                :value="tableDrafts[inst.rel_path]?.[f.key] ?? ''"
                class="h-7 w-full min-w-28 rounded-md border bg-background px-1.5 text-xs outline-none focus:ring-1 focus:ring-primary"
                :class="isCellDirty(inst, f.key) ? 'border-primary/70 bg-primary/5' : 'border-border/70'"
                @change="setCell(inst.rel_path, f.key, ($event.target as HTMLSelectElement).value)"
              >
                <option v-for="opt in f.enum_options" :key="opt.value" :value="String(opt.value)">
                  {{ opt.label }} ({{ opt.value }})
                </option>
              </select>

              <!-- 数值单元 -->
              <input
                v-else-if="f.field_type === 'number'"
                type="number"
                :step="computeFieldStep(f)"
                :value="tableDrafts[inst.rel_path]?.[f.key] ?? ''"
                class="h-7 w-24 rounded-md border bg-background px-2 font-mono text-xs outline-none focus:ring-1 focus:ring-primary"
                :class="[
                  isOutOfRange(tableDrafts[inst.rel_path]?.[f.key], f)
                    ? 'border-destructive bg-destructive/10 text-destructive'
                    : isCellDirty(inst, f.key)
                      ? 'border-primary/70 bg-primary/5'
                      : 'border-border/70',
                ]"
                :title="
                  isOutOfRange(tableDrafts[inst.rel_path]?.[f.key], f)
                    ? `超出范围 [${f.range_min} ~ ${f.range_max}]`
                    : f.tooltip || ''
                "
                @input="setCell(inst.rel_path, f.key, ($event.target as HTMLInputElement).value)"
              />

              <!-- 布尔开关 -->
              <Button
                v-else-if="f.field_type === 'bool'"
                type="button"
                size="xs"
                :variant="isTruthyBool(tableDrafts[inst.rel_path]?.[f.key]) ? 'default' : 'outline'"
                class="h-7 px-2 text-[11px]"
                @click="toggleBoolCell(inst.rel_path, f.key)"
              >
                {{ isTruthyBool(tableDrafts[inst.rel_path]?.[f.key]) ? "开启" : "关闭" }}
              </Button>

              <!-- 数组只读摘要 -->
              <span
                v-else-if="f.field_type === 'array' || (tableDrafts[inst.rel_path]?.[f.key] ?? '').includes('\n')"
                class="inline-block rounded bg-muted px-2 py-0.5 font-mono text-[10px] text-muted-foreground"
              >
                列表 ({{
                  (tableDrafts[inst.rel_path]?.[f.key] || "")
                    .split("\n")
                    .filter((l) => l.trim().startsWith("-")).length || 0
                }})
              </span>

              <!-- 资产引用选择按钮 -->
              <button
                v-else-if="f.field_type === 'ref'"
                type="button"
                class="flex h-7 max-w-44 items-center gap-1 truncate rounded-md border px-2 font-mono text-[11px] transition-colors hover:bg-muted"
                :class="isCellDirty(inst, f.key) ? 'border-primary/70 bg-primary/5' : 'border-border/70 bg-background'"
                :title="formatRefDisplay(tableDrafts[inst.rel_path] ?? {}, tableResolvedRefs[inst.rel_path], f.key)"
                @click="
                  emit('open-ref-picker', {
                    instRelPath: inst.rel_path,
                    field: f,
                    resolved: formatRefDisplay(tableDrafts[inst.rel_path] ?? {}, tableResolvedRefs[inst.rel_path], f.key),
                  })
                "
              >
                <span class="truncate">
                  {{ getShortRefName(formatRefDisplay(tableDrafts[inst.rel_path] ?? {}, tableResolvedRefs[inst.rel_path], f.key)) }}
                </span>
              </button>

              <!-- 常规文本 / Vector3 等值字段 -->
              <input
                v-else
                type="text"
                :value="tableDrafts[inst.rel_path]?.[f.key] ?? ''"
                class="h-7 w-36 rounded-md border bg-background px-2 font-mono text-xs outline-none focus:ring-1 focus:ring-primary"
                :class="isCellDirty(inst, f.key) ? 'border-primary/70 bg-primary/5' : 'border-border/70'"
                @input="setCell(inst.rel_path, f.key, ($event.target as HTMLInputElement).value)"
              />
            </TableCell>
          </TableRow>
        </TableBody>
      </Table>
    </div>

    <!-- CSV 导入与批量生成弹窗 -->
    <Dialog v-model:open="csvOpen">
      <DialogContent class="flex max-h-[85vh] max-w-2xl flex-col overflow-hidden sm:max-w-2xl">
        <DialogHeader class="shrink-0">
          <DialogTitle>CSV / Excel 批量调参或新建 {{ schema.name }}</DialogTitle>
          <DialogDescription>
            首行表头匹配字段名，第一列匹配现有 m_Name 则批量更新，未匹配到则基于模板新建 .asset 与 .meta
          </DialogDescription>
        </DialogHeader>

        <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto py-1 pr-1 text-xs">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-2">
              <Button type="button" variant="outline" size="xs" @click="loadCsvTemplateSample">填充示例模板</Button>
              <label class="inline-flex cursor-pointer items-center gap-1 rounded-md border border-border px-2.5 py-1 text-xs hover:bg-muted">
                <span>读取本地 .csv</span>
                <input type="file" accept=".csv,.tsv,.txt" class="hidden" @change="onCsvFileChosen" />
              </label>
            </div>

            <div v-if="schema.instances.length" class="flex items-center gap-1.5">
              <span class="text-muted-foreground">新建模板：</span>
              <Select v-model="csvTemplateRelPath">
                <SelectTrigger class="h-7 w-48 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem v-for="inst in schema.instances" :key="inst.guid" :value="inst.rel_path" class="text-xs">
                    {{ inst.id }}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>

          <Textarea
            v-model="csvText"
            rows="6"
            class="font-mono text-xs"
            placeholder="可直接从 Excel 复制整块区域（Tab 分隔）或粘贴 CSV 文本到此..."
          />

          <div v-if="parsedCsvPlan" class="space-y-2 rounded-xl border border-border/70 bg-muted/25 p-3">
            <div class="flex flex-wrap items-center gap-2">
              <Badge variant="secondary">匹配 {{ parsedCsvPlan.matchedHeaders.length }} 列</Badge>
              <Badge variant="outline">
                更新 {{ parsedCsvPlan.updates.filter((u) => u.changeCount > 0).length }} 项
              </Badge>
              <Badge v-if="parsedCsvPlan.creates.length" variant="default">
                新建 {{ parsedCsvPlan.creates.length }} 个 .asset
              </Badge>
            </div>

            <div class="max-h-40 space-y-1 overflow-y-auto">
              <div
                v-for="u in parsedCsvPlan.updates"
                :key="u.rel_path"
                class="flex items-center justify-between rounded-lg bg-background/80 px-2.5 py-1.5 font-mono text-[11px]"
              >
                <span class="truncate">{{ u.name }}</span>
                <Badge :variant="u.changeCount ? 'secondary' : 'outline'" class="text-[10px]">
                  {{ u.changeCount ? `更新 ${u.changeCount} 字段` : "无变更" }}
                </Badge>
              </div>
              <div
                v-for="c in parsedCsvPlan.creates"
                :key="c.name"
                class="flex items-center justify-between rounded-lg bg-primary/5 px-2.5 py-1.5 font-mono text-[11px]"
              >
                <span class="truncate">{{ c.name }}.asset</span>
                <Badge variant="default" class="text-[10px]">新建 ({{ c.fieldCount }} 字段)</Badge>
              </div>
            </div>
          </div>
        </div>

        <DialogFooter class="shrink-0">
          <Button type="button" variant="ghost" size="xs" @click="csvOpen = false">取消</Button>
          <Button type="button" size="xs" :disabled="!parsedCsvPlan || csvImporting" @click="executeCsvImport">
            {{ csvImporting ? "写入中..." : "确认批量写入" }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>
