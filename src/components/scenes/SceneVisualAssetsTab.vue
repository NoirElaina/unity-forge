<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import {
  ArrowUpRightIcon,
  DatabaseIcon,
  ImageIcon,
  PackageIcon,
  PaletteIcon,
  PauseIcon,
  PlayIcon,
  SparklesIcon,
  Volume2Icon,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useVisualAssetCache, isSupportedPreviewAudio, isSupportedPreviewImage } from "@/composables/useVisualAssetCache";
import { getAssetTypeDotClass } from "@/lib/assetTheme";
import { formatAssetSize, isCoreProjectAsset } from "@/lib/projectPaths";
import { getSceneEnv } from "@/lib/sceneHealth";
import type { UnityAsset, UnitySceneSummary } from "@/types/unity";

const props = defineProps<{
  scene: UnitySceneSummary;
  assets: UnityAsset[];
  assetByPath: Map<string, UnityAsset>;
  guidToRelPath: Map<string, string>;
}>();

const emit = defineEmits<{
  (e: "jump-asset", relPath: string): void;
}>();

const {
  thumbUrls,
  imageDims,
  materialVisuals,
  playingAudioKey,
  keyOf,
  ensureThumbnail,
  recordImageDims,
  ensureMaterials,
  toggleAudioPreview,
  stopAudio,
} = useVisualAssetCache();

const search = ref("");
const category = ref<"all" | "prefab" | "material" | "texture" | "media">("all");
const onlyCore = ref(true);

const depAssets = computed(() => {
  const pathSet = new Set(props.scene.deps);
  const sky = getSceneEnv(props.scene).skybox_material_path;
  if (sky) pathSet.add(sky);

  const list: UnityAsset[] = [];
  for (const p of pathSet) {
    const found = props.assetByPath.get(p);
    if (found && found.asset_type !== "Script") {
      list.push(found);
    }
  }
  return list;
});

const prefabsList = computed(() => props.scene.placed_prefabs);

const materialAssets = computed(() => depAssets.value.filter((a) => a.asset_type === "Material"));
const textureAssets = computed(() => depAssets.value.filter((a) => a.asset_type === "Texture"));
const mediaAssets = computed(() =>
  depAssets.value.filter((a) => a.asset_type !== "Material" && a.asset_type !== "Texture" && a.asset_type !== "Prefab"),
);

const hasAnyCoreItem = computed(
  () =>
    prefabsList.value.some((p) => isCoreProjectAsset(p.rel_path)) ||
    materialAssets.value.some((m) => isCoreProjectAsset(m.rel_path)) ||
    textureAssets.value.some((t) => isCoreProjectAsset(t.rel_path)) ||
    mediaAssets.value.some((m) => isCoreProjectAsset(m.rel_path)),
);

watch(
  () => props.scene.rel_path,
  () => {
    onlyCore.value = hasAnyCoreItem.value;
    void ensureMaterials(
      materialAssets.value.map((m) => m.rel_path),
      props.guidToRelPath,
    );
    for (const tex of textureAssets.value.slice(0, 48)) {
      if (isSupportedPreviewImage(tex.rel_path)) ensureThumbnail(tex.rel_path);
    }
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  stopAudio();
});

function matchesFilter(name: string, relPath: string): boolean {
  if (onlyCore.value && !isCoreProjectAsset(relPath)) return false;
  const q = search.value.trim().toLowerCase();
  if (!q) return true;
  return name.toLowerCase().includes(q) || relPath.toLowerCase().includes(q);
}

const visiblePrefabs = computed(() =>
  prefabsList.value.filter((p) => matchesFilter(p.name, p.rel_path)),
);
const visibleMaterials = computed(() =>
  materialAssets.value.filter((m) => matchesFilter(m.name, m.rel_path)),
);
const visibleTextures = computed(() =>
  textureAssets.value.filter((t) => matchesFilter(t.name, t.rel_path)),
);
const visibleMedia = computed(() =>
  mediaAssets.value.filter((m) => matchesFilter(m.name, m.rel_path)),
);

watch(visibleTextures, (list) => {
  for (const tex of list.slice(0, 48)) {
    if (isSupportedPreviewImage(tex.rel_path)) ensureThumbnail(tex.rel_path);
  }
});

