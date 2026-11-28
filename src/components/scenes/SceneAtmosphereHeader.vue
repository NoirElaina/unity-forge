<script setup lang="ts">
import { computed } from "vue";
import {
  AlertTriangleIcon,
  CameraIcon,
  CloudFogIcon,
  FolderOpenIcon,
  Gamepad2Icon,
  LayersIcon,
  LayoutGridIcon,
  MountainIcon,
  PackageCheckIcon,
  PlayIcon,
  ShieldAlertIcon,
  SparklesIcon,
  SunIcon,
  Volume2Icon,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { formatAssetSize } from "@/lib/projectPaths";
import { getSceneEnv, type SceneHealthFinding } from "@/lib/sceneHealth";
import type { MaterialVisualMeta, UnitySceneSummary } from "@/types/unity";

const props = defineProps<{
  scene: UnitySceneSummary;
  findings: SceneHealthFinding[];
  isOpenInUnity: boolean;
  isLiveConnected: boolean;
  busyAction: string | null;
  skyboxMaterialVisual?: MaterialVisualMeta;
}>();

const emit = defineEmits<{
  (e: "open-in-unity"): void;
  (e: "toggle-build"): void;
  (e: "jump-asset", relPath: string): void;
  (e: "add-task"): void;
  (e: "ask-ai"): void;
  (e: "reveal"): void;
  (e: "open-audit-tab"): void;
}>();

const env = computed(() => getSceneEnv(props.scene));

const urgentFindings = computed(() =>
  props.findings.filter((f) => f.severity === "error" || f.severity === "warn"),
);

const skyboxLabel = computed(() => {
  if (env.value.skybox_material_path) {
    return env.value.skybox_material_path.split("/").pop() || env.value.skybox_material_path;
  }
  return env.value.skybox_is_builtin ? "Unity 默认天空盒" : "未配置天空盒";
});
</script>

<template>
  <div class="flex shrink-0 flex-col gap-3">
    <!-- 标题与快捷操作栏 -->
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-center gap-2">
          <h2 class="truncate text-base font-semibold tracking-tight">{{ scene.name }}</h2>
          <Badge v-if="isOpenInUnity" class="border-emerald-500/35 bg-emerald-500/12 text-emerald-700 dark:text-emerald-300" variant="outline">
            Unity 当前已打开
          </Badge>
          <Badge v-if="scene.build_enabled && scene.build_index !== null" class="font-mono text-[11px]">
            Build #{{ scene.build_index }}
          </Badge>
          <Badge v-else-if="scene.in_build" variant="secondary" class="text-[11px]">Build 已禁用</Badge>
          <Badge v-else variant="outline" class="text-[11px] text-muted-foreground">未加入 Build</Badge>
        </div>
        <p class="mt-0.5 truncate font-mono text-[11px] text-muted-foreground">{{ scene.rel_path }}</p>
      </div>

      <div class="flex shrink-0 flex-wrap items-center gap-1.5">
        <Button
          size="xs"
          class="gap-1"
          :disabled="Boolean(busyAction)"
          :title="isLiveConnected ? '在 Unity 编辑器中打开此场景' : '点击尝试探测 Unity 并打开场景'"
          @click="emit('open-in-unity')"
        >
          <PlayIcon class="size-3" />
          <span>{{ isOpenInUnity ? "在 Unity 置顶" : "在 Unity 打开" }}</span>
        </Button>

        <Button
          variant="outline"
          size="xs"
          class="gap-1"
          :disabled="Boolean(busyAction)"
          @click="emit('toggle-build')"
        >
          <PackageCheckIcon class="size-3" />
          <span>{{ scene.build_enabled ? "移出 Build" : "加入 Build" }}</span>
        </Button>

        <Button variant="outline" size="xs" class="gap-1" @click="emit('ask-ai')">
          <SparklesIcon class="size-3" />
          <span>问 AI</span>
        </Button>

        <Button variant="outline" size="xs" @click="emit('add-task')">建工作流卡</Button>

        <Button variant="outline" size="xs" class="gap-1" @click="emit('reveal')">
          <FolderOpenIcon class="size-3" />
          <span>定位</span>
        </Button>
      </div>
    </div>

    <!-- 环境与视听氛围卡片条 -->
    <div class="grid grid-cols-1 gap-2.5 xl:grid-cols-[1.2fr_1fr]">
      <!-- 光影与大气基调 -->
      <div class="rounded-2xl border border-border/60 bg-muted/25 p-3">
        <div class="mb-2 flex items-center justify-between gap-2">
          <span class="flex items-center gap-1.5 text-xs font-semibold">
            <SunIcon class="size-3.5 text-amber-500" />
            <span>光影与大气基调</span>
          </span>
          <span class="text-[11px] text-muted-foreground">
            总光源 {{ env.light_count }}<template v-if="env.directional_light_count">（主方向光 {{ env.directional_light_count }}）</template>
          </span>
        </div>

        <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
          <!-- 主方向光 -->
          <div class="rounded-xl border border-border/50 bg-background/75 px-2.5 py-2">
            <p class="text-[10px] text-muted-foreground">主方向光</p>
            <div class="mt-1 flex items-center gap-1.5">
              <span
                class="size-3.5 shrink-0 rounded-full border border-black/15"
                :style="{ backgroundColor: env.directional_light_color_hex || 'transparent' }"
              />
              <span class="truncate font-mono text-[11px] font-medium">
                {{ env.directional_light_color_hex || (env.light_count ? `共 ${env.light_count} 盏` : "无直挂光") }}
              </span>
            </div>
            <p v-if="env.directional_light_intensity !== null" class="mt-0.5 font-mono text-[10px] text-muted-foreground">
              强度 {{ env.directional_light_intensity.toFixed(2) }}
            </p>
          </div>

          <!-- 环境光 -->
          <div class="rounded-xl border border-border/50 bg-background/75 px-2.5 py-2">
            <p class="text-[10px] text-muted-foreground">环境光 Ambient</p>
            <div class="mt-1 flex items-center gap-1.5">
              <span
                class="size-3.5 shrink-0 rounded-md border border-black/15"
                :style="{ backgroundColor: env.ambient_color_hex || 'transparent' }"
              />
              <span class="truncate font-mono text-[11px] font-medium">
                {{ env.ambient_color_hex || "默认环境" }}
              </span>
            </div>
          </div>

          <!-- 雾效 -->
          <div class="rounded-xl border border-border/50 bg-background/75 px-2.5 py-2">
            <p class="text-[10px] text-muted-foreground">雾效 Fog</p>
            <div class="mt-1 flex items-center gap-1.5">
              <span
                v-if="scene.has_fog && env.fog_color_hex"
                class="size-3.5 shrink-0 rounded-md border border-black/15"
                :style="{ backgroundColor: env.fog_color_hex }"
              />
              <CloudFogIcon v-else class="size-3.5 shrink-0 text-muted-foreground" />
              <span class="truncate font-mono text-[11px] font-medium">
                {{ scene.has_fog ? (env.fog_color_hex || "已开启") : "未开启" }}
              </span>
            </div>
            <p v-if="scene.has_fog && env.fog_density !== null" class="mt-0.5 font-mono text-[10px] text-muted-foreground">
              密度 {{ env.fog_density }}
            </p>
          </div>

          <!-- 天空盒 -->
          <button
            type="button"
            class="rounded-xl border border-border/50 bg-background/75 px-2.5 py-2 text-left transition-colors"
            :class="env.skybox_material_path ? 'hover:border-primary/40 hover:bg-background' : 'cursor-default'"
            :disabled="!env.skybox_material_path"
            @click="env.skybox_material_path && emit('jump-asset', env.skybox_material_path)"
          >
            <p class="text-[10px] text-muted-foreground">天空盒 Skybox</p>
            <div class="mt-1 flex items-center gap-1.5">
              <span
                class="size-3.5 shrink-0 rounded-full border border-black/15"
                :style="{
                  backgroundColor:
                    skyboxMaterialVisual?.color_rgba ||
                    (env.skybox_material_path ? '#ec4899' : env.skybox_is_builtin ? '#38bdf8' : 'transparent'),
                }"
              />
              <span class="truncate text-[11px] font-medium" :title="env.skybox_material_path || skyboxLabel">
                {{ skyboxLabel }}
              </span>
            </div>
          </button>
        </div>
      </div>

      <!-- 镜头、UI、音频与玩法骨架 -->
      <div class="flex flex-col justify-between rounded-2xl border border-border/60 bg-muted/25 p-3">
        <div class="mb-2 flex items-center justify-between gap-2">
          <span class="flex items-center gap-1.5 text-xs font-semibold">
            <Gamepad2Icon class="size-3.5 text-sky-500" />
            <span>场景核心部件构成</span>
          </span>
          <span class="font-mono text-[11px] text-muted-foreground">
            {{ scene.game_object_count }} GO · {{ scene.prefab_instance_count }} Prefab · {{ formatAssetSize(scene.size_bytes) }}
          </span>
        </div>

        <div class="flex flex-wrap gap-1.5">
          <div class="inline-flex items-center gap-1.5 rounded-xl border border-border/50 bg-background/75 px-2.5 py-1.5 text-xs">
            <CameraIcon class="size-3.5 text-sky-500" />
            <span class="text-muted-foreground">相机</span>
            <span class="font-mono font-semibold">{{ env.camera_count }}</span>
          </div>

          <div
            class="inline-flex items-center gap-1.5 rounded-xl border px-2.5 py-1.5 text-xs"
            :class="
              env.audio_listener_count > 1
                ? 'border-destructive/50 bg-destructive/10 text-destructive'
                : 'border-border/50 bg-background/75'
            "
          >
            <Volume2Icon class="size-3.5" :class="env.audio_listener_count > 1 ? 'text-destructive' : 'text-fuchsia-500'" />
            <span :class="env.audio_listener_count > 1 ? 'font-medium' : 'text-muted-foreground'">Listener</span>
            <span class="font-mono font-semibold">{{ env.audio_listener_count }}</span>
          </div>

          <div
            v-if="env.audio_source_count > 0"
            class="inline-flex items-center gap-1.5 rounded-xl border border-border/50 bg-background/75 px-2.5 py-1.5 text-xs"
          >
            <Volume2Icon class="size-3.5 text-fuchsia-500" />
            <span class="text-muted-foreground">音源</span>
            <span class="font-mono font-semibold">{{ env.audio_source_count }}</span>
          </div>

          <div class="inline-flex items-center gap-1.5 rounded-xl border border-border/50 bg-background/75 px-2.5 py-1.5 text-xs">
            <LayoutGridIcon class="size-3.5 text-violet-500" />
            <span class="text-muted-foreground">UI Canvas</span>
            <span class="font-mono font-semibold">{{ env.canvas_count }}</span>
          </div>

          <div class="inline-flex items-center gap-1.5 rounded-xl border border-border/50 bg-background/75 px-2.5 py-1.5 text-xs">
            <LayersIcon class="size-3.5 text-emerald-500" />
            <span class="text-muted-foreground">碰撞体</span>
            <span class="font-mono font-semibold">{{ env.collider_count }}</span>
          </div>

          <div
            v-if="env.particle_count > 0"
            class="inline-flex items-center gap-1.5 rounded-xl border border-border/50 bg-background/75 px-2.5 py-1.5 text-xs"
          >
            <SparklesIcon class="size-3.5 text-amber-500" />
            <span class="text-muted-foreground">粒子</span>
            <span class="font-mono font-semibold">{{ env.particle_count }}</span>
          </div>

          <div
            v-if="env.terrain_count > 0"
            class="inline-flex items-center gap-1.5 rounded-xl border border-border/50 bg-background/75 px-2.5 py-1.5 text-xs"
          >
            <MountainIcon class="size-3.5 text-emerald-600" />
            <span class="text-muted-foreground">地形</span>
            <span class="font-mono font-semibold">{{ env.terrain_count }}</span>
          </div>
        </div>
      </div>
    </div>

    <!-- 紧凑排雷提示条 -->
    <div
      v-if="urgentFindings.length"
      class="flex flex-wrap items-center justify-between gap-2 rounded-xl border px-3 py-2 text-xs"
      :class="
        urgentFindings[0].severity === 'error'
          ? 'border-destructive/40 bg-destructive/10 text-destructive'
          : 'border-amber-500/40 bg-amber-500/10 text-amber-800 dark:text-amber-300'
      "
    >
      <div class="flex min-w-0 items-center gap-2">
        <ShieldAlertIcon v-if="urgentFindings[0].severity === 'error'" class="size-4 shrink-0" />
        <AlertTriangleIcon v-else class="size-4 shrink-0" />
        <span class="truncate font-medium">{{ urgentFindings[0].title }}</span>
        <span class="hidden truncate opacity-85 sm:inline">· {{ urgentFindings[0].detail }}</span>
      </div>
      <Button variant="outline" size="xs" class="h-6 shrink-0 text-[11px]" @click="emit('open-audit-tab')">
        查看全部 {{ findings.length }} 项体检与实时排查
      </Button>
    </div>
  </div>
</template>
