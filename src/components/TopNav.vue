<script setup lang="ts">
import {
  ArrowLeftIcon,
  FolderOpenIcon,
  GitBranchIcon,
  MoonIcon,
  PlugZapIcon,
  RefreshCwIcon,
  SearchIcon,
  SunIcon,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useAgentBridge } from "@/composables/useAgentBridge";
import { useWorkbench } from "@/composables/useWorkbench";
import type { AppView } from "@/types/unity";

const emit = defineEmits<{
  (e: "openCommand"): void;
  (e: "openApi"): void;
  (e: "openGit"): void;
  (e: "openProjectModal"): void;
}>();

const { activeView, project, isDark, toggleDark, loading, focusTaskCount, refreshProject, closeProject } =
  useWorkbench();
const { agentBridgeInfo } = useAgentBridge();

function onViewChange(val: string | number) {
  activeView.value = String(val) as AppView;
}
</script>

<template>
  <header class="z-40 shrink-0 border-b border-border/70 bg-background/95 backdrop-blur-md">
    <div class="mx-auto flex h-13 max-w-[1440px] items-center justify-between gap-2 px-5">
      <div class="flex min-w-0 items-center gap-2">
        <Button
          v-if="project"
          variant="ghost"
          size="icon-sm"
          title="返回项目列表"
          @click="closeProject"
        >
          <ArrowLeftIcon class="size-4" />
        </Button>

        <Button variant="outline" size="sm" class="gap-2 pr-3 pl-1.5" @click="emit('openProjectModal')">
          <span class="flex size-6 items-center justify-center rounded-full bg-primary text-[11px] font-bold text-primary-foreground">
            UF
          </span>
          <span class="max-w-36 truncate font-semibold">{{ project ? project.name : "Unity Forge" }}</span>
          <Badge v-if="project" variant="secondary" class="hidden font-mono text-[11px] sm:inline-flex">
            {{ project.unity_version }}
          </Badge>
          <FolderOpenIcon v-else class="size-3.5 text-muted-foreground" />
        </Button>

        <Button
          v-if="project"
          variant="ghost"
          size="icon-sm"
          :disabled="loading"
          title="重新扫描磁盘"
          @click="refreshProject"
        >
          <RefreshCwIcon class="size-3.5" :class="{ 'animate-spin': loading }" />
        </Button>
      </div>

      <Tabs v-if="project" :model-value="activeView" @update:model-value="onViewChange">
        <TabsList>
          <TabsTrigger value="overview" class="px-2.5 text-xs">总览</TabsTrigger>
          <TabsTrigger value="live" class="px-2.5 text-xs">Unity 控制</TabsTrigger>
          <TabsTrigger value="workflow" class="gap-1.5 px-2.5 text-xs">
            <span>工作流</span>
            <Badge v-if="focusTaskCount > 0" variant="secondary" class="h-4 min-w-4 px-1 font-mono text-[10px]">
              {{ focusTaskCount }}
            </Badge>
          </TabsTrigger>
          <TabsTrigger value="docs" class="px-2.5 text-xs">文档</TabsTrigger>
          <TabsTrigger value="scenes" class="px-2.5 text-xs">场景</TabsTrigger>
          <TabsTrigger value="assets" class="px-2.5 text-xs">资产</TabsTrigger>
          <TabsTrigger value="so" class="px-2.5 text-xs">SO 数据</TabsTrigger>
          <TabsTrigger value="ai" class="px-2.5 text-xs">AI 助手</TabsTrigger>
        </TabsList>
      </Tabs>

      <div class="flex items-center gap-2">
        <Button
          v-if="project"
          variant="ghost"
          size="sm"
          class="gap-1.5 text-muted-foreground"
          @click="emit('openGit')"
        >
          <GitBranchIcon class="size-3.5" />
          <span>Git {{ project.git_changes.length }}</span>
        </Button>

        <Button
          v-if="project"
          variant="secondary"
          size="sm"
          class="gap-2 text-muted-foreground"
          @click="emit('openCommand')"
        >
          <SearchIcon class="size-3.5" />
          <span class="hidden sm:inline">快速跳转</span>
          <kbd class="rounded bg-background px-1.5 py-0.5 font-mono text-[10px]">Ctrl K</kbd>
        </Button>

        <Button variant="outline" size="sm" class="gap-1.5" @click="emit('openApi')">
          <span
            class="size-1.5 rounded-full"
            :class="agentBridgeInfo?.running ? 'bg-emerald-500' : 'bg-muted-foreground/50'"
          />
          <PlugZapIcon class="size-3.5" />
          <span>{{ agentBridgeInfo?.running ? `AI 接口 :${agentBridgeInfo.port}` : "外部 AI 接口" }}</span>
        </Button>

        <Button variant="outline" size="icon-sm" title="切换明暗主题" @click="toggleDark()">
          <SunIcon v-if="isDark" class="size-4" />
          <MoonIcon v-else class="size-4" />
        </Button>
      </div>
    </div>
  </header>
</template>
