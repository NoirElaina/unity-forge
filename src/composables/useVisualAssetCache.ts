import { ref } from "vue";
import { useWorkbench } from "@/composables/useWorkbench";
import type { MaterialVisualMeta } from "@/types/unity";

const IMAGE_PREVIEW_EXTS = new Set(["png", "jpg", "jpeg", "webp", "gif", "svg"]);
const AUDIO_PREVIEW_EXTS = new Set(["wav", "mp3", "ogg"]);
const MAX_CONCURRENT_THUMBS = 4;

const thumbUrls = ref<Record<string, string | null>>({});
const imageDims = ref<Record<string, { w: number; h: number }>>({});
const materialVisuals = ref<Record<string, MaterialVisualMeta>>({});
const audioUrls = ref<Record<string, string | null>>({});
const playingAudioKey = ref<string | null>(null);

const queuedPaths: string[] = [];
const pendingKeys = new Set<string>();
let activeCount = 0;
let sharedAudio: HTMLAudioElement | null = null;

export function isSupportedPreviewImage(relPath: string): boolean {
  const ext = relPath.split(".").pop()?.toLowerCase() ?? "";
  return IMAGE_PREVIEW_EXTS.has(ext);
}

export function isSupportedPreviewAudio(relPath: string): boolean {
  const ext = relPath.split(".").pop()?.toLowerCase() ?? "";
  return AUDIO_PREVIEW_EXTS.has(ext);
}

export function cacheKeyForAsset(rootPath: string, relPath: string): string {
  return `${rootPath}::${relPath}`;
}

export function useVisualAssetCache() {
  const { project, readAssetThumbnail, readAssetAudio, readMaterialVisuals, notify } = useWorkbench();

  function keyOf(relPath: string): string {
    return cacheKeyForAsset(project.value?.root_path || "", relPath);
  }

  function pumpQueue() {
    while (activeCount < MAX_CONCURRENT_THUMBS && queuedPaths.length > 0) {
      const nextRel = queuedPaths.shift()!;
      const k = keyOf(nextRel);
      activeCount++;
      void readAssetThumbnail(nextRel)
        .then((url) => {
          thumbUrls.value = { ...thumbUrls.value, [k]: url };
        })
        .catch(() => {
          thumbUrls.value = { ...thumbUrls.value, [k]: null };
        })
        .finally(() => {
          pendingKeys.delete(k);
          activeCount--;
          pumpQueue();
        });
    }
  }

  function ensureThumbnail(relPath: string) {
    if (!relPath || !isSupportedPreviewImage(relPath)) return;
    const k = keyOf(relPath);
    if (k in thumbUrls.value || pendingKeys.has(k)) return;
    pendingKeys.add(k);
    queuedPaths.push(relPath);
    pumpQueue();
  }

  function recordImageDims(relPath: string, w: number, h: number) {
    if (w <= 0 || h <= 0) return;
    const k = keyOf(relPath);
    if (!imageDims.value[k]) {
      imageDims.value = { ...imageDims.value, [k]: { w, h } };
    }
  }

  async function ensureMaterials(relPaths: string[], guidToRel: Map<string, string>) {
    const missing = relPaths.filter((p) => {
      const k = keyOf(p);
      return !(k in materialVisuals.value);
    });
    if (!missing.length) return;
    const batch = missing.slice(0, 40);
    // Mark eagerly to avoid duplicate fetches on rapid scroll
    const placeholder: Record<string, MaterialVisualMeta> = {};
    for (const p of batch) {
      placeholder[keyOf(p)] = {
        color_rgba: null,
        color_hex: null,
        emission_hex: null,
        main_tex_guid: null,
        metallic: null,
        smoothness: null,
      };
    }
    materialVisuals.value = { ...materialVisuals.value, ...placeholder };

    const res = await readMaterialVisuals(batch);
    const updated: Record<string, MaterialVisualMeta> = {};
    for (const [rel, meta] of Object.entries(res)) {
      updated[keyOf(rel)] = meta;
      if (meta.main_tex_guid) {
        const texPath = guidToRel.get(meta.main_tex_guid);
        if (texPath) ensureThumbnail(texPath);
      }
    }
    if (Object.keys(updated).length) {
      materialVisuals.value = { ...materialVisuals.value, ...updated };
    }
  }

  function stopAudio() {
    if (sharedAudio) {
      sharedAudio.pause();
      sharedAudio.currentTime = 0;
    }
    playingAudioKey.value = null;
  }

  async function toggleAudioPreview(relPath: string) {
    const k = keyOf(relPath);
    if (playingAudioKey.value === k) {
      stopAudio();
      return;
    }
    stopAudio();
    let url = audioUrls.value[k];
    if (url === undefined) {
      url = await readAssetAudio(relPath);
      audioUrls.value = { ...audioUrls.value, [k]: url };
    }
    if (!url) {
      notify("该音频格式暂不支持内嵌试听或体积超过 10MB");
      return;
    }
    if (!sharedAudio) {
      sharedAudio = new Audio();
      sharedAudio.onended = () => {
        playingAudioKey.value = null;
      };
    }
    sharedAudio.src = url;
    playingAudioKey.value = k;
    try {
      await sharedAudio.play();
    } catch (err) {
      playingAudioKey.value = null;
      notify(`试听失败: ${String(err)}`);
    }
  }

  function invalidatePaths(paths: string[], guidToRel: Map<string, string>) {
    const nextThumbs = { ...thumbUrls.value };
    const nextMats = { ...materialVisuals.value };
    const matsToReload: string[] = [];
    for (const p of paths) {
      const k = keyOf(p);
      delete nextThumbs[k];
      delete nextMats[k];
      if (p.toLowerCase().endsWith(".mat")) matsToReload.push(p);
    }
    thumbUrls.value = nextThumbs;
    materialVisuals.value = nextMats;
    for (const p of paths) {
      if (isSupportedPreviewImage(p)) ensureThumbnail(p);
    }
    if (matsToReload.length) {
      void ensureMaterials(matsToReload, guidToRel);
    }
  }

  return {
    thumbUrls,
    imageDims,
    materialVisuals,
    audioUrls,
    playingAudioKey,
    keyOf,
    ensureThumbnail,
    recordImageDims,
    ensureMaterials,
    toggleAudioPreview,
    stopAudio,
    invalidatePaths,
  };
}
