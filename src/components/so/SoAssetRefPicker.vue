<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { ImageIcon, SearchIcon, Unlink2Icon } from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useWorkbench } from "@/composables/useWorkbench";
import { getAssetTypeBadgeClass, getAssetTypeDotClass } from "@/lib/assetTheme";
import type { SoFieldDef, UnityAsset } from "@/types/unity";
import { isImageAssetPath } from "./soFieldUtils";

const props = defineProps<{
  open: boolean;
  field: SoFieldDef | null;
  currentResolved?: string;
}>();

const emit = defineEmits<{
  (e: "update:open", val: boolean): void;
  (e: "select", payload: { yamlRef: string; resolvedPath: string }): void;
}>();

const { project, buildUnityAssetRef, readAssetThumbnail, notify } = useWorkbench();

const query = ref("");
const typeFilter = ref("all");
const thumbCache = ref<Record<string, string>>({});

function defaultFilterForRawType(rawType?: string): string {
  const t = (rawType || "").toLowerCase();
  if (t === "gameobject" || t === "transform") return "Prefab";
  if (t === "audioclip") return "Audio";
  if (t === "sprite" || t === "texture2d" || t === "texture") return "Texture";
  if (t === "material") return "Material";
  if (t.endsWith("so") || t.endsWith("data") || t.endsWith("config")) return "ScriptableObject";
  return "all";
}

watch(
  () => [props.open, props.field] as const,
  ([open, field]) => {
    if (open) {
      query.value = "";
      typeFilter.value = defaultFilterForRawType(field?.raw_type);
    }
  },
);

const candidates = computed(() => {
  if (!project.value) return [];
  const q = query.value.trim().toLowerCase();
  return project.value.assets
    .filter((a) => a.asset_type !== "Script")
    .filter((a) => typeFilter.value === "all" || a.asset_type === typeFilter.value)
    .filter((a) => !q || a.name.toLowerCase().includes(q) || a.rel_path.toLowerCase().includes(q))
    .slice(0, 60);
});

watch(
  candidates,
  async (list) => {
    for (const item of list.slice(0, 12)) {
      if (isImageAssetPath(item.rel_path) && !thumbCache.value[item.rel_path]) {
        const dataUrl = await readAssetThumbnail(item.rel_path);
        if (dataUrl) {
          thumbCache.value = { ...thumbCache.value, [item.rel_path]: dataUrl };
        }
      }
    }
  },
  { immediate: true },
);

async function pickAsset(asset: UnityAsset) {
  try {
    const yamlRef = await buildUnityAssetRef(asset.rel_path, props.field?.raw_type || "");
    if (!yamlRef) return;
    emit("select", { yamlRef, resolvedPath: asset.rel_path });
    emit("update:open", false);
  } catch (err) {
    notify(`绑定引用失败: ${String(err)}`);
  }
}

function clearRef() {
  emit("select", { yamlRef: "{fileID: 0}", resolvedPath: "" });
  emit("update:open", false);
}
</script>

<template>
  <Dialog :open="open" @update:open="emit('update:open', $event)">
    <DialogContent class="flex max-h-[82vh] max-w-xl flex-col overflow-hidden sm:max-w-xl">
      <DialogHeader class="shrink-0">
        <DialogTitle>选择工程资产引用 · {{ field?.label || "" }}</DialogTitle>
        <DialogDescription class="font-mono text-[11px]">
          期望类型：{{ field?.raw_type || "Object" }}
          <span v-if="currentResolved"> · 当前：{{ currentResolved }}</span>
        </DialogDescription>
      </DialogHeader>

      <div class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-hidden py-1">
        <div class="relative shrink-0">
          <SearchIcon class="pointer-events-none absolute top-2.5 left-2.5 size-3.5 text-muted-foreground" />
          <Input v-model="query" placeholder="搜索 Prefab、音频、贴图或 SO 路径..." class="h-8 pl-8 text-xs" />
        </div>

        <Tabs v-model="typeFilter" class="shrink-0">
          <TabsList class="w-full justify-start overflow-x-auto">
            <TabsTrigger value="all" class="px-2.5 text-xs">全部</TabsTrigger>
            <TabsTrigger value="Prefab" class="px-2.5 text-xs">Prefab</TabsTrigger>
            <TabsTrigger value="Texture" class="px-2.5 text-xs">贴图/Sprite</TabsTrigger>
            <TabsTrigger value="Audio" class="px-2.5 text-xs">音频</TabsTrigger>
            <TabsTrigger value="ScriptableObject" class="px-2.5 text-xs">SO 数据</TabsTrigger>
            <TabsTrigger value="Material" class="px-2.5 text-xs">材质</TabsTrigger>
          </TabsList>
        </Tabs>

        <div class="min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
          <button
            v-for="asset in candidates"
            :key="asset.guid"
            type="button"
            class="flex w-full items-center justify-between gap-2.5 rounded-xl border border-border/60 bg-muted/25 px-3 py-2 text-left transition-colors hover:border-primary/40 hover:bg-muted/65"
            @click="pickAsset(asset)"
          >
            <div class="flex min-w-0 items-center gap-2.5">
              <div
                v-if="isImageAssetPath(asset.rel_path)"
                class="flex size-8 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-border/60 bg-background"
              >
                <img
                  v-if="thumbCache[asset.rel_path]"
                  :src="thumbCache[asset.rel_path]"
                  :alt="asset.name"
                  class="size-full object-contain"
                />
                <ImageIcon v-else class="size-3.5 text-muted-foreground" />
              </div>
              <div class="min-w-0">
                <p class="truncate text-xs font-medium">{{ asset.name }}</p>
                <p class="truncate font-mono text-[10px] text-muted-foreground">{{ asset.rel_path }}</p>
              </div>
            </div>
            <Badge variant="outline" class="shrink-0 gap-1 text-[10px]" :class="getAssetTypeBadgeClass(asset.asset_type)">
              <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass(asset.asset_type)" />
              <span>{{ asset.asset_type }}</span>
            </Badge>
          </button>

          <p v-if="!candidates.length" class="py-10 text-center text-xs text-muted-foreground">
            未找到匹配的工程资产
          </p>
        </div>
      </div>

      <DialogFooter class="shrink-0 justify-between sm:justify-between">
        <Button type="button" variant="outline" size="xs" class="gap-1.5" @click="clearRef">
          <Unlink2Icon class="size-3.5" />
          <span>置空 (None)</span>
        </Button>
        <Button type="button" variant="ghost" size="xs" @click="emit('update:open', false)">取消</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
