<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  AlertTriangleIcon,
  CheckCircle2Icon,
  CrosshairIcon,
  LayersIcon,
  PaletteIcon,
  RefreshCwIcon,
  SlidersHorizontalIcon,
  SparklesIcon,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useLiveControlStore } from "@/composables/useLiveControlStore";
import { useWorkbench } from "@/composables/useWorkbench";
import type { MaterialVisualMeta, TextureImportMeta, UnityAsset } from "@/types/unity";

const props = defineProps<{
  asset: UnityAsset | null;
  checkedTextures: string[];
  matVisual?: MaterialVisualMeta;
}>();

const emit = defineEmits<{
  (e: "refresh-visual", paths: string[]): void;
  (e: "clear-checked"): void;
  (e: "select-asset-path", relPath: string): void;
}>();

const {
  project,
  activeView,
  selectedScenePath,
  selectedSoSchemaIdx,
  selectedSoInstanceIdx,
  readTextureImportMeta,
  cliDetectUnityEnv,
  cliExecLiveCommand,
  notify,
} = useWorkbench();

const { envReport } = useLiveControlStore();

const connecting = ref(false);
const applying = ref(false);
const batchProgress = ref("");

// Texture import draft
const texDraft = ref<TextureImportMeta>({
  texture_type: "Default",
  sprite_pixels_per_unit: 100,
  max_texture_size: 2048,
  texture_compression: "Compressed",
  filter_mode: "Bilinear",
  mipmap_enabled: true,
  is_readable: false,
});

// Material draft
const matShaderName = ref("");
const matColorProp = ref("_BaseColor");
const matColorHex = ref("#FFFFFF");
const matAlpha = ref(1);
const matMetallic = ref(0);
const matSmoothness = ref(0.5);
const matEmissionEnabled = ref(false);
const matEmissionHex = ref("#000000");
const liveMatExtraFloats = ref<Array<{ name: string; value: number }>>([]);

const isUnityReady = computed(() => Boolean(envReport.value?.can_execute_live_commands));

const isBatchTextureMode = computed(() => props.checkedTextures.length > 0);
const targetTexturePaths = computed(() => {
  if (props.checkedTextures.length > 0) return props.checkedTextures;
  if (props.asset?.asset_type === "Texture") return [props.asset.rel_path];
  return [];
});

async function ensureLiveUnity(): Promise<boolean> {
  if (envReport.value?.can_execute_live_commands) return true;
  if (!project.value) return false;
  connecting.value = true;
  try {
    const rep = await cliDetectUnityEnv(project.value.root_path, false);
    envReport.value = rep;
    if (!rep?.can_execute_live_commands) {
      notify(rep?.blocking_reason || "请先启动 Unity 编辑器并确保 Pipeline >= 0.6.0-exp.1");
      return false;
    }
    return true;
  } finally {
    connecting.value = false;
  }
}

function rgbaStringToHexAndAlpha(rgba?: string | null, fallbackHex?: string | null): { hex: string; alpha: number } {
  if (rgba) {
    const m = rgba.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([0-9.]+))?\)/i);
    if (m) {
      const hex = `#${[m[1], m[2], m[3]]
        .map((x) => Math.max(0, Math.min(255, Number(x))).toString(16).padStart(2, "0"))
        .join("")
        .toUpperCase()}`;
      const alpha = m[4] !== undefined ? Number(m[4]) : 1;
      return { hex, alpha: Number.isFinite(alpha) ? alpha : 1 };
    }
  }
  return { hex: (fallbackHex || "#FFFFFF").toUpperCase(), alpha: 1 };
}

function rgbArrayToHex(arr: unknown): { hex: string; alpha: number } | null {
  if (!Array.isArray(arr) || arr.length < 3) return null;
  const toHex = (v: unknown) => Math.max(0, Math.min(255, Math.round(Number(v) * 255))).toString(16).padStart(2, "0");
  const hex = `#${toHex(arr[0])}${toHex(arr[1])}${toHex(arr[2])}`.toUpperCase();
  const alpha = arr[3] !== undefined ? Math.max(0, Math.min(1, Number(arr[3]))) : 1;
  return { hex, alpha };
}

