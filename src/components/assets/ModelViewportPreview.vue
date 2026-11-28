<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type * as THREE from "three";
import type { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import {
  AlertTriangleIcon,
  BoxIcon,
  Grid3x3Icon,
  Loader2Icon,
  Maximize2Icon,
  PaletteIcon,
  PauseIcon,
  PlayIcon,
  RotateCcwIcon,
} from "@lucide/vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useWorkbench } from "@/composables/useWorkbench";
import {
  AUTO_MODEL_LIMIT_BYTES,
  HARD_MODEL_LIMIT_BYTES,
  disposeObject3D,
  formatTriangleCount,
  getModelExt,
  inspectAndCenterModel,
  isSupportedPreviewModel,
  toArrayBuffer,
  type ModelStats,
} from "@/lib/modelPreviewHelper";
import { formatAssetSize } from "@/lib/projectPaths";

const props = defineProps<{
  relPath: string;
  sizeBytes: number;
  dark?: boolean;
  expanded?: boolean;
}>();

const emit = defineEmits<{
  (e: "expand"): void;
}>();

const { readModelBinary } = useWorkbench();

const mountRef = ref<HTMLDivElement | null>(null);
const loading = ref(false);
const errorMsg = ref<string | null>(null);
const needsForceLoad = ref(false);
const stats = ref<ModelStats | null>(null);
const clayMode = ref(false);
const wireframeMode = ref(false);
const clipNames = ref<string[]>([]);
const activeClipIdx = ref(0);
const playingAnim = ref(false);

function getNeutralPixelDataUrl(): string {
  const canvas = document.createElement("canvas");
  canvas.width = 1;
  canvas.height = 1;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    ctx.fillStyle = "#d4d4d8";
    ctx.fillRect(0, 0, 1, 1);
  }
  return canvas.toDataURL("image/png");
}

let threeMod: typeof THREE | null = null;
let renderer: THREE.WebGLRenderer | null = null;
let scene: THREE.Scene | null = null;
let camera: THREE.PerspectiveCamera | null = null;
let controls: OrbitControls | null = null;
let gridHelper: THREE.GridHelper | null = null;
let activeModel: THREE.Object3D | null = null;
let mixer: THREE.AnimationMixer | null = null;
let animClips: THREE.AnimationClip[] = [];
let activeAction: THREE.AnimationAction | null = null;
let clayMaterial: THREE.MeshStandardMaterial | null = null;
let savedOriginals = new WeakMap<THREE.Mesh, THREE.Material | THREE.Material[]>();
let frameClock: THREE.Clock | null = null;

let resizeObserver: ResizeObserver | null = null;
let rafId: number | null = null;
let renderScheduled = false;
let loadSeq = 0;
let currentFitCenter: THREE.Vector3 | null = null;
let currentMaxDim = 2;

const canPreviewExt = computed(() => isSupportedPreviewModel(props.relPath));

function scheduleRender() {
  if (renderScheduled || !renderer || !scene || !camera) return;
  renderScheduled = true;
  requestAnimationFrame(() => {
    renderScheduled = false;
    if (!renderer || !scene || !camera) return;
    renderer.render(scene, camera);
  });
}

function stopAnimLoop() {
  if (rafId !== null) {
    cancelAnimationFrame(rafId);
    rafId = null;
  }
}

function tickAnimationLoop() {
  if (!playingAnim.value || document.hidden || !mixer || !renderer || !scene || !camera || !frameClock) {
    stopAnimLoop();
    return;
  }
  const dt = Math.min(frameClock.getDelta(), 0.05);
  mixer.update(dt);
  controls?.update();
  renderer.render(scene, camera);
  rafId = requestAnimationFrame(tickAnimationLoop);
}

