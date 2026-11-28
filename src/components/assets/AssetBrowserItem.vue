<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import {
  BoxIcon,
  CheckIcon,
  DatabaseIcon,
  FileCode2Icon,
  FileIcon,
  FilmIcon,
  ImageIcon,
  MapIcon,
  PackageIcon,
  PaletteIcon,
  PauseIcon,
  PlayIcon,
  Volume2Icon,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import {
  getAssetStatusBadgeClass,
  getAssetTypeBadgeClass,
  getAssetTypeDotClass,
} from "@/lib/assetTheme";
import type { MaterialVisualMeta, UnityAsset } from "@/types/unity";

const props = defineProps<{
  asset: UnityAsset;
  mode: "grid" | "list";
  selected: boolean;
  checked?: boolean;
  hasSelection?: boolean;
  gitStatus?: string;
  thumbUrl?: string | null;
  imageDim?: { w: number; h: number };
  matVisual?: MaterialVisualMeta;
  matBaseThumbUrl?: string | null;
  summaryTags?: string[];
  isSupportedImage: boolean;
  isSupportedAudio: boolean;
  isPlayingAudio: boolean;
}>();

const emit = defineEmits<{
  (e: "select"): void;
  (e: "toggle-check"): void;
  (e: "visible"): void;
  (e: "toggle-audio"): void;
  (e: "img-load", dims: { w: number; h: number }): void;
}>();

const rootEl = ref<HTMLElement | null>(null);
let observer: IntersectionObserver | null = null;

onMounted(() => {
  if (!rootEl.value) return;
  observer = new IntersectionObserver(
    (entries) => {
      if (entries.some((e) => e.isIntersecting)) {
        emit("visible");
        observer?.disconnect();
        observer = null;
      }
    },
    { rootMargin: "160px" },
  );
  observer.observe(rootEl.value);
});

onBeforeUnmount(() => {
  observer?.disconnect();
  observer = null;
});

function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

function fileExt(relPath: string): string {
  return (relPath.split(".").pop() ?? "").toUpperCase();
}

function folderSubpath(relPath: string): string {
  const idx = relPath.lastIndexOf("/");
  return idx > 0 ? relPath.slice(0, idx) : "Assets";
}

function gitLabel(status?: string): string {
  if (!status) return "";
  if (status.includes("?") || status.includes("A")) return "新增";
  if (status.includes("M") || status.includes("R")) return "已改";
  return status.trim();
}

function stageToneClass(type: string): string {
  switch (type) {
    case "Prefab":
      return "bg-emerald-500/8 text-emerald-600 dark:text-emerald-400";
    case "Model":
      return "bg-sky-500/8 text-sky-600 dark:text-sky-400";
    case "Animation":
      return "bg-amber-500/8 text-amber-600 dark:text-amber-400";
    case "Material":
      return "bg-pink-500/8 text-pink-600 dark:text-pink-400";
    case "Texture":
      return "bg-cyan-500/8 text-cyan-600 dark:text-cyan-400";
    case "Script":
      return "bg-blue-500/8 text-blue-600 dark:text-blue-400";
    case "ScriptableObject":
      return "bg-violet-500/8 text-violet-600 dark:text-violet-400";
    case "Audio":
      return "bg-teal-500/8 text-teal-600 dark:text-teal-400";
    case "Scene":
      return "bg-purple-500/8 text-purple-600 dark:text-purple-400";
    default:
      return "bg-muted/60 text-muted-foreground";
  }
}

function typeIconComponent(type: string) {
  switch (type) {
    case "Prefab":
      return PackageIcon;
    case "Model":
      return BoxIcon;
    case "Animation":
      return FilmIcon;
    case "Material":
      return PaletteIcon;
    case "Texture":
      return ImageIcon;
    case "Script":
      return FileCode2Icon;
    case "ScriptableObject":
      return DatabaseIcon;
    case "Audio":
      return Volume2Icon;
    case "Scene":
      return MapIcon;
    default:
      return FileIcon;
  }
}

function onImgLoad(ev: Event) {
  const img = ev.target as HTMLImageElement | null;
  if (img?.naturalWidth && img?.naturalHeight) {
    emit("img-load", { w: img.naturalWidth, h: img.naturalHeight });
  }
}
</script>

<template>
  <!-- 一、图库网格卡片 -->
  <div
    v-if="mode === 'grid'"
    ref="rootEl"
    role="button"
    tabindex="0"
    class="group relative flex cursor-pointer flex-col overflow-hidden rounded-2xl border p-2 text-left transition-all select-none"
    :class="
      checked
        ? 'border-blue-500/70 bg-blue-500/5 ring-1 ring-blue-500/30'
        : selected
          ? 'border-primary/60 bg-primary/5 ring-1 ring-primary/25'
          : 'border-border/65 bg-background hover:border-border hover:bg-muted/35'
    "
    @click="emit('select')"
    @keydown.enter.prevent="emit('select')"
  >
    <!-- 顶部可视化预览舞台 -->
    <div
      class="relative flex aspect-[4/3] w-full items-center justify-center overflow-hidden rounded-xl border border-border/50"
      :class="
        (asset.asset_type === 'Texture' && thumbUrl) || (asset.asset_type === 'Material' && matBaseThumbUrl)
          ? 'asset-checkerboard'
          : stageToneClass(asset.asset_type)
      "
    >
      <!-- 1. 贴图真实缩略图 -->
      <template v-if="asset.asset_type === 'Texture'">
        <img
          v-if="thumbUrl"
          :src="thumbUrl"
          :alt="asset.name"
          class="h-full w-full object-contain p-1.5 transition-transform duration-200 group-hover:scale-[1.03]"
          loading="lazy"
          @load="onImgLoad"
        />
        <div v-else class="flex flex-col items-center gap-1 opacity-75">
          <ImageIcon class="size-7" />
          <span class="font-mono text-[10px]">
            {{ isSupportedImage ? "加载缩略图..." : `.${fileExt(asset.rel_path)} 贴图` }}
          </span>
        </div>
      </template>

      <!-- 2. 材质球色块 / 主贴图预览 -->
      <template v-else-if="asset.asset_type === 'Material'">
        <img
          v-if="matBaseThumbUrl"
          :src="matBaseThumbUrl"
          :alt="asset.name"
          class="h-full w-full object-cover opacity-90"
          loading="lazy"
        />
        <div
          v-if="matVisual?.color_rgba || !matBaseThumbUrl"
          class="relative flex items-center justify-center"
          :class="matBaseThumbUrl ? 'absolute right-2 bottom-7 size-8 rounded-full border-2 border-background shadow-md' : 'size-12 rounded-full border border-black/15 shadow-sm'"
          :style="{
            background: matVisual?.color_rgba
              ? `radial-gradient(circle at 32% 28%, rgba(255,255,255,0.65), transparent 42%), ${matVisual.color_rgba}`
              : 'radial-gradient(circle at 32% 28%, rgba(255,255,255,0.6), rgba(148,163,184,0.35))',
          }"
        >
          <span
            v-if="matVisual?.emission_hex"
            class="size-2.5 rounded-full border border-white/80"
            :style="{ backgroundColor: matVisual.emission_hex }"
            title="带自发光"
          />
        </div>
      </template>

      <!-- 3. 音频试听预览 -->
      <template v-else-if="asset.asset_type === 'Audio'">
        <div class="flex flex-col items-center gap-1.5">
          <button
            v-if="isSupportedAudio"
            type="button"
            class="flex size-10 items-center justify-center rounded-full border border-teal-500/35 bg-background/90 text-teal-600 shadow-xs transition-transform hover:scale-105 dark:text-teal-300"
            :title="isPlayingAudio ? '停止试听' : '试听音频'"
            @click.stop="emit('toggle-audio')"
          >
            <PauseIcon v-if="isPlayingAudio" class="size-4" />
            <PlayIcon v-else class="size-4 translate-x-0.5" />
          </button>
          <Volume2Icon v-else class="size-7 opacity-80" />
          <span class="font-mono text-[10px] opacity-80">
            {{ isPlayingAudio ? "正在试听..." : `.${fileExt(asset.rel_path)}` }}
          </span>
        </div>
      </template>

      <!-- 4. Prefab / 场景 / SO / 模型 / 动画 / 脚本：图标 + 关键组件/引用标签 -->
      <template v-else>
        <div class="flex max-w-[92%] flex-col items-center gap-1 px-1">
          <component :is="typeIconComponent(asset.asset_type)" class="size-6 opacity-85" />
          <div v-if="summaryTags?.length" class="flex flex-wrap justify-center gap-1">
            <span
              v-for="(tag, ti) in summaryTags.slice(0, 2)"
              :key="ti"
              class="max-w-[130px] truncate rounded-md bg-background/85 px-1.5 py-0.5 font-mono text-[9.5px] font-medium text-foreground/85 backdrop-blur-xs"
              :title="tag"
            >
              {{ tag }}
            </span>
          </div>
          <span v-else class="rounded-md bg-background/70 px-1.5 py-0.5 font-mono text-[9.5px] font-medium text-foreground/80">
            .{{ fileExt(asset.rel_path) }}
          </span>
        </div>
      </template>

      <!-- 左上角：多选框 + 类型标签 -->
      <div class="absolute top-1.5 left-1.5 flex items-center gap-1">
        <button
          type="button"
          class="flex size-5 items-center justify-center rounded-md border transition-opacity"
          :class="
            checked
              ? 'border-blue-600 bg-blue-600 text-white opacity-100'
              : hasSelection
                ? 'border-border bg-background/90 text-transparent opacity-100 hover:border-primary'
                : 'border-border bg-background/90 text-transparent opacity-0 group-hover:opacity-100 hover:border-primary'
          "
          title="勾选用于批量统一规格"
          @click.stop="emit('toggle-check')"
        >
          <CheckIcon class="size-3" />
        </button>

        <Badge
          variant="outline"
          class="h-5 gap-1 bg-background/90 px-1.5 text-[9.5px] backdrop-blur-xs"
          :class="getAssetTypeBadgeClass(asset.asset_type)"
        >
          <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass(asset.asset_type)" />
          <span>{{ asset.asset_type === "ScriptableObject" ? "SO" : asset.asset_type }}</span>
        </Badge>
      </div>

      <!-- 右上角：AI Git 变更 / 孤儿告警 -->
      <div class="absolute top-1.5 right-1.5 flex items-center gap-1">
        <Badge
          v-if="gitStatus"
          class="h-5 border-blue-500/40 bg-blue-600 px-1.5 text-[9.5px] text-white"
        >
          {{ gitLabel(gitStatus) }}
        </Badge>
        <Badge
          v-else-if="asset.status !== 'ok'"
          variant="outline"
          class="h-5 bg-background/90 px-1.5 text-[9.5px] backdrop-blur-xs"
          :class="getAssetStatusBadgeClass(asset.status)"
        >
          {{ asset.status === "orphan" ? "孤儿" : "告警" }}
        </Badge>
      </div>

      <!-- 底部角标：尺寸 / 体积 / 引用数 -->
      <div class="absolute inset-x-1.5 bottom-1.5 flex items-center justify-between gap-1">
        <span
          v-if="asset.asset_type === 'Texture' && imageDim"
          class="rounded bg-background/85 px-1.5 py-0.5 font-mono text-[9.5px] text-foreground/85 backdrop-blur-xs"
        >
          {{ imageDim.w }}×{{ imageDim.h }}
        </span>
        <span
          v-else-if="asset.asset_type === 'Material' && matVisual?.color_hex"
          class="rounded bg-background/85 px-1.5 py-0.5 font-mono text-[9.5px] text-foreground/85 backdrop-blur-xs"
        >
          {{ matVisual.color_hex }}
        </span>
        <span
          v-else
          class="rounded bg-background/80 px-1.5 py-0.5 font-mono text-[9.5px] text-muted-foreground backdrop-blur-xs"
        >
          引 {{ asset.refs.length }}
        </span>

        <span class="rounded bg-background/85 px-1.5 py-0.5 font-mono text-[9.5px] text-foreground/85 backdrop-blur-xs">
          {{ formatSize(asset.size_bytes) }}
        </span>
      </div>
    </div>

    <!-- 卡片底部文件名与目录 -->
    <div class="mt-2 px-0.5">
      <p class="truncate text-xs font-semibold" :title="asset.name">{{ asset.name }}</p>
      <p class="mt-0.5 truncate font-mono text-[10px] text-muted-foreground" :title="asset.rel_path">
        {{ folderSubpath(asset.rel_path) }}
      </p>
    </div>
  </div>

  <!-- 二、紧凑清单行（带多选框 + 36x36 迷你视觉缩略格 + 关键标签） -->
  <div
    v-else
    ref="rootEl"
    role="button"
    tabindex="0"
    class="group flex cursor-pointer items-center justify-between gap-2 rounded-xl border px-2 py-1.5 text-left transition-colors select-none"
    :class="
      checked
        ? 'border-blue-500/60 bg-blue-500/5'
        : selected
          ? 'border-primary/50 bg-primary/5'
          : 'border-transparent bg-muted/35 hover:bg-muted/70'
    "
    @click="emit('select')"
    @keydown.enter.prevent="emit('select')"
  >
    <div class="flex min-w-0 flex-1 items-center gap-2">
      <button
        type="button"
        class="flex size-4 shrink-0 items-center justify-center rounded border transition-colors"
        :class="
          checked
            ? 'border-blue-600 bg-blue-600 text-white'
            : 'border-border/80 bg-background text-transparent group-hover:border-primary/60'
        "
        title="勾选用于批量统一规格"
        @click.stop="emit('toggle-check')"
      >
        <CheckIcon class="size-2.5" />
      </button>

      <!-- 迷你 36x36 视觉 preview -->
      <div
        class="relative flex size-9 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-border/60"
        :class="asset.asset_type === 'Texture' && thumbUrl ? 'asset-checkerboard' : stageToneClass(asset.asset_type)"
      >
        <img
          v-if="asset.asset_type === 'Texture' && thumbUrl"
          :src="thumbUrl"
          :alt="asset.name"
          class="h-full w-full object-contain p-0.5"
          loading="lazy"
          @load="onImgLoad"
        />
        <template v-else-if="asset.asset_type === 'Material' && (matVisual?.color_rgba || matBaseThumbUrl)">
          <img
            v-if="matBaseThumbUrl"
            :src="matBaseThumbUrl"
            :alt="asset.name"
            class="h-full w-full object-cover"
            loading="lazy"
          />
          <span
            v-else
            class="size-5 rounded-full border border-black/15"
            :style="{ backgroundColor: matVisual?.color_rgba || undefined }"
          />
        </template>
        <button
          v-else-if="asset.asset_type === 'Audio' && isSupportedAudio"
          type="button"
          class="flex h-full w-full items-center justify-center hover:bg-teal-500/15"
          @click.stop="emit('toggle-audio')"
        >
          <PauseIcon v-if="isPlayingAudio" class="size-3.5" />
          <PlayIcon v-else class="size-3.5 translate-x-0.5" />
        </button>
        <component :is="typeIconComponent(asset.asset_type)" v-else class="size-4 opacity-85" />
      </div>

      <div class="min-w-0">
        <div class="flex items-center gap-1.5">
          <p class="truncate text-xs font-semibold">{{ asset.name }}</p>
          <Badge v-if="gitStatus" class="h-4 shrink-0 bg-blue-600 px-1 text-[9px] text-white">
            {{ gitLabel(gitStatus) }}
          </Badge>
        </div>
        <p class="truncate font-mono text-[10.5px] text-muted-foreground">
          {{ summaryTags?.length ? `${summaryTags.slice(0, 2).join(" · ")} · ${folderSubpath(asset.rel_path)}` : asset.rel_path }}
        </p>
      </div>
    </div>

    <div class="flex shrink-0 items-center gap-1">
      <Badge v-if="imageDim" variant="outline" class="hidden font-mono text-[10px] sm:inline-flex">
        {{ imageDim.w }}×{{ imageDim.h }}
      </Badge>
      <Badge variant="outline" class="font-mono text-[10px]">{{ formatSize(asset.size_bytes) }}</Badge>
      <Badge v-if="asset.status !== 'ok'" variant="outline" class="text-[10px]" :class="getAssetStatusBadgeClass(asset.status)">
        {{ asset.status === "orphan" ? "孤儿" : "告警" }}
      </Badge>
      <Badge variant="outline" class="gap-1 text-[10px]" :class="getAssetTypeBadgeClass(asset.asset_type)">
        <span class="size-1.5 rounded-full" :class="getAssetTypeDotClass(asset.asset_type)" />
        <span>{{ asset.asset_type === "ScriptableObject" ? "SO" : asset.asset_type }}</span>
      </Badge>
    </div>
  </div>
</template>

<style scoped>
.asset-checkerboard {
  background-color: rgba(128, 128, 128, 0.06);
  background-image:
    linear-gradient(45deg, rgba(120, 120, 120, 0.1) 25%, transparent 25%),
    linear-gradient(-45deg, rgba(120, 120, 120, 0.1) 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, rgba(120, 120, 120, 0.1) 75%),
    linear-gradient(-45deg, transparent 75%, rgba(120, 120, 120, 0.1) 75%);
  background-size: 14px 14px;
  background-position:
    0 0,
    0 7px,
    7px -7px,
    -7px 0;
}
</style>