function buildHexWithAlpha(hex: string, alpha: number): string {
  const clean = hex.replace("#", "").padEnd(6, "F").slice(0, 6).toUpperCase();
  const aByte = Math.max(0, Math.min(255, Math.round(alpha * 255)))
    .toString(16)
    .padStart(2, "0")
    .toUpperCase();
  return `#${clean}${aByte}`;
}

watch(
  () => props.asset?.rel_path,
  async () => {
    const a = props.asset;
    if (!a) return;
    if (a.asset_type === "Texture") {
      const meta = await readTextureImportMeta(a.rel_path);
      if (meta) texDraft.value = meta;
    } else if (a.asset_type === "Material") {
      liveMatExtraFloats.value = [];
      matShaderName.value = "";
      syncMaterialDraftFromOffline();
    }
  },
  { immediate: true },
);

watch(
  () => props.matVisual,
  () => {
    if (props.asset?.asset_type === "Material" && !matShaderName.value) {
      syncMaterialDraftFromOffline();
    }
  },
);

function syncMaterialDraftFromOffline() {
  const mv = props.matVisual;
  if (!mv) return;
  matColorProp.value = mv.color_prop || "_BaseColor";
  const parsed = rgbaStringToHexAndAlpha(mv.color_rgba, mv.color_hex);
  matColorHex.value = parsed.hex;
  matAlpha.value = mv.alpha ?? parsed.alpha;
  matMetallic.value = mv.metallic ?? 0;
  matSmoothness.value = mv.smoothness ?? 0.5;
  matEmissionEnabled.value = Boolean(mv.emission_hex);
  matEmissionHex.value = mv.emission_hex || "#000000";
}

async function fetchLiveTextureImport() {
  const target = targetTexturePaths.value[0];
  if (!target || !project.value) return;
  if (!(await ensureLiveUnity())) return;
  applying.value = true;
  try {
    const res = await cliExecLiveCommand("asset get_import_settings", [{ name: "asset", value: target }], project.value.root_path);
    if (!res?.success || !res.data || typeof res.data !== "object") {
      notify(res?.errors?.[0] || "读取 Unity 导入设置失败");
      return;
    }
    const d = res.data as Record<string, unknown>;
    const propsObj = (d.settings && typeof d.settings === "object" ? d.settings : d) as Record<string, unknown>;
    if (typeof propsObj.textureType === "string") texDraft.value.texture_type = propsObj.textureType;
    if (propsObj.spritePixelsPerUnit !== undefined) texDraft.value.sprite_pixels_per_unit = Number(propsObj.spritePixelsPerUnit) || 100;
    if (propsObj.maxTextureSize !== undefined) texDraft.value.max_texture_size = Number(propsObj.maxTextureSize) || 2048;
    if (typeof propsObj.textureCompression === "string") texDraft.value.texture_compression = propsObj.textureCompression;
    if (typeof propsObj.filterMode === "string") texDraft.value.filter_mode = propsObj.filterMode;
    if (propsObj.mipmapEnabled !== undefined) texDraft.value.mipmap_enabled = Boolean(propsObj.mipmapEnabled);
    if (propsObj.isReadable !== undefined) texDraft.value.is_readable = Boolean(propsObj.isReadable);
    notify("已同步 Unity 实时导入规格");
  } finally {
    applying.value = false;
  }
}

function applyTexturePreset(preset: "pixel" | "hd_sprite" | "model3d") {
  if (preset === "pixel") {
    texDraft.value = {
      ...texDraft.value,
      texture_type: "Sprite",
      sprite_pixels_per_unit: 16,
      max_texture_size: 1024,
      texture_compression: "Uncompressed",
      filter_mode: "Point",
      mipmap_enabled: false,
    };
  } else if (preset === "hd_sprite") {
    texDraft.value = {
      ...texDraft.value,
      texture_type: "Sprite",
      sprite_pixels_per_unit: 100,
      max_texture_size: 2048,
      texture_compression: "CompressedHQ",
      filter_mode: "Bilinear",
      mipmap_enabled: false,
    };
  } else {
    texDraft.value = {
      ...texDraft.value,
      texture_type: "Default",
      max_texture_size: 1024,
      texture_compression: "Compressed",
      filter_mode: "Bilinear",
      mipmap_enabled: true,
    };
  }
}