const hiddenVendorCount = computed(() => {
  if (!onlyCore.value) return 0;
  const hiddenP = prefabsList.value.filter((p) => !isCoreProjectAsset(p.rel_path)).length;
  const hiddenM = materialAssets.value.filter((m) => !isCoreProjectAsset(m.rel_path)).length;
  const hiddenT = textureAssets.value.filter((t) => !isCoreProjectAsset(t.rel_path)).length;
  const hiddenO = mediaAssets.value.filter((o) => !isCoreProjectAsset(o.rel_path)).length;
  return hiddenP + hiddenM + hiddenT + hiddenO;
});

function matThumb(relPath: string): string | null {
  const mv = materialVisuals.value[keyOf(relPath)];
  if (!mv?.main_tex_guid) return null;
  const texPath = props.guidToRelPath.get(mv.main_tex_guid);
  return texPath ? (thumbUrls.value[keyOf(texPath)] ?? null) : null;
}

function folderTag(relPath: string): string {
  const parts = relPath.split("/");
  if (parts.length >= 3) return `${parts[1]}/${parts[2]}`;
  return parts.slice(0, -1).join("/") || "Assets";
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col gap-3 overflow-hidden">
    <!-- 筛选条 -->
    <div class="flex shrink-0 flex-wrap items-center gap-2">
      <Input v-model="search" placeholder="筛选场景内 Prefab / 材质 / 贴图..." class="h-7 w-52 text-xs" />

      <div class="flex flex-wrap items-center gap-1">
        <Button
          size="xs"
          :variant="category === 'all' ? 'secondary' : 'ghost'"
          class="h-7 text-[11px]"
          @click="category = 'all'"
        >
          全部视觉项
        </Button>
        <Button
          size="xs"
          :variant="category === 'prefab' ? 'secondary' : 'ghost'"
          class="h-7 gap-1 text-[11px]"
          @click="category = 'prefab'"
        >
          <span class="size-1.5 rounded-full bg-blue-500" />
          <span>Prefab ({{ visiblePrefabs.length }})</span>
        </Button>
        <Button
          size="xs"
          :variant="category === 'material' ? 'secondary' : 'ghost'"
          class="h-7 gap-1 text-[11px]"
          @click="category = 'material'"
        >
          <span class="size-1.5 rounded-full bg-pink-500" />
          <span>材质 ({{ visibleMaterials.length }})</span>
        </Button>
        <Button
          size="xs"
          :variant="category === 'texture' ? 'secondary' : 'ghost'"
          class="h-7 gap-1 text-[11px]"
          @click="category = 'texture'"
        >
          <span class="size-1.5 rounded-full bg-emerald-500" />
          <span>贴图 ({{ visibleTextures.length }})</span>
        </Button>
        <Button
          size="xs"
          :variant="category === 'media' ? 'secondary' : 'ghost'"
          class="h-7 gap-1 text-[11px]"
          @click="category = 'media'"
        >
          <span class="size-1.5 rounded-full bg-violet-500" />
          <span>音频与数据 ({{ visibleMedia.length }})</span>
        </Button>
      </div>

      <button
        type="button"
        class="ml-auto rounded-lg border px-2.5 py-1 text-[11px] font-medium transition-colors"
        :class="
          onlyCore
            ? 'border-primary/40 bg-primary/8 text-foreground'
            : 'border-border/70 text-muted-foreground hover:text-foreground'
        "
        @click="onlyCore = !onlyCore"
      >
        {{ onlyCore ? `仅项目核心${hiddenVendorCount ? `（已折 ${hiddenVendorCount} 项插件资产）` : ""}` : "含插件/三方资产" }}
      </button>
    </div>

    <!-- 视觉分组滚动区 -->
    <div class="min-h-0 flex-1 space-y-5 overflow-y-auto pr-1">
      <!-- 1. 放置的 Prefab 卡片 -->
      <section v-if="(category === 'all' || category === 'prefab') && visiblePrefabs.length">
        <div class="mb-2 flex items-center gap-2 text-xs font-semibold">
          <PackageIcon class="size-3.5 text-blue-500" />
          <span>场景放置的 Prefab</span>
          <Badge variant="secondary" class="font-mono text-[10px]">{{ visiblePrefabs.length }}</Badge>
        </div>

        <div class="grid grid-cols-1 gap-2 sm:grid-cols-2 xl:grid-cols-3">
          <button
            v-for="pf in visiblePrefabs"
            :key="pf.rel_path"
            type="button"
            class="group flex items-center gap-2.5 rounded-xl border border-border/60 bg-muted/25 p-2.5 text-left transition-colors hover:border-primary/40 hover:bg-muted/55"
            @click="emit('jump-asset', pf.rel_path)"
          >
            <div class="flex size-9 shrink-0 items-center justify-center rounded-lg border border-blue-500/25 bg-blue-500/10 text-blue-600 dark:text-blue-400">
              <PackageIcon class="size-4" />
            </div>
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-1.5">
                <span class="truncate text-xs font-semibold">{{ pf.name }}</span>
                <Badge variant="secondary" class="h-4 shrink-0 px-1.5 font-mono text-[10px]">×{{ pf.count }}</Badge>
              </div>
              <p class="mt-0.5 truncate text-[10px] text-muted-foreground">{{ folderTag(pf.rel_path) }}</p>
            </div>
            <ArrowUpRightIcon class="size-3.5 shrink-0 text-muted-foreground opacity-60 group-hover:opacity-100" />
          </button>
        </div>
      </section>

      <!-- 2. 场景用到的材质色球 -->
      <section v-if="(category === 'all' || category === 'material') && visibleMaterials.length">
        <div class="mb-2 flex items-center gap-2 text-xs font-semibold">
          <PaletteIcon class="size-3.5 text-pink-500" />
          <span>场景材质球</span>
          <Badge variant="secondary" class="font-mono text-[10px]">{{ visibleMaterials.length }}</Badge>
        </div>

        <div class="grid grid-cols-[repeat(auto-fill,minmax(160px,1fr))] gap-2.5">
          <button
            v-for="mat in visibleMaterials"
            :key="mat.guid"
            type="button"
            class="group flex flex-col gap-2 rounded-xl border border-border/60 bg-muted/25 p-2.5 text-left transition-colors hover:border-primary/40 hover:bg-muted/55"
            @click="emit('jump-asset', mat.rel_path)"
          >
            <div class="flex items-center gap-2.5">
              <div
                class="relative size-10 shrink-0 rounded-full border border-black/15 shadow-inner dark:border-white/15"
                :style="{
                  background: materialVisuals[keyOf(mat.rel_path)]?.color_rgba
                    ? `radial-gradient(circle at 32% 28%, rgba(255,255,255,0.65), transparent 45%), ${materialVisuals[keyOf(mat.rel_path)].color_rgba}`
                    : 'radial-gradient(circle at 32% 28%, rgba(255,255,255,0.55), rgba(148,163,184,0.35))',
                }"
              >
                <img
                  v-if="matThumb(mat.rel_path) && !materialVisuals[keyOf(mat.rel_path)]?.color_rgba"
                  :src="matThumb(mat.rel_path)!"
                  class="size-full rounded-full object-cover"
                />
                <span
                  v-if="materialVisuals[keyOf(mat.rel_path)]?.emission_hex"
                  class="absolute -right-0.5 -bottom-0.5 size-3 rounded-full border border-background"
                  :style="{ backgroundColor: materialVisuals[keyOf(mat.rel_path)]!.emission_hex! }"
                  title="含自发光"
                />
              </div>
              <div class="min-w-0 flex-1">
                <p class="truncate text-xs font-semibold">{{ mat.name }}</p>
                <p class="mt-0.5 truncate font-mono text-[10px] text-muted-foreground">
                  {{ materialVisuals[keyOf(mat.rel_path)]?.color_hex || "点击调色" }}
                </p>
              </div>
            </div>
          </button>
        </div>
      </section>

      <!-- 3. 场景贴图缩略图墙 -->
      <section v-if="(category === 'all' || category === 'texture') && visibleTextures.length">
        <div class="mb-2 flex items-center gap-2 text-xs font-semibold">
          <ImageIcon class="size-3.5 text-emerald-500" />
          <span>场景贴图与精灵</span>
          <Badge variant="secondary" class="font-mono text-[10px]">{{ visibleTextures.length }}</Badge>
        </div>

        <div class="grid grid-cols-[repeat(auto-fill,minmax(136px,1fr))] gap-2.5">
          <button
            v-for="tex in visibleTextures"
            :key="tex.guid"
            type="button"
            class="group flex flex-col overflow-hidden rounded-xl border border-border/60 bg-muted/25 text-left transition-colors hover:border-primary/40"
            @click="emit('jump-asset', tex.rel_path)"
          >
            <div class="scene-checkerboard flex h-24 w-full items-center justify-center overflow-hidden p-1.5">
              <img
                v-if="thumbUrls[keyOf(tex.rel_path)]"
                :src="thumbUrls[keyOf(tex.rel_path)]!"
                class="max-h-full max-w-full rounded object-contain"
                @load="(e) => {
                  const im = e.target as HTMLImageElement;
                  recordImageDims(tex.rel_path, im.naturalWidth, im.naturalHeight);
                }"
              />
              <ImageIcon v-else class="size-6 text-emerald-500/70" />
            </div>
            <div class="border-t border-border/40 p-2">
              <p class="truncate text-[11px] font-medium">{{ tex.name }}</p>
              <p class="mt-0.5 flex items-center justify-between font-mono text-[10px] text-muted-foreground">
                <span>
                  {{ imageDims[keyOf(tex.rel_path)] ? `${imageDims[keyOf(tex.rel_path)].w}×${imageDims[keyOf(tex.rel_path)].h}` : formatAssetSize(tex.size_bytes) }}
                </span>
              </p>
            </div>
          </button>
        </div>
      </section>

      <!-- 4. 音频 / SO 数据 / 模型等其他引用资产 -->
      <section v-if="(category === 'all' || category === 'media') && visibleMedia.length">
        <div class="mb-2 flex items-center gap-2 text-xs font-semibold">
          <DatabaseIcon class="size-3.5 text-violet-500" />
          <span>音频、SO 配置与模型</span>
          <Badge variant="secondary" class="font-mono text-[10px]">{{ visibleMedia.length }}</Badge>
        </div>

        <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
          <div
            v-for="item in visibleMedia"
            :key="item.guid"
            class="flex items-center justify-between gap-2 rounded-xl border border-border/60 bg-muted/25 px-3 py-2"
          >
            <button
              type="button"
              class="flex min-w-0 flex-1 items-center gap-2 text-left"
              @click="emit('jump-asset', item.rel_path)"
            >
              <span class="size-2 shrink-0 rounded-full" :class="getAssetTypeDotClass(item.asset_type)" />
              <div class="min-w-0 flex-1">
                <p class="truncate text-xs font-medium">{{ item.name }}</p>
                <p class="truncate font-mono text-[10px] text-muted-foreground">{{ folderTag(item.rel_path) }}</p>
              </div>
            </button>
            <div class="flex shrink-0 items-center gap-1.5">
              <Button
                v-if="item.asset_type === 'Audio' && isSupportedPreviewAudio(item.rel_path)"
                variant="outline"
                size="xs"
                class="h-6 gap-1 px-2 text-[10px]"
                @click="toggleAudioPreview(item.rel_path)"
              >
                <PauseIcon v-if="playingAudioKey === keyOf(item.rel_path)" class="size-3" />
                <PlayIcon v-else class="size-3" />
                <Volume2Icon v-if="playingAudioKey === keyOf(item.rel_path)" class="size-3 text-fuchsia-500" />
              </Button>
              <Badge variant="outline" class="font-mono text-[10px]">{{ item.asset_type }}</Badge>
            </div>
          </div>
        </div>
      </section>

      <!-- 空状态 -->
      <div
        v-if="!visiblePrefabs.length && !visibleMaterials.length && !visibleTextures.length && !visibleMedia.length"
        class="flex flex-col items-center justify-center rounded-2xl border border-dashed border-border/60 py-12 text-center text-xs text-muted-foreground"
      >
        <SparklesIcon class="mb-2 size-5 opacity-60" />
        <p>{{ hiddenVendorCount > 0 ? `当前筛选隐藏了 ${hiddenVendorCount} 项插件三方资产` : "当前分类下暂无匹配的视觉资产" }}</p>
        <Button v-if="onlyCore && hiddenVendorCount > 0" variant="outline" size="xs" class="mt-3" @click="onlyCore = false">
          显示含插件在内的全部依赖资产
        </Button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.scene-checkerboard {
  background-color: rgba(128, 128, 128, 0.06);
  background-image:
    linear-gradient(45deg, rgba(120, 120, 120, 0.1) 25%, transparent 25%),
    linear-gradient(-45deg, rgba(120, 120, 120, 0.1) 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, rgba(120, 120, 120, 0.1) 75%),
    linear-gradient(-45deg, transparent 75%, rgba(120, 120, 120, 0.1) 75%);
  background-size: 14px 14px;
  background-position: 0 0, 0 7px, 7px -7px, -7px 0;
}
</style>
