<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import AgentBridgeDialog from "@/components/AgentBridgeDialog.vue";
import TopNav from "@/components/TopNav.vue";
import GitReviewDialog from "@/components/GitReviewDialog.vue";
import KnowledgeBacklinksBar from "@/components/KnowledgeBacklinksBar.vue";
import AiCopilotView from "@/components/views/AiCopilotView.vue";
import AssetsView from "@/components/views/AssetsView.vue";
import DocsView from "@/components/views/DocsView.vue";
import LiveControlView from "@/components/views/LiveControlView.vue";
import OverviewView from "@/components/views/OverviewView.vue";
import ProjectListView from "@/components/views/ProjectListView.vue";
import ScenesView from "@/components/views/ScenesView.vue";
import SoStudioView from "@/components/views/SoStudioView.vue";
import WorkflowView from "@/components/views/WorkflowView.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from "@/components/ui/sheet";
import { useAgentBridge } from "@/composables/useAgentBridge";
import { useWorkbench } from "@/composables/useWorkbench";
import { getAssetStatusBadgeClass, getAssetTypeBadgeClass, getAssetTypeDotClass } from "@/lib/assetTheme";

const {
  activeView,
  project,
  loading,
  inspectorState,
  toastMsg,
  recentProjects,
  selectedAssetPath,
  selectedScenePath,
  selectedSoSchemaIdx,
  selectedSoInstanceIdx,
  activeDocId,
  loadRecentProjects,
  closeProject,
  pickAndOpenProject,
  openProjectPath,
  createSampleUnityProject,
  attachAssetToAi,
} = useWorkbench();

const { startAgentBridgeListeners } = useAgentBridge();

const cmdOpen = ref(false);
const apiModalOpen = ref(false);
const gitModalOpen = ref(false);
const projectModalOpen = ref(false);
const manualPath = ref("");

const inspectedAsset = computed(() => {
  if (!project.value || inspectorState.value.kind !== "asset") return null;
  return (
    project.value.assets.find(
      (a) => a.rel_path === inspectorState.value.target || a.name === inspectorState.value.target,
    ) ?? null
  );
});

const inspectedSo = computed(() => {
  if (!project.value || inspectorState.value.kind !== "so") return null;
  for (let si = 0; si < project.value.so_schemas.length; si++) {
    const s = project.value.so_schemas[si];
    const ri = s.instances.findIndex((i) => i.id === inspectorState.value.target);
    if (ri >= 0) return { schema: s, instance: s.instances[ri], si, ri };
  }
  return null;
});

function onKeyDown(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k" && project.value) {
    e.preventDefault();
    cmdOpen.value = !cmdOpen.value;
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKeyDown);
  void loadRecentProjects();
  void startAgentBridgeListeners();
});
onUnmounted(() => window.removeEventListener("keydown", onKeyDown));

function jumpAsset(relPath: string) {
  selectedAssetPath.value = relPath;
  activeView.value = "assets";
  cmdOpen.value = false;
  inspectorState.value.open = false;
}

function jumpScene(relPath: string) {
  selectedScenePath.value = relPath;
  activeView.value = "scenes";
  cmdOpen.value = false;
  inspectorState.value.open = false;
}

function jumpSo(si: number, ri: number) {
  selectedSoSchemaIdx.value = si;
  selectedSoInstanceIdx.value = ri;
  activeView.value = "so";
  cmdOpen.value = false;
  inspectorState.value.open = false;
}

function jumpDoc(docId: string) {
  activeDocId.value = docId;
  activeView.value = "docs";
  cmdOpen.value = false;
}
</script>