async function applyTextureImportToUnity() {
  const targets = targetTexturePaths.value;
  if (!targets.length || !project.value) return;
  if (!(await ensureLiveUnity())) return;

  applying.value = true;
  let okCount = 0;
  let failMsg = "";
  try {
    const payload: Record<string, unknown> = {
      textureType: texDraft.value.texture_type,
      maxTextureSize: Number(texDraft.value.max_texture_size) || 2048,
      textureCompression: texDraft.value.texture_compression,
      filterMode: texDraft.value.filter_mode,
      mipmapEnabled: texDraft.value.mipmap_enabled,
      isReadable: texDraft.value.is_readable,
    };
    if (texDraft.value.texture_type === "Sprite") {
      payload.spritePixelsPerUnit = Number(texDraft.value.sprite_pixels_per_unit) || 100;
    }

    for (let i = 0; i < targets.length; i++) {
      const rel = targets[i];
      batchProgress.value = `${i + 1} / ${targets.length}`;
      const res = await cliExecLiveCommand(
        "asset set_import_settings",
        [
          { name: "asset", value: rel },
          { name: "settings", value: JSON.stringify(payload) },
        ],
        project.value.root_path,
      );
      if (res?.success) okCount++;
      else if (!failMsg) failMsg = res?.errors?.[0] || "部分贴图写入失败";
    }

    if (okCount > 0) {
      notify(`已在 Unity 重导统一 ${okCount} 张贴图规格${failMsg ? `（部分失败: ${failMsg}）` : ""}`);
      emit("refresh-visual", targets);
    } else {
      notify(`应用贴图导入规格失败：${failMsg || "请检查 Unity Editor 状态"}`);
    }
  } finally {
    batchProgress.value = "";
    applying.value = false;
  }
}

async function fetchLiveMaterialProps() {
  const a = props.asset;
  if (!a || a.asset_type !== "Material" || !project.value) return;
  if (!(await ensureLiveUnity())) return;
  applying.value = true;
  try {
    const res = await cliExecLiveCommand("material get_properties", [{ name: "material", value: a.rel_path }], project.value.root_path);
    if (!res?.success || !res.data || typeof res.data !== "object") {
      notify(res?.errors?.[0] || "读取材质实时属性失败");
      return;
    }
    const d = res.data as Record<string, unknown>;
    if (typeof d.shader === "string") matShaderName.value = d.shader;
    const rawProps = d.properties;
    const propMap: Record<string, unknown> = {};
    if (Array.isArray(rawProps)) {
      for (const item of rawProps) {
        if (item && typeof item === "object") {
          const rec = item as Record<string, unknown>;
          if (typeof rec.name === "string") propMap[rec.name] = rec.value;
        }
      }
    } else if (rawProps && typeof rawProps === "object") {
      Object.assign(propMap, rawProps as Record<string, unknown>);
    }

    const colorKey = "_BaseColor" in propMap ? "_BaseColor" : "_Color" in propMap ? "_Color" : matColorProp.value;
    matColorProp.value = colorKey;
    const cParsed = rgbArrayToHex(propMap[colorKey]);
    if (cParsed) {
      matColorHex.value = cParsed.hex;
      matAlpha.value = cParsed.alpha;
    }
    if (typeof propMap._Metallic === "number") matMetallic.value = propMap._Metallic;
    if (typeof propMap._Smoothness === "number") matSmoothness.value = propMap._Smoothness;
    else if (typeof propMap._Glossiness === "number") matSmoothness.value = propMap._Glossiness;

    const emParsed = rgbArrayToHex(propMap._EmissionColor);
    if (emParsed && emParsed.hex !== "#000000") {
      matEmissionEnabled.value = true;
      matEmissionHex.value = emParsed.hex;
    }

    const handled = new Set(["_BaseColor", "_Color", "_Metallic", "_Smoothness", "_Glossiness", "_EmissionColor"]);
    const extras: Array<{ name: string; value: number }> = [];
    for (const [k, v] of Object.entries(propMap)) {
      if (!handled.has(k) && typeof v === "number" && k.startsWith("_") && extras.length < 6) {
        extras.push({ name: k, value: v });
      }
    }
    liveMatExtraFloats.value = extras;
    notify("已同步 Unity 材质 Shader 参数");
  } finally {
    applying.value = false;
  }
}