function applyMaterialDisplay() {
  if (!activeModel || !threeMod) return;
  if (!clayMaterial) {
    clayMaterial = new threeMod.MeshStandardMaterial({
      color: 0xd4d4d8,
      roughness: 0.62,
      metalness: 0.08,
      side: threeMod.DoubleSide,
    });
  }
  activeModel.traverse((obj) => {
    const mesh = obj as THREE.Mesh;
    if (!mesh.isMesh) return;
    if (!savedOriginals.has(mesh)) {
      savedOriginals.set(mesh, mesh.material);
    }
    if (clayMode.value) {
      clayMaterial!.wireframe = wireframeMode.value;
      mesh.material = clayMaterial!;
    } else {
      const orig = savedOriginals.get(mesh);
      if (orig) {
        mesh.material = orig;
        const list = Array.isArray(orig) ? orig : [orig];
        for (const m of list) {
          if ("wireframe" in m) {
            (m as THREE.MeshStandardMaterial).wireframe = wireframeMode.value;
          }
        }
      }
    }
  });
  scheduleRender();
}

function fitCameraToModel(maxDim: number, center: THREE.Vector3) {
  if (!camera || !controls) return;
  const fovRad = (camera.fov * Math.PI) / 180;
  const dist = Math.max(0.8, (maxDim / 2) / Math.tan(fovRad / 2) * 1.65);
  camera.position.set(center.x + dist * 0.72, center.y + dist * 0.48, center.z + dist * 0.85);
  camera.near = Math.max(0.01, maxDim * 0.004);
  camera.far = Math.max(200, maxDim * 40);
  camera.updateProjectionMatrix();
  controls.target.copy(center);
  controls.update();
  scheduleRender();
}

function resetCamera() {
  if (currentFitCenter) {
    fitCameraToModel(currentMaxDim, currentFitCenter);
  }
}

async function ensureViewportInitialized(): Promise<boolean> {
  if (renderer && scene && camera && controls && threeMod) return true;
  const host = mountRef.value;
  if (!host) return false;

  const [three, orbitMod] = await Promise.all([
    import("three"),
    import("three/examples/jsm/controls/OrbitControls.js"),
  ]);
  threeMod = three;

  const w = Math.max(host.clientWidth, 240);
  const h = Math.max(host.clientHeight, 160);

  try {
    renderer = new three.WebGLRenderer({
      antialias: true,
      alpha: true,
      powerPreference: "high-performance",
    });
  } catch {
    errorMsg.value = "当前环境 WebGL 不可用，无法渲染实时 3D 视口";
    return false;
  }

  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setSize(w, h);
  renderer.outputColorSpace = three.SRGBColorSpace;
  host.innerHTML = "";
  host.appendChild(renderer.domElement);

  scene = new three.Scene();
  camera = new three.PerspectiveCamera(42, w / h, 0.02, 500);
  controls = new orbitMod.OrbitControls(camera, renderer.domElement);
  controls.enableDamping = false;
  controls.addEventListener("change", scheduleRender);

  const hemi = new three.HemisphereLight(0xffffff, props.dark ? 0x27272a : 0xa1a1aa, 1.35);
  scene.add(hemi);

  const keyLight = new three.DirectionalLight(0xffffff, 1.65);
  keyLight.position.set(5, 9, 6);
  scene.add(keyLight);

  const rimLight = new three.DirectionalLight(0xcbd5e1, 0.75);
  rimLight.position.set(-6, 4, -5);
  scene.add(rimLight);

  gridHelper = new three.GridHelper(
    6,
    12,
    props.dark ? 0x52525b : 0xa1a1aa,
    props.dark ? 0x27272a : 0xe4e4e7,
  );
  scene.add(gridHelper);

  frameClock = new three.Clock();

  resizeObserver = new ResizeObserver((entries) => {
    if (!renderer || !camera) return;
    for (const entry of entries) {
      const rw = Math.max(entry.contentRect.width, 100);
      const rh = Math.max(entry.contentRect.height, 100);
      camera.aspect = rw / rh;
      camera.updateProjectionMatrix();
      renderer.setSize(rw, rh);
      scheduleRender();
    }
  });
  resizeObserver.observe(host);
  return true;
}

function clearCurrentModel() {
  stopAnimLoop();
  playingAnim.value = false;
  if (activeAction) {
    activeAction.stop();
    activeAction = null;
  }
  if (mixer) {
    mixer.stopAllAction();
    mixer = null;
  }
  animClips = [];
  clipNames.value = [];
  activeClipIdx.value = 0;
  if (activeModel && scene) {
    scene.remove(activeModel);
    disposeObject3D(activeModel);
    activeModel = null;
  }
  savedOriginals = new WeakMap();
  stats.value = null;
}

