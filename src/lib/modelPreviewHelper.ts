import type * as THREE from "three";

export const MODEL_PREVIEW_EXTS = new Set(["fbx", "obj", "glb", "gltf"]);
export const AUTO_MODEL_LIMIT_BYTES = 12 * 1024 * 1024;
export const HARD_MODEL_LIMIT_BYTES = 40 * 1024 * 1024;

export interface ModelStats {
  meshCount: number;
  vertexCount: number;
  triangleCount: number;
  materialSlots: number;
  sizeX: number;
  sizeY: number;
  sizeZ: number;
}

export function isSupportedPreviewModel(relPath: string): boolean {
  const ext = relPath.split(".").pop()?.toLowerCase() ?? "";
  return MODEL_PREVIEW_EXTS.has(ext);
}

export function getModelExt(relPath: string): string {
  return relPath.split(".").pop()?.toLowerCase() ?? "";
}

export function toArrayBuffer(raw: ArrayBuffer | Uint8Array | number[]): ArrayBuffer {
  if (raw instanceof ArrayBuffer) return raw;
  if (raw instanceof Uint8Array) {
    const copy = new Uint8Array(raw.byteLength);
    copy.set(raw);
    return copy.buffer;
  }
  return new Uint8Array(raw).buffer;
}

export function formatTriangleCount(tris: number): string {
  if (tris >= 1_000_000) return `${(tris / 1_000_000).toFixed(2)}M`;
  if (tris >= 1_000) return `${(tris / 1_000).toFixed(1)}k`;
  return String(tris);
}

/** 统计网格顶点数、面数、材质槽位，并测量实际包围盒尺寸 */
export function inspectAndCenterModel(
  three: typeof THREE,
  root: THREE.Object3D,
): { stats: ModelStats; maxDim: number; center: THREE.Vector3 } {
  root.updateMatrixWorld(true);
  const box = new three.Box3().setFromObject(root);
  const size = new three.Vector3();
  const center = new three.Vector3();

  if (!box.isEmpty()) {
    box.getSize(size);
    box.getCenter(center);
    // Shift so X/Z are centered and bottom rests cleanly on grid Y=0
    root.position.x -= center.x;
    root.position.z -= center.z;
    root.position.y -= box.min.y;
    root.updateMatrixWorld(true);
  }

  let meshCount = 0;
  let vertexCount = 0;
  let triangleCount = 0;
  const matSet = new Set<THREE.Material>();

  root.traverse((obj) => {
    const mesh = obj as THREE.Mesh;
    if (!mesh.isMesh || !mesh.geometry) return;
    meshCount++;
    const geom = mesh.geometry;
    const pos = geom.getAttribute("position");
    if (pos) vertexCount += pos.count;
    if (geom.index) {
      triangleCount += Math.round(geom.index.count / 3);
    } else if (pos) {
      triangleCount += Math.round(pos.count / 3);
    }
    if (Array.isArray(mesh.material)) {
      for (const m of mesh.material) matSet.add(m);
    } else if (mesh.material) {
      matSet.add(mesh.material);
    }
  });

  const newBox = new three.Box3().setFromObject(root);
  const newCenter = new three.Vector3(0, 0.5, 0);
  if (!newBox.isEmpty()) {
    newBox.getCenter(newCenter);
  }
  const maxDim = Math.max(size.x, size.y, size.z, 0.25);

  return {
    stats: {
      meshCount,
      vertexCount,
      triangleCount,
      materialSlots: matSet.size,
      sizeX: Number(size.x.toFixed(2)),
      sizeY: Number(size.y.toFixed(2)),
      sizeZ: Number(size.z.toFixed(2)),
    },
    maxDim,
    center: newCenter,
  };
}

/** 释放模型几何体、材质与纹理贴图，避免切换资产造成 GPU 内存泄漏 */
export function disposeObject3D(root: THREE.Object3D | null | undefined) {
  if (!root) return;
  const texProps = [
    "map",
    "normalMap",
    "roughnessMap",
    "metalnessMap",
    "emissiveMap",
    "aoMap",
    "bumpMap",
    "alphaMap",
  ] as const;

  const disposeMat = (m: THREE.Material) => {
    const rec = m as unknown as Record<string, unknown>;
    for (const k of texProps) {
      const tex = rec[k] as { dispose?: () => void } | undefined;
      if (tex && typeof tex.dispose === "function") {
        tex.dispose();
      }
    }
    m.dispose();
  };

  root.traverse((obj) => {
    const mesh = obj as THREE.Mesh;
    if (mesh.geometry) {
      mesh.geometry.dispose();
    }
    if (mesh.material) {
      if (Array.isArray(mesh.material)) {
        for (const m of mesh.material) disposeMat(m);
      } else {
        disposeMat(mesh.material);
      }
    }
  });
}
