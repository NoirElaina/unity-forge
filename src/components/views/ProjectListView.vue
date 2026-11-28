<script setup lang="ts">
import { FolderOpenIcon, FolderPlusIcon, Loader2Icon, Trash2Icon } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import { useWorkbench } from "@/composables/useWorkbench";

const {
  recentProjects,
  loading,
  scanProgress,
  errorMsg,
  pickAndOpenProject,
  openProjectPath,
  removeRecentProject,
} = useWorkbench();

function formatTime(unixSecs: number): string {
  if (!unixSecs) return "";
  return new Date(unixSecs * 1000).toLocaleString("zh-CN", {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}
</script>

<template>
  <div v-if="loading" class="mx-auto flex h-full min-h-0 w-full max-w-lg items-center justify-center overflow-hidden">
    <Card class="w-full rounded-2xl shadow-none ring-border/75">
      <CardContent class="flex flex-col items-center gap-4 py-10 text-center">
        <Loader2Icon class="size-8 animate-spin text-primary" />
        <div class="space-y-1">
          <p class="text-base font-semibold">{{ scanProgress?.stage || "正在扫描 Unity 工程..." }}</p>
          <p class="max-w-md truncate font-mono text-xs text-muted-foreground">
            {{ scanProgress?.detail || "正在读取磁盘文件" }}
          </p>
        </div>
        <Progress :model-value="scanProgress?.percent ?? 15" class="h-2 w-full max-w-sm" />
      </CardContent>
    </Card>
  </div>

  <div v-else class="mx-auto flex h-full min-h-0 w-full max-w-3xl flex-col justify-center overflow-hidden py-4">
    <Card class="flex max-h-full min-h-0 flex-col overflow-hidden rounded-2xl shadow-none ring-border/75">
      <CardHeader class="shrink-0">
        <CardTitle>项目</CardTitle>
        <CardDescription>最近打开过的本地 Unity 工程</CardDescription>
        <CardAction>
          <Button size="sm" class="gap-1.5" @click="pickAndOpenProject">
            <FolderPlusIcon class="size-4" />
            <span>打开工程</span>
          </Button>
        </CardAction>
      </CardHeader>

      <CardContent class="flex min-h-0 flex-1 flex-col overflow-hidden">
        <p v-if="errorMsg" class="mb-4 shrink-0 text-xs text-destructive">{{ errorMsg }}</p>

        <div v-if="!recentProjects.length" class="flex flex-1 flex-col items-center justify-center gap-2 py-16 text-center">
          <FolderOpenIcon class="size-8 text-muted-foreground/40" />
          <p class="text-sm text-muted-foreground">暂无项目记录</p>
        </div>

        <div v-else class="grid min-h-0 flex-1 grid-cols-1 gap-3 overflow-y-auto pr-1 sm:grid-cols-2">
          <div
            v-for="rp in recentProjects"
            :key="rp.root_path"
            class="group flex cursor-pointer flex-col justify-between gap-3 rounded-2xl border border-border/60 bg-muted/30 p-4 transition-colors hover:bg-muted/70"
            @click="openProjectPath(rp.root_path)"
          >
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <p class="truncate text-sm font-semibold">{{ rp.name }}</p>
                <p class="mt-0.5 truncate font-mono text-[11px] text-muted-foreground">{{ rp.root_path }}</p>
              </div>
              <Button
                variant="ghost"
                size="icon-xs"
                class="opacity-0 transition-opacity group-hover:opacity-100"
                title="移除记录"
                @click.stop="removeRecentProject(rp.root_path)"
              >
                <Trash2Icon class="size-3.5 text-muted-foreground" />
              </Button>
            </div>

            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-1.5">
                <Badge variant="secondary" class="font-mono text-[11px]">{{ rp.unity_version }}</Badge>
                <Badge variant="outline" class="text-[11px]">{{ rp.asset_count }} 资产</Badge>
              </div>
              <span class="text-[11px] text-muted-foreground">{{ formatTime(rp.last_opened_at) }}</span>
            </div>
          </div>
        </div>
      </CardContent>
    </Card>
  </div>
</template>