async function parseModelBuffer(ext: string, buffer: ArrayBuffer): Promise<{ root: THREE.Object3D; clips: THREE.AnimationClip[] }> {
  const three = threeMod!;
  const fallbackPixelUrl = getNeutralPixelDataUrl();
  const manager = new three.LoadingManager();
  manager.setURLModifier((url) => {
    if (url.startsWith("blob:") || url.startsWith("data:")) return url;
    return fallbackPixelUrl;
  });

  if (ext === "fbx") {
    const { FBXLoader } = await import("three/examples/jsm/loaders/FBXLoader.js");
    const loader = new FBXLoader(manager);
    const group = loader.parse(buffer, "");
    const clips = (group.animations ?? []) as THREE.AnimationClip[];
    return { root: group, clips };
  }

  if (ext === "obj") {
    const { OBJLoader } = await import("three/examples/jsm/loaders/OBJLoader.js");
    const loader = new OBJLoader(manager);
    const text = new TextDecoder().decode(buffer);
    const group = loader.parse(text);
    return { root: group, clips: [] };
  }

  const { GLTFLoader } = await import("three/examples/jsm/loaders/GLTFLoader.js");
  const loader = new GLTFLoader(manager);
  return await new Promise((resolve, reject) => {
    loader.parse(
      buffer,
      "",
      (gltf) => resolve({ root: gltf.scene, clips: gltf.animations ?? [] }),
      (err) => reject(err),
    );
  });
}

async function loadModel(forceLarge = false) {
  const seq = ++loadSeq;
  clearCurrentModel();
  errorMsg.value = null;
  needsForceLoad.value = false;

  if (!canPreviewExt.value) return;

  if (props.sizeBytes > HARD_MODEL_LIMIT_BYTES) {
    errorMsg.value = `模型体积 ${formatAssetSize(props.sizeBytes)} 超过安全上限 (40 MB)，为保证桌面端流畅请直接在 Unity 编辑器查看`;
    return;
  }
  if (!forceLarge && props.sizeBytes > AUTO_MODEL_LIMIT_BYTES) {
    needsForceLoad.value = true;
    return;
  }

  loading.value = true;
  try {
    const ready = await ensureViewportInitialized();
    if (!ready || seq !== loadSeq || !threeMod || !scene) return;

    const raw = await readModelBinary(props.relPath, HARD_MODEL_LIMIT_BYTES);
    if (seq !== loadSeq) return;

    const ext = getModelExt(props.relPath);
    const { root, clips } = await parseModelBuffer(ext, toArrayBuffer(raw));
    if (seq !== loadSeq || !threeMod || !scene) {
      disposeObject3D(root);
      return;
    }

    const measured = inspectAndCenterModel(threeMod, root);
    if (measured.stats.meshCount === 0 && measured.stats.vertexCount === 0) {
      disposeObject3D(root);
      errorMsg.value = "未解析出网格数据（可能仅包含骨骼/动画片段或为空壳 FBX）";
      return;
    }

    activeModel = root;
    stats.value = measured.stats;
    currentFitCenter = measured.center;
    currentMaxDim = measured.maxDim;

    if (gridHelper) {
      scene.remove(gridHelper);
      gridHelper.geometry.dispose();
      const gridSize = Math.max(2, Math.pow(2, Math.ceil(Math.log2(measured.maxDim * 2))));
      gridHelper = new threeMod.GridHelper(
        gridSize,
        12,
        props.dark ? 0x52525b : 0xa1a1aa,
        props.dark ? 0x27272a : 0xe4e4e7,
      );
      scene.add(gridHelper);
    }

    scene.add(root);
    // Fallback neutral shading cleanly on models lacking embedded color maps
    root.traverse((obj) => {
      const mesh = obj as THREE.Mesh;
      if (!mesh.isMesh) return;
      const mats = Array.isArray(mesh.material) ? mesh.material : [mesh.material];
      for (const m of mats) {
        if (m && "side" in m) {
          m.side = threeMod!.DoubleSide;
        }
      }
    });
    applyMaterialDisplay();

    animClips = clips;
    clipNames.value = clips.map((c, idx) => c.name || `Clip ${idx + 1}`);
    if (clips.length > 0) {
      mixer = new threeMod.AnimationMixer(root);
      activeClipIdx.value = 0;
      activeAction = mixer.clipAction(clips[0]);
    }

    fitCameraToModel(measured.maxDim, measured.center);
  } catch (err) {
    if (seq === loadSeq) {
      errorMsg.value = `解析 3D 模型失败：${String(err)}`;
    }
  } finally {
    if (seq === loadSeq) {
      loading.value = false;
    }
  }
}