async function applyMaterialToUnity() {
  const a = props.asset;
  if (!a || a.asset_type !== "Material" || !project.value) return;
  if (!(await ensureLiveUnity())) return;

  applying.value = true;
  try {
    const propsPayload: Record<string, unknown> = {
      [matColorProp.value]: buildHexWithAlpha(matColorHex.value, matAlpha.value),
      _Metallic: Number(matMetallic.value),
      _Smoothness: Number(matSmoothness.value),
      _Glossiness: Number(matSmoothness.value),
    };
    if (matEmissionEnabled.value) {
      propsPayload._EmissionColor = buildHexWithAlpha(matEmissionHex.value, 1);
    }
    for (const ex of liveMatExtraFloats.value) {
      propsPayload[ex.name] = Number(ex.value);
    }

    const args = [
      { name: "material", value: a.rel_path },
      { name: "properties", value: JSON.stringify(propsPayload) },
    ];
    if (matEmissionEnabled.value) {
      args.push({ name: "enable-keywords", value: JSON.stringify(["_EMISSION"]) });
    }

    const res = await cliExecLiveCommand("material set_properties", args, project.value.root_path);
    if (res?.success) {
      notify(`已同步材质 ${a.name} 到 Unity`);
      emit("refresh-visual", [a.rel_path]);
    } else {
      notify(`同步材质失败：${res?.errors?.[0] || "请检查属性名称"}`);
    }
  } finally {
    applying.value = false;
  }
}

async function highlightInUnity(relPaths: string[]) {
  if (!relPaths.length || !project.value) return;
  if (!(await ensureLiveUnity())) return;
  applying.value = true;
  try {
    const res = await cliExecLiveCommand(
      "gameobject set_selection",
      [{ name: "paths", value: JSON.stringify(relPaths) }],
      project.value.root_path,
    );
    if (res?.success) {
      await cliExecLiveCommand("editor focus", [], project.value.root_path);
      notify(`已在 Unity 中高亮定位 (${relPaths.length} 项)`);
    } else {
      notify(`高亮定位失败：${res?.errors?.[0] || "Pipeline 版本不支持或未连接"}`);
    }
  } finally {
    applying.value = false;
  }
}

function jumpToSoEditor(assetPath: string) {
  const schemas = project.value?.so_schemas ?? [];
  for (let si = 0; si < schemas.length; si++) {
    const ii = schemas[si].instances.findIndex((inst) => inst.rel_path === assetPath);
    if (ii >= 0) {
      selectedSoSchemaIdx.value = si;
      selectedSoInstanceIdx.value = ii;
      activeView.value = "so";
      return;
    }
  }
  activeView.value = "so";
}

