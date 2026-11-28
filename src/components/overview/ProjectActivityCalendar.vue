<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { CalendarDaysIcon, FlameIcon, GitCommitHorizontalIcon, Maximize2Icon } from "@lucide/vue";
import ExpandPreviewDialog from "@/components/ExpandPreviewDialog.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { buildActivityHeatmap, type ActivityDayCell } from "@/components/overview/activityHeatmap";
import { useWorkbench } from "@/composables/useWorkbench";

const { project, activeView, activeDocId, selectedAssetPath, selectedScenePath } = useWorkbench();

const selectedDateKey = ref<string>("");
const hoveredCell = ref<ActivityDayCell | null>(null);
const expandedOpen = ref(false);

const summary = computed(() =>
  buildActivityHeatmap(
    project.value?.git_commits_daily ?? [],
    project.value?.recent_file_events ?? [],
    20,
  ),
);

const expandedSummary = computed(() =>
  expandedOpen.value
    ? buildActivityHeatmap(
        project.value?.git_commits_daily ?? [],
        project.value?.recent_file_events ?? [],
        26,
      )
    : null,
);

watch(
  summary,
  (s) => {
    const latestActive = [...s.allDays].reverse().find((d) => d.score > 0);
    selectedDateKey.value = latestActive?.date ?? s.todayCell?.date ?? "";
  },
  { immediate: true },
);

const focusedCell = computed<ActivityDayCell | null>(() => {
  if (hoveredCell.value) return hoveredCell.value;
  return summary.value.allDays.find((d) => d.date === selectedDateKey.value) ?? summary.value.todayCell;
});

function cellBgClass(level: 0 | 1 | 2 | 3 | 4, isFuture: boolean): string {
  if (isFuture) return "bg-transparent border-transparent pointer-events-none";
  switch (level) {
    case 0:
      return "bg-muted/70 border-border/40 hover:border-foreground/40";
    case 1:
      return "bg-emerald-200 border-emerald-300/70 dark:bg-emerald-950 dark:border-emerald-800/80";
    case 2:
      return "bg-emerald-400 border-emerald-500/70 dark:bg-emerald-800 dark:border-emerald-700";
    case 3:
      return "bg-emerald-500 border-emerald-600/80 dark:bg-emerald-600 dark:border-emerald-500";
    case 4:
      return "bg-emerald-600 border-emerald-700 dark:bg-emerald-400 dark:border-emerald-300";
  }
}

function jumpToTouchedFile(relPath: string, kind: string) {
  if (kind === "Plan") {
    activeView.value = "workflow";
  } else if (kind === "Doc") {
    activeDocId.value = relPath;
    activeView.value = "docs";
  } else if (kind === "Scene") {
    selectedScenePath.value = relPath;
    activeView.value = "scenes";
  } else {
    selectedAssetPath.value = relPath;
    activeView.value = "assets";
  }
}
</script>