function toggleAnimPlay() {
  if (!mixer || !animClips.length) return;
  if (!activeAction) {
    activeAction = mixer.clipAction(animClips[activeClipIdx.value] ?? animClips[0]);
  }
  if (playingAnim.value) {
    playingAnim.value = false;
    stopAnimLoop();
  } else {
    activeAction.play();
    frameClock?.getDelta();
    playingAnim.value = true;
    tickAnimationLoop();
  }
}

function selectClip(idx: number) {
  if (!mixer || !animClips[idx]) return;
  activeClipIdx.value = idx;
  activeAction?.stop();
  activeAction = mixer.clipAction(animClips[idx]);
  activeAction.reset();
  if (playingAnim.value) {
    activeAction.play();
  } else {
    activeAction.play();
    mixer.update(0);
    scheduleRender();
  }
}

function handleVisibilityChange() {
  if (document.hidden && playingAnim.value) {
    playingAnim.value = false;
    stopAnimLoop();
  }
}

watch(
  () => props.relPath,
  () => {
    void loadModel(false);
  },
);

watch([clayMode, wireframeMode], () => {
  applyMaterialDisplay();
});

watch(
  () => props.dark,
  (isDark) => {
    if (!scene || !threeMod || !gridHelper) return;
    scene.remove(gridHelper);
    gridHelper.geometry.dispose();
    const gridSize = Math.max(2, Math.pow(2, Math.ceil(Math.log2(currentMaxDim * 2))));
    gridHelper = new threeMod.GridHelper(
      gridSize,
      12,
      isDark ? 0x52525b : 0xa1a1aa,
      isDark ? 0x27272a : 0xe4e4e7,
    );
    scene.add(gridHelper);
    scheduleRender();
  },
);

onMounted(() => {
  document.addEventListener("visibilitychange", handleVisibilityChange);
  void loadModel(false);
});

onBeforeUnmount(() => {
  loadSeq++;
  document.removeEventListener("visibilitychange", handleVisibilityChange);
  clearCurrentModel();
  resizeObserver?.disconnect();
  resizeObserver = null;
  controls?.dispose();
  controls = null;
  if (gridHelper) {
    gridHelper.geometry.dispose();
    gridHelper = null;
  }
  clayMaterial?.dispose();
  clayMaterial = null;
  if (renderer) {
    renderer.dispose();
    renderer = null;
  }
  scene = null;
  camera = null;
});
</script>