<template>
  <div class="flex h-screen flex-col overflow-hidden bg-zinc-50/85 text-foreground dark:bg-zinc-950">
    <TopNav
      @open-command="cmdOpen = true"
      @open-api="apiModalOpen = true"
      @open-git="gitModalOpen = true"
      @open-project-modal="projectModalOpen = true"
    />

    <main class="mx-auto flex min-h-0 w-full max-w-[1440px] flex-1 flex-col overflow-hidden px-5 py-4">
      <ProjectListView v-if="loading || !project" />
      <OverviewView v-else-if="activeView === 'overview'" />
      <LiveControlView v-else-if="activeView === 'live'" />
      <WorkflowView v-else-if="activeView === 'workflow'" />
      <DocsView v-else-if="activeView === 'docs'" />
      <ScenesView v-else-if="activeView === 'scenes'" />
      <AssetsView v-else-if="activeView === 'assets'" />
      <SoStudioView v-else-if="activeView === 'so'" />
      <AiCopilotView v-else />
    </main>

    <!-- 全局 Ctrl+K 命令面板 -->
    <CommandDialog v-model:open="cmdOpen">
      <CommandInput placeholder="搜索场景、工程资产、ScriptableObject 或文档..." />
      <CommandList>
        <CommandEmpty>未找到匹配项</CommandEmpty>
        <CommandGroup v-if="project?.scenes.length" heading="场景">
          <CommandItem
            v-for="sc in project.scenes"
            :key="sc.guid"
            :value="`${sc.name} ${sc.rel_path}`"
            @select="jumpScene(sc.rel_path)"
          >
            <span class="truncate">{{ sc.name }}</span>
            <Badge variant="outline" class="ml-auto font-mono text-[11px]">
              {{ sc.build_enabled && sc.build_index !== null ? `#${sc.build_index}` : "Scene" }}
            </Badge>
          </CommandItem>
        </CommandGroup>
        <CommandGroup v-if="project?.docs.length" heading="文档">
          <CommandItem
            v-for="d in project.docs"
            :key="d.id"
            :value="d.title"
            @select="jumpDoc(d.id)"
          >
            {{ d.filename }}
          </CommandItem>
        </CommandGroup>
        <CommandGroup v-if="project?.assets.length" heading="资产">
          <CommandItem
            v-for="a in project.assets.slice(0, 20)"
            :key="a.guid"
            :value="a.rel_path"
            @select="jumpAsset(a.rel_path)"
          >
            <span class="truncate">{{ a.rel_path }}</span>
            <Badge variant="outline" class="ml-auto shrink-0 gap-1 text-[10px]" :class="getAssetTypeBadgeClass(a.asset_type)">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass(a.asset_type)" />
              <span>{{ a.asset_type }}</span>
            </Badge>
          </CommandItem>
        </CommandGroup>
        <CommandGroup v-if="project?.so_schemas.length" heading="ScriptableObject">
          <template v-for="(s, si) in project.so_schemas" :key="s.script_guid">
            <CommandItem
              v-for="(inst, ri) in s.instances"
              :key="inst.guid"
              :value="`${s.name} ${inst.id}`"
              @select="jumpSo(si, ri)"
            >
              <span>{{ inst.id }}</span>
              <Badge variant="outline" class="ml-auto text-[11px]">{{ s.name }}</Badge>
            </CommandItem>
          </template>
        </CommandGroup>
      </CommandList>
    </CommandDialog>

    <!-- 打开/切换工程弹窗 -->
    <Dialog v-model:open="projectModalOpen">
      <DialogContent>
        <DialogHeader>
          <DialogTitle>切换 Unity 工程目录</DialogTitle>
          <DialogDescription>输入或浏览包含 Assets/ 的本地 Unity 工程根目录。</DialogDescription>
        </DialogHeader>
        <div class="space-y-3 py-2">
          <div class="flex gap-2">
            <Input v-model="manualPath" placeholder="例如：D:\UnityProjects\MyGame" />
            <Button
              variant="secondary"
              @click="
                projectModalOpen = false;
                openProjectPath(manualPath);
              "
            >
              打开
            </Button>
          </div>
          <div class="flex flex-wrap gap-2">
            <Button
              size="sm"
              @click="
                projectModalOpen = false;
                pickAndOpenProject();
              "
            >
              浏览文件夹
            </Button>
            <Button
              v-if="project"
              variant="outline"
              size="sm"
              @click="
                projectModalOpen = false;
                closeProject();
              "
            >
              返回项目列表
            </Button>
            <Button
              variant="ghost"
              size="sm"
              @click="
                projectModalOpen = false;
                createSampleUnityProject();
              "
            >
              生成测试工程
            </Button>
          </div>
          <div v-if="recentProjects.length" class="space-y-1.5 pt-2">
            <p class="text-xs text-muted-foreground">最近工程</p>
            <Button
              v-for="rp in recentProjects"
              :key="rp.root_path"
              variant="ghost"
              size="xs"
              class="w-full justify-between font-mono text-xs"
              @click="
                projectModalOpen = false;
                openProjectPath(rp.root_path);
              "
            >
              <span class="truncate">{{ rp.name }}</span>
              <span class="ml-2 text-muted-foreground">{{ rp.unity_version }}</span>
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>

    <!-- 外部 AI 协作接口（MCP & REST + 可选内嵌 Key） -->
    <AgentBridgeDialog v-model:open="apiModalOpen" />

    <!-- Git 语义 Diff 与 SmartMerge 检查弹窗 -->
    <GitReviewDialog v-model:open="gitModalOpen" />

    <!-- 右侧轻量详情抽屉 -->
    <Sheet v-model:open="inspectorState.open">
      <SheetContent>
        <SheetHeader>
          <SheetTitle>{{ inspectorState.target.split("/").pop() || "详情" }}</SheetTitle>
          <SheetDescription class="font-mono text-xs">{{ inspectorState.target }}</SheetDescription>
        </SheetHeader>

        <div v-if="inspectedAsset" class="space-y-4 p-4">
          <div class="flex gap-2">
            <Badge variant="outline" class="gap-1" :class="getAssetTypeBadgeClass(inspectedAsset.asset_type)">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass(inspectedAsset.asset_type)" />
              <span>{{ inspectedAsset.asset_type }}</span>
            </Badge>
            <Badge
              variant="outline"
              :class="inspectedAsset.status === 'ok' ? '' : getAssetStatusBadgeClass(inspectedAsset.status)"
            >
              {{ inspectedAsset.issue || "正常" }}
            </Badge>
          </div>
          <KnowledgeBacklinksBar :rel-path="inspectedAsset.rel_path" />
          <pre class="max-h-72 overflow-auto rounded-2xl bg-muted p-3 font-mono text-[11px]">{{ inspectedAsset.yaml_preview || "无文本预览" }}</pre>
          <div class="flex gap-2">
            <Button size="sm" class="flex-1" @click="jumpAsset(inspectedAsset.rel_path)">前往资产图谱</Button>
            <Button
              size="sm"
              variant="outline"
              @click="
                inspectorState.open = false;
                attachAssetToAi(inspectedAsset.rel_path);
              "
            >
              挂载问 AI
            </Button>
          </div>
        </div>

        <div v-else-if="inspectedSo" class="space-y-4 p-4">
          <KnowledgeBacklinksBar :rel-path="inspectedSo.instance.rel_path" :so-id="inspectedSo.instance.id" />
          <div
            v-for="(v, k) in inspectedSo.instance.values"
            :key="k"
            class="flex justify-between rounded-xl bg-muted/50 px-3 py-2 text-xs"
          >
            <span class="text-muted-foreground">{{ k }}</span>
            <span class="font-mono font-medium">{{ v }}</span>
          </div>
          <Button size="sm" class="w-full" @click="jumpSo(inspectedSo.si, inspectedSo.ri)">前往 SO 数据台</Button>
        </div>

        <div v-else class="p-4 text-sm text-destructive">
          在当前工程磁盘索引中未找到该目标。
        </div>
      </SheetContent>
    </Sheet>

    <!-- 轻量提示胶囊 -->
    <div
      v-if="toastMsg"
      class="fixed right-5 bottom-5 z-50 rounded-full border border-border bg-card px-4 py-2 text-xs font-medium shadow-lg"
    >
      {{ toastMsg }}
    </div>
  </div>
</template>