function jumpToSceneView(sceneRelPath: string) {
  selectedScenePath.value = sceneRelPath;
  activeView.value = "scenes";
}
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto pr-1 text-xs">
    <!-- 顶部 Unity 联动与定位状态栏 -->
    <div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border/65 bg-muted/30 px-3 py-2">
      <div class="flex items-center gap-2">
        <span class="size-2 rounded-full" :class="isUnityReady ? 'bg-emerald-500' : 'bg-amber-500'" />
        <span class="font-medium">
          {{ isUnityReady ? `已联通 Unity (${envReport?.active_instance?.project_name})` : "离线查看中（修改将自动连接 Unity 生效）" }}
        </span>
      </div>
      <div class="flex items-center gap-1.5">
        <Button
          v-if="asset"
          variant="secondary"
          size="xs"
          class="gap-1"
          :disabled="applying || connecting"
          @click="highlightInUnity(checkedTextures.length ? checkedTextures : [asset.rel_path])"
        >
          <CrosshairIcon class="size-3.5" />
          <span>Unity 中高亮定位</span>
        </Button>
        <Button variant="ghost" size="icon-xs" title="检测 Unity 在线连接" :disabled="connecting" @click="ensureLiveUnity">
          <RefreshCwIcon class="size-3.5" :class="{ 'animate-spin': connecting }" />
        </Button>
      </div>
    </div>

    <!-- 一、贴图 / 导入规范批量统一面板 -->
    <template v-if="isBatchTextureMode || asset?.asset_type === 'Texture'">
      <div class="space-y-3 rounded-2xl border border-border/70 bg-muted/15 p-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-1.5">
            <SlidersHorizontalIcon class="size-3.5 text-primary" />
            <span class="font-semibold">
              {{
                isBatchTextureMode
                  ? `批量统一贴图导入规范（已勾选 ${checkedTextures.length} 张）`
                  : `贴图导入规范微调（${asset?.name}）`
              }}
            </span>
          </div>
          <div class="flex items-center gap-1.5">
            <Button v-if="isBatchTextureMode" variant="ghost" size="xs" class="h-6 px-2 text-[11px]" @click="emit('clear-checked')">
              清空勾选
            </Button>
            <Button variant="outline" size="xs" class="h-6 px-2 text-[11px]" :disabled="applying" @click="fetchLiveTextureImport">
              从 Unity 读取实况
            </Button>
          </div>
        </div>

        <!-- 常用设计规范一键预设 -->
        <div class="flex flex-wrap items-center gap-1.5">
          <span class="text-[11px] text-muted-foreground">快捷统一标准：</span>
          <Button variant="outline" size="xs" class="h-6 gap-1 px-2 text-[11px]" @click="applyTexturePreset('pixel')">
            <SparklesIcon class="size-3 text-amber-500" />
            <span>像素风 Sprite (PPU16/Point)</span>
          </Button>
          <Button variant="outline" size="xs" class="h-6 px-2 text-[11px]" @click="applyTexturePreset('hd_sprite')">
            2D 高清 Sprite (PPU100/HQ)
          </Button>
          <Button variant="outline" size="xs" class="h-6 px-2 text-[11px]" @click="applyTexturePreset('model3d')">
            3D 模型通用贴图 (1024)
          </Button>
        </div>

        <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          <div class="space-y-1.5 rounded-xl bg-background/80 p-2.5">
            <span class="text-[11px] font-medium text-muted-foreground">贴图用途 (TextureType)</span>
            <div class="flex flex-wrap gap-1">
              <Button
                v-for="tt in [
                  { k: 'Sprite', l: 'Sprite 2D/UI' },
                  { k: 'Default', l: 'Default 3D' },
                  { k: 'NormalMap', l: '法线图' },
                  { k: 'SingleChannel', l: '单通道' },
                ]"
                :key="tt.k"
                type="button"
                size="xs"
                :variant="texDraft.texture_type === tt.k ? 'default' : 'outline'"
                class="h-6 px-2 text-[11px]"
                @click="texDraft.texture_type = tt.k"
              >
                {{ tt.l }}
              </Button>
            </div>
          </div>

          <div class="space-y-1.5 rounded-xl bg-background/80 p-2.5">
            <span class="text-[11px] font-medium text-muted-foreground">最大尺寸 (MaxSize)</span>
            <div class="flex flex-wrap gap-1">
              <Button
                v-for="sz in [256, 512, 1024, 2048, 4096]"
                :key="sz"
                type="button"
                size="xs"
                :variant="texDraft.max_texture_size === sz ? 'default' : 'outline'"
                class="h-6 px-2 font-mono text-[11px]"
                @click="texDraft.max_texture_size = sz"
              >
                {{ sz }}
              </Button>
            </div>
          </div>

          <div v-if="texDraft.texture_type === 'Sprite'" class="space-y-1.5 rounded-xl bg-background/80 p-2.5">
            <div class="flex items-center justify-between">
              <span class="text-[11px] font-medium text-muted-foreground">Sprite PPU (Pixels Per Unit)</span>
              <span class="font-mono font-semibold">{{ texDraft.sprite_pixels_per_unit }}</span>
            </div>
            <div class="flex flex-wrap items-center gap-1">
              <Button
                v-for="ppu in [16, 32, 64, 100, 128]"
                :key="ppu"
                type="button"
                size="xs"
                :variant="texDraft.sprite_pixels_per_unit === ppu ? 'default' : 'outline'"
                class="h-6 px-2 font-mono text-[11px]"
                @click="texDraft.sprite_pixels_per_unit = ppu"
              >
                {{ ppu }}
              </Button>
              <Input v-model.number="texDraft.sprite_pixels_per_unit" type="number" class="h-6 w-16 font-mono text-[11px]" />
            </div>
          </div>

          <div class="space-y-1.5 rounded-xl bg-background/80 p-2.5">
            <span class="text-[11px] font-medium text-muted-foreground">压缩品质与采样滤波</span>
            <div class="flex flex-wrap gap-1">
              <Button
                v-for="cmp in [
                  { k: 'Uncompressed', l: '无压缩' },
                  { k: 'Compressed', l: '标准' },
                  { k: 'CompressedHQ', l: '高质量' },
                  { k: 'CompressedLQ', l: '高压缩' },
                ]"
                :key="cmp.k"
                type="button"
                size="xs"
                :variant="texDraft.texture_compression === cmp.k ? 'default' : 'outline'"
                class="h-6 px-1.5 text-[10px]"
                @click="texDraft.texture_compression = cmp.k"
              >
                {{ cmp.l }}
              </Button>
            </div>
            <div class="flex flex-wrap gap-1 pt-0.5">
              <Button
                v-for="fm in ['Point', 'Bilinear', 'Trilinear']"
                :key="fm"
                type="button"
                size="xs"
                :variant="texDraft.filter_mode === fm ? 'secondary' : 'ghost'"
                class="h-5 px-2 text-[10px]"
                @click="texDraft.filter_mode = fm"
              >
                {{ fm === "Point" ? "像素 Point" : fm }}
              </Button>
              <Button
                type="button"
                size="xs"
                :variant="texDraft.mipmap_enabled ? 'secondary' : 'ghost'"
                class="h-5 px-2 text-[10px]"
                @click="texDraft.mipmap_enabled = !texDraft.mipmap_enabled"
              >
                Mipmap: {{ texDraft.mipmap_enabled ? "开" : "关" }}
              </Button>
            </div>
          </div>
        </div>

        <div class="flex items-center justify-end gap-2">
          <span v-if="batchProgress" class="font-mono text-[11px] text-primary">
            正在重导 {{ batchProgress }}...
          </span>
          <Button size="xs" class="gap-1.5" :disabled="applying" @click="applyTextureImportToUnity">
            <CheckCircle2Icon class="size-3.5" />
            <span>
              {{
                isBatchTextureMode
                  ? `批量统一重导已选 ${checkedTextures.length} 张贴图`
                  : "应用并重导该贴图"
              }}
            </span>
          </Button>
        </div>
      </div>
    </template>

    <!-- 二、材质球可视化调色与质感微调 -->
    <template v-else-if="asset?.asset_type === 'Material'">
      <div class="space-y-3 rounded-2xl border border-border/70 bg-muted/15 p-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-1.5">
            <PaletteIcon class="size-3.5 text-pink-500" />
            <span class="font-semibold">材质球视觉微调 ({{ asset.name }})</span>
            <Badge v-if="matShaderName" variant="outline" class="font-mono text-[10px]">{{ matShaderName }}</Badge>
          </div>
          <Button variant="outline" size="xs" class="h-6 px-2 text-[11px]" :disabled="applying" @click="fetchLiveMaterialProps">
            读取 Shader 全部参数
          </Button>
        </div>

        <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          <div class="space-y-2 rounded-xl bg-background/80 p-2.5">
            <div class="flex items-center justify-between">
              <span class="text-[11px] font-medium text-muted-foreground">主色调 ({{ matColorProp }})</span>
              <span class="font-mono text-[11px]">{{ buildHexWithAlpha(matColorHex, matAlpha) }}</span>
            </div>
            <div class="flex items-center gap-2">
              <input v-model="matColorHex" type="color" class="h-8 w-12 cursor-pointer rounded border border-border bg-transparent p-0.5" />
              <Input v-model="matColorHex" class="h-7 flex-1 font-mono text-xs" />
            </div>
            <div class="flex items-center gap-2">
              <span class="w-14 text-[11px] text-muted-foreground">不透明度</span>
              <input v-model.number="matAlpha" type="range" min="0" max="1" step="0.02" class="flex-1 accent-primary" />
              <span class="w-9 text-right font-mono text-[11px]">{{ Math.round(matAlpha * 100) }}%</span>
            </div>
          </div>

          <div class="space-y-2 rounded-xl bg-background/80 p-2.5">
            <span class="text-[11px] font-medium text-muted-foreground">表面质感与自发光</span>
            <div class="flex items-center gap-2">
              <span class="w-14 text-[11px] text-muted-foreground">金属度</span>
              <input v-model.number="matMetallic" type="range" min="0" max="1" step="0.02" class="flex-1 accent-primary" />
              <span class="w-9 text-right font-mono text-[11px]">{{ matMetallic.toFixed(2) }}</span>
            </div>
            <div class="flex items-center gap-2">
              <span class="w-14 text-[11px] text-muted-foreground">光滑度</span>
              <input v-model.number="matSmoothness" type="range" min="0" max="1" step="0.02" class="flex-1 accent-primary" />
              <span class="w-9 text-right font-mono text-[11px]">{{ matSmoothness.toFixed(2) }}</span>
            </div>
            <div class="flex items-center justify-between gap-2 pt-0.5">
              <Button
                type="button"
                size="xs"
                :variant="matEmissionEnabled ? 'secondary' : 'outline'"
                class="h-6 px-2 text-[10px]"
                @click="matEmissionEnabled = !matEmissionEnabled"
              >
                自发光: {{ matEmissionEnabled ? "开启" : "关闭" }}
              </Button>
              <input
                v-if="matEmissionEnabled"
                v-model="matEmissionHex"
                type="color"
                class="h-6 w-10 cursor-pointer rounded border border-border bg-transparent"
              />
            </div>
          </div>
        </div>

        <div v-if="liveMatExtraFloats.length" class="grid grid-cols-2 gap-2 rounded-xl bg-background/60 p-2.5 sm:grid-cols-3">
          <div v-for="ex in liveMatExtraFloats" :key="ex.name" class="space-y-1">
            <span class="block truncate font-mono text-[10px] text-muted-foreground">{{ ex.name }}</span>
            <Input v-model.number="ex.value" type="number" step="0.05" class="h-6 font-mono text-[11px]" />
          </div>
        </div>

        <div class="flex justify-end">
          <Button size="xs" class="gap-1.5" :disabled="applying" @click="applyMaterialToUnity">
            <CheckCircle2Icon class="size-3.5" />
            <span>同步材质属性到 Unity</span>
          </Button>
        </div>
      </div>
    </template>

    <!-- 三、SO / Prefab / 场景 / 音频等资产协同摘要 -->
    <template v-else-if="asset">
      <div class="space-y-3 rounded-2xl border border-border/70 bg-muted/15 p-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-1.5">
            <LayersIcon class="size-3.5 text-primary" />
            <span class="font-semibold">{{ asset.name }} · 设计与场景协同</span>
          </div>
          <Button
            v-if="asset.asset_type === 'ScriptableObject'"
            size="xs"
            @click="jumpToSoEditor(asset.rel_path)"
          >
            打开 SO 数值配表编辑
          </Button>
          <Button
            v-else-if="asset.asset_type === 'Scene'"
            size="xs"
            @click="jumpToSceneView(asset.rel_path)"
          >
            在场景视图检查详情
          </Button>
        </div>

        <div v-if="asset.status !== 'ok'" class="flex items-start gap-2 rounded-xl border border-amber-500/40 bg-amber-500/10 p-2.5 text-amber-800 dark:text-amber-300">
          <AlertTriangleIcon class="mt-0.5 size-4 shrink-0" />
          <div>
            <p class="font-semibold">{{ asset.status === "orphan" ? "孤儿未引用资产" : "工程体检告警" }}</p>
            <p class="mt-0.5 text-[11px]">{{ asset.issue || "未检测到任何场景、Prefab 或 ScriptableObject 引用此文件，可评估清理。" }}</p>
          </div>
        </div>

        <div v-if="asset.refs.length" class="space-y-1.5">
          <p class="text-[11px] font-medium text-muted-foreground">被以下 {{ asset.refs.length }} 个资源引用（点击跳转）：</p>
          <div class="flex flex-wrap gap-1.5">
            <Button
              v-for="r in asset.refs.slice(0, 12)"
              :key="r"
              variant="outline"
              size="xs"
              class="h-6 px-2 font-mono text-[10px]"
              @click="emit('select-asset-path', r)"
            >
              {{ r.split("/").pop() }}
            </Button>
          </div>
        </div>

        <div v-if="asset.deps.length" class="space-y-1.5">
          <p class="text-[11px] font-medium text-muted-foreground">依赖资源 ({{ asset.deps.length }})：</p>
          <div class="flex flex-wrap gap-1.5">
            <Button
              v-for="d in asset.deps.slice(0, 12)"
              :key="d"
              variant="ghost"
              size="xs"
              class="h-6 bg-background/70 px-2 font-mono text-[10px]"
              @click="emit('select-asset-path', d)"
            >
              {{ d.split("/").pop() }}
            </Button>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>