<template>
  <div
    class="relative flex w-full flex-col overflow-hidden rounded-2xl border border-border/70 bg-muted/25"
    :class="expanded ? 'h-[68vh]' : 'h-56 shrink-0'"
  >
    <!-- 顶部状态与控制条 -->
    <div class="pointer-events-none absolute inset-x-2 top-2 z-10 flex items-start justify-between gap-2">
      <div class="pointer-events-auto flex flex-wrap items-center gap-1">
        <template v-if="stats">
          <Badge variant="secondary" class="h-5 bg-background/85 px-1.5 font-mono text-[10px] backdrop-blur-xs">
            {{ formatTriangleCount(stats.triangleCount) }} Tris
          </Badge>
          <Badge variant="outline" class="h-5 bg-background/85 px-1.5 font-mono text-[10px] backdrop-blur-xs">
            {{ stats.sizeX }}×{{ stats.sizeY }}×{{ stats.sizeZ }}m
          </Badge>
          <Badge
            v-if="stats.triangleCount > 250000"
            variant="outline"
            class="h-5 border-amber-500/40 bg-amber-500/15 px-1.5 text-[10px] text-amber-700 backdrop-blur-xs dark:text-amber-300"
          >
            高面数
          </Badge>
        </template>
      </div>

      <div class="pointer-events-auto flex items-center gap-1">
        <Button
          variant="outline"
          size="icon-xs"
          class="size-6 bg-background/85 backdrop-blur-xs"
          :class="clayMode ? 'border-primary text-primary' : ''"
          title="切换灰白素模 / 原材质"
          @click="clayMode = !clayMode"
        >
          <PaletteIcon class="size-3" />
        </Button>
        <Button
          variant="outline"
          size="icon-xs"
          class="size-6 bg-background/85 backdrop-blur-xs"
          :class="wireframeMode ? 'border-primary text-primary' : ''"
          title="切换线框模式"
          @click="wireframeMode = !wireframeMode"
        >
          <Grid3x3Icon class="size-3" />
        </Button>
        <Button
          variant="outline"
          size="icon-xs"
          class="size-6 bg-background/85 backdrop-blur-xs"
          title="重置视角"
          @click="resetCamera"
        >
          <RotateCcwIcon class="size-3" />
        </Button>
        <Button
          v-if="!expanded"
          variant="outline"
          size="icon-xs"
          class="size-6 bg-background/85 backdrop-blur-xs"
          title="放大 3D 预览视口"
          @click="emit('expand')"
        >
          <Maximize2Icon class="size-3" />
        </Button>
      </div>
    </div>

    <!-- WebGL 挂载容器 -->
    <div ref="mountRef" class="h-full w-full cursor-grab active:cursor-grabbing" />

    <!-- 加载中 / 体积保护 / 错误覆盖层 -->
    <div
      v-if="loading || needsForceLoad || errorMsg"
      class="absolute inset-0 z-20 flex flex-col items-center justify-center gap-2 bg-background/85 p-4 text-center text-xs backdrop-blur-xs"
    >
      <template v-if="loading">
        <Loader2Icon class="size-5 animate-spin text-muted-foreground" />
        <span class="text-muted-foreground">正在按需解析 3D 模型 ({{ formatAssetSize(sizeBytes) }})...</span>
      </template>

      <template v-else-if="needsForceLoad">
        <AlertTriangleIcon class="size-5 text-amber-500" />
        <p class="max-w-xs text-muted-foreground">
          该模型体积为 <span class="font-mono font-semibold text-foreground">{{ formatAssetSize(sizeBytes) }}</span>
          （超过 12 MB 自动预览阈值，已避免自动阻塞卡顿）
        </p>
        <Button size="xs" class="gap-1" @click="loadModel(true)">
          <BoxIcon class="size-3.5" />
          <span>点击按需加载 3D 预览</span>
        </Button>
      </template>

      <template v-else-if="errorMsg">
        <AlertTriangleIcon class="size-5 text-amber-500" />
        <p class="max-w-xs text-muted-foreground">{{ errorMsg }}</p>
      </template>
    </div>

    <!-- 底部内置动画条（仅当模型含骨骼动作片段时显示） -->
    <div
      v-if="clipNames.length && !loading && !errorMsg"
      class="pointer-events-auto absolute inset-x-2 bottom-2 z-10 flex items-center justify-between gap-2 rounded-xl border border-border/60 bg-background/85 px-2 py-1 text-[11px] backdrop-blur-xs"
    >
      <Button variant="ghost" size="xs" class="h-6 gap-1 px-2 text-[11px]" @click="toggleAnimPlay">
        <PauseIcon v-if="playingAnim" class="size-3" />
        <PlayIcon v-else class="size-3" />
        <span>{{ playingAnim ? "暂停动作" : "播放动作" }}</span>
      </Button>

      <select
        :value="activeClipIdx"
        class="h-6 max-w-44 truncate rounded-md border border-border/60 bg-transparent px-1.5 text-[11px] outline-none"
        @change="selectClip(Number(($event.target as HTMLSelectElement).value))"
      >
        <option v-for="(cname, idx) in clipNames" :key="idx" :value="idx" class="bg-background text-foreground">
          {{ cname }}
        </option>
      </select>
    </div>
  </div>
</template>