<template>
  <section class="flex shrink-0 flex-col gap-2.5 rounded-2xl border border-border/75 bg-card p-3.5">
    <!-- 顶部感知栏：活跃态势 + 连击 Streak + 5 级图例 -->
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-2">
        <span class="inline-flex items-center gap-1.5 text-sm font-semibold">
          <CalendarDaysIcon class="size-4 text-emerald-500" />
          <span>研发节奏热力图</span>
        </span>
        <Badge
          variant="outline"
          class="gap-1 px-2 py-0.5 text-[11px]"
          :class="
            summary.streakDays > 0
              ? 'border-emerald-500/40 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300'
              : 'text-muted-foreground'
          "
        >
          <FlameIcon class="size-3" />
          <span>{{ summary.streakDays > 0 ? `连续推进 ${summary.streakDays} 天` : "今日待推进" }}</span>
        </Badge>
        <span class="hidden text-[11px] text-muted-foreground sm:inline">
          近30天活跃 {{ summary.activeDays30 }} 天 · 20周内 {{ summary.totalCommits }} 提交 / {{ summary.totalFiles }} 次文件更新
        </span>
      </div>

      <div class="flex items-center gap-1.5 text-[10px] text-muted-foreground">
        <div class="flex items-center gap-1">
          <span>低</span>
          <span class="size-2.5 rounded-[3px] border bg-muted/70 border-border/40" />
          <span class="size-2.5 rounded-[3px] border bg-emerald-200 border-emerald-300/70 dark:bg-emerald-950" />
          <span class="size-2.5 rounded-[3px] border bg-emerald-400 border-emerald-500/70 dark:bg-emerald-800" />
          <span class="size-2.5 rounded-[3px] border bg-emerald-500 border-emerald-600/80 dark:bg-emerald-600" />
          <span class="size-2.5 rounded-[3px] border bg-emerald-600 border-emerald-700 dark:bg-emerald-400" />
          <span>高</span>
        </div>
        <Button
          variant="ghost"
          size="icon-xs"
          title="弹窗放大查看 26 周热力图与每日全部记录"
          @click="expandedOpen = true"
        >
          <Maximize2Icon class="size-3.5" />
        </Button>
      </div>
    </div>

    <!-- 主体横向排布：左 20周日历矩阵（完整无滚动条） · 右 固定等高可垂直下滑详情区 -->
    <div class="flex flex-col gap-3 lg:flex-row lg:items-stretch">
      <div class="shrink-0 p-0.5">
        <div class="inline-flex flex-col gap-1">
          <!-- 月份标识 -->
          <div class="flex items-center gap-[3px] pl-4 text-[10px] text-muted-foreground">
            <div
              v-for="wk in summary.weeks"
              :key="`m-${wk.weekIdx}`"
              class="w-[12px] shrink-0 overflow-visible whitespace-nowrap"
            >
              {{ wk.monthLabel }}
            </div>
          </div>

          <div class="flex items-start gap-1">
            <!-- 周标签 -->
            <div class="flex w-3 shrink-0 flex-col gap-[3px] text-[9.5px] leading-[12px] text-muted-foreground">
              <span>一</span>
              <span class="opacity-0">二</span>
              <span>三</span>
              <span class="opacity-0">四</span>
              <span>五</span>
              <span class="opacity-0">六</span>
              <span>日</span>
            </div>

            <!-- 周列格子 -->
            <div class="flex gap-[3px]" @mouseleave="hoveredCell = null">
              <div v-for="wk in summary.weeks" :key="wk.weekIdx" class="flex flex-col gap-[3px]">
                <button
                  v-for="cell in wk.days"
                  :key="cell.date"
                  type="button"
                  class="size-[12px] rounded-[3px] border transition-transform hover:scale-115"
                  :class="[
                    cellBgClass(cell.level, cell.isFuture),
                    cell.isToday ? 'ring-1 ring-inset ring-primary' : '',
                    !cell.isFuture && focusedCell?.date === cell.date ? 'ring-1.5 ring-inset ring-foreground' : '',
                  ]"
                  :title="`${cell.date} (${cell.weekdayLabel}) · Git提交 ${cell.commits} · 文件变动 ${cell.files.length}`"
                  @mouseenter="hoveredCell = cell"
                  @click="selectedDateKey = cell.date"
                />
              </div>
            </div>
          </div>
        </div>
      </div>

      <!-- 右侧：等高可垂直滑动的当日脉搏详情区 -->
      <div
        v-if="focusedCell"
        class="flex max-h-40 min-h-[126px] min-w-0 flex-1 flex-col gap-2 overflow-hidden rounded-xl border border-border/60 bg-muted/30 p-2.5 text-xs lg:h-[126px]"
      >
        <div class="flex shrink-0 flex-wrap items-center gap-1.5">
          <span class="font-mono font-semibold">{{ focusedCell.date }}</span>
          <span class="text-muted-foreground">{{ focusedCell.weekdayLabel }}</span>
          <Badge v-if="focusedCell.commits > 0" variant="secondary" class="h-5 gap-1 px-1.5 font-mono text-[10px]">
            <GitCommitHorizontalIcon class="size-3" />
            <span>{{ focusedCell.commits }} 提交</span>
          </Badge>
          <Badge variant="outline" class="h-5 px-1.5 font-mono text-[10px]">
            {{ focusedCell.files.length }} 项资产/脚本更新
          </Badge>
        </div>

        <div class="min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
          <div v-if="focusedCell.commitSubjects.length" class="space-y-1 text-[11px] text-muted-foreground">
            <p
              v-for="(subj, si) in focusedCell.commitSubjects"
              :key="si"
              class="leading-snug break-words"
            >
              “{{ subj }}”
            </p>
          </div>

          <div v-if="focusedCell.files.length" class="flex flex-wrap items-center gap-1">
            <Button
              v-for="f in focusedCell.files.slice(0, 30)"
              :key="f.rel_path"
              variant="ghost"
              size="xs"
              class="h-5 max-w-44 truncate bg-background/85 px-1.5 font-mono text-[10px]"
              :title="f.rel_path"
              @click="jumpToTouchedFile(f.rel_path, f.kind)"
            >
              {{ f.rel_path.split("/").pop() }}
            </Button>
            <span v-if="focusedCell.files.length > 30" class="text-[10px] text-muted-foreground">
              +{{ focusedCell.files.length - 30 }} 项
            </span>
          </div>

          <p
            v-if="!focusedCell.commitSubjects.length && !focusedCell.files.length"
            class="text-[11px] text-muted-foreground"
          >
            当日无代码、计划或资产修改记录
          </p>
        </div>
      </div>
    </div>

    <!-- 放大弹窗：近 26 周大图热力图 + 全量提交与变动资产列表 -->
    <ExpandPreviewDialog
      v-model:open="expandedOpen"
      title="研发节奏热力图（近 26 周全览）"
      :description="`${summary.streakDays > 0 ? `连续推进 ${summary.streakDays} 天 · ` : ''}近 30 天活跃 ${summary.activeDays30} 天 · 累计 ${expandedSummary?.totalCommits ?? summary.totalCommits} 次 Git 提交`"
      max-width-class="sm:max-w-5xl"
    >
      <div v-if="expandedSummary" class="flex flex-col gap-4">
        <div class="overflow-x-auto rounded-2xl border border-border/70 bg-muted/20 p-4">
          <div class="inline-flex flex-col gap-1.5">
            <div class="flex items-center gap-[5px] pl-6 text-[11px] text-muted-foreground">
              <div
                v-for="wk in expandedSummary.weeks"
                :key="`em-${wk.weekIdx}`"
                class="w-[16px] shrink-0 overflow-visible whitespace-nowrap"
              >
                {{ wk.monthLabel }}
              </div>
            </div>

            <div class="flex items-start gap-2">
              <div class="flex w-4 shrink-0 flex-col gap-[5px] text-[10px] leading-[16px] text-muted-foreground">
                <span>一</span>
                <span>二</span>
                <span>三</span>
                <span>四</span>
                <span>五</span>
                <span>六</span>
                <span>日</span>
              </div>

              <div class="flex gap-[5px]">
                <div v-for="wk in expandedSummary.weeks" :key="`ew-${wk.weekIdx}`" class="flex flex-col gap-[5px]">
                  <button
                    v-for="cell in wk.days"
                    :key="`ec-${cell.date}`"
                    type="button"
                    class="size-[16px] rounded-[4px] border transition-transform hover:scale-115"
                    :class="[
                      cellBgClass(cell.level, cell.isFuture),
                      cell.isToday ? 'ring-1 ring-inset ring-primary' : '',
                      !cell.isFuture && selectedDateKey === cell.date ? 'ring-2 ring-inset ring-foreground' : '',
                    ]"
                    :title="`${cell.date} (${cell.weekdayLabel}) · 提交 ${cell.commits} · 文件变动 ${cell.files.length}`"
                    @click="selectedDateKey = cell.date"
                  />
                </div>
              </div>
            </div>
          </div>
        </div>

        <div
          v-if="focusedCell"
          class="space-y-3 rounded-2xl border border-border/70 bg-card p-4 text-xs"
        >
          <div class="flex flex-wrap items-center gap-2">
            <span class="font-mono text-sm font-semibold">{{ focusedCell.date }}</span>
            <span class="text-muted-foreground">{{ focusedCell.weekdayLabel }}</span>
            <Badge v-if="focusedCell.commits > 0" variant="secondary" class="gap-1 font-mono text-[11px]">
              <GitCommitHorizontalIcon class="size-3.5" />
              <span>{{ focusedCell.commits }} 次 Git 提交</span>
            </Badge>
            <Badge variant="outline" class="font-mono text-[11px]">
              {{ focusedCell.files.length }} 项资产/脚本更新
            </Badge>
          </div>

          <div v-if="focusedCell.commitSubjects.length" class="space-y-1">
            <p class="font-medium text-muted-foreground">Git 提交记录：</p>
            <div
              v-for="(subj, si) in focusedCell.commitSubjects"
              :key="`es-${si}`"
              class="rounded-xl bg-muted/40 px-3 py-1.5 font-mono text-[11px]"
            >
              {{ subj }}
            </div>
          </div>

          <div v-if="focusedCell.files.length" class="space-y-1.5">
            <p class="font-medium text-muted-foreground">涉及变更文件（点击直达）：</p>
            <div class="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
              <Button
                v-for="f in focusedCell.files.slice(0, 60)"
                :key="`ef-${f.rel_path}`"
                variant="outline"
                size="xs"
                class="h-auto justify-between gap-2 px-2.5 py-1.5 font-mono text-[11px]"
                @click="
                  expandedOpen = false;
                  jumpToTouchedFile(f.rel_path, f.kind);
                "
              >
                <span class="truncate">{{ f.rel_path }}</span>
                <Badge variant="secondary" class="shrink-0 text-[9px]">{{ f.kind }}</Badge>
              </Button>
            </div>
          </div>

          <p
            v-if="!focusedCell.commitSubjects.length && !focusedCell.files.length"
            class="py-4 text-center text-muted-foreground"
          >
            当日无代码、计划或资产修改记录（点击上方任意绿色格子查看详情）
          </p>
        </div>
      </div>
    </ExpandPreviewDialog>
  </section>
</template>
