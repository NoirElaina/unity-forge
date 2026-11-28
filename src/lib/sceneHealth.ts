import { formatAssetSize, isCoreProjectAsset } from "@/lib/projectPaths";
import type { SceneEnvironmentSummary, UnityAsset, UnitySceneSummary } from "@/types/unity";

export type HealthSeverity = "error" | "warn" | "info";

export interface SceneHealthFinding {
  id: string;
  severity: HealthSeverity;
  title: string;
  detail: string;
  relatedPaths?: string[];
}

export const DEFAULT_SCENE_ENV: SceneEnvironmentSummary = {
  camera_count: 0,
  light_count: 0,
  directional_light_count: 0,
  directional_light_color_hex: null,
  directional_light_intensity: null,
  canvas_count: 0,
  audio_listener_count: 0,
  audio_source_count: 0,
  collider_count: 0,
  particle_count: 0,
  terrain_count: 0,
  fog_color_hex: null,
  fog_density: null,
  ambient_color_hex: null,
  skybox_material_path: null,
  skybox_is_builtin: false,
};

export function getSceneEnv(scene: UnitySceneSummary): SceneEnvironmentSummary {
  return scene.environment ?? DEFAULT_SCENE_ENV;
}

/** 根据离线解析出的 .unity 环境、Build 配置和引用资产状态提取确定的排雷清单 */
export function buildSceneHealthFindings(
  scene: UnitySceneSummary,
  assetByPath: Map<string, UnityAsset>,
): SceneHealthFinding[] {
  const env = getSceneEnv(scene);
  const findings: SceneHealthFinding[] = [];
  const isCore = isCoreProjectAsset(scene.rel_path);

  if (env.audio_listener_count > 1) {
    findings.push({
      id: "multi-listener",
      severity: "error",
      title: `激活了 ${env.audio_listener_count} 个 AudioListener`,
      detail: "Unity 同一时刻只应有 1 个激活的 AudioListener，多余组件会导致运行时控制台持续告警。",
    });
  }

  const issueDeps = scene.deps.filter((dep) => {
    const a = assetByPath.get(dep);
    return Boolean(a && (a.status === "error" || (a.status === "warn" && a.issue)));
  });
  if (issueDeps.length > 0) {
    findings.push({
      id: "issue-deps",
      severity: "warn",
      title: `引用了 ${issueDeps.length} 个带告警资产`,
      detail: "所依赖的 Prefab/资产存在脚本或配置告警，进入运行前建议核验或排查。",
      relatedPaths: issueDeps,
    });
  }

  if (scene.in_build && !scene.build_enabled) {
    findings.push({
      id: "build-disabled",
      severity: "warn",
      title: "已登记到 Build Settings 但未启用",
      detail: "该场景勾选框目前关闭，导出包体或按 Build 列表切场景时将跳过它。",
    });
  } else if (!scene.in_build && isCore) {
    findings.push({
      id: "core-not-in-build",
      severity: "warn",
      title: "核心场景尚未加入 Build 列表",
      detail: "若游戏运行中需要切入此场景，请在 Build Settings 中启用它。",
    });
  }

  if (scene.build_enabled && env.camera_count === 0) {
    findings.push({
      id: "no-root-camera",
      severity: "info",
      title: "直挂 Camera 为 0",
      detail: "Build 场景中未发现顶层 Camera 组件（若主相机已封装在 Prefab 内属正常）。",
    });
  }

  if (scene.build_enabled && env.light_count === 0) {
    findings.push({
      id: "no-root-light",
      severity: "info",
      title: "直挂光源 Light 为 0",
      detail: "场景顶层无光源组件（可能使用 Prefab 布光或纯 UI/环境光场景）。",
    });
  }

  if (scene.size_bytes >= 5 * 1024 * 1024) {
    findings.push({
      id: "large-scene-file",
      severity: "info",
      title: `场景文件体积较大 (${formatAssetSize(scene.size_bytes)})`,
      detail: "单文件超过 5MB，通常说明场景内直接放置了大量节点覆盖、内嵌网格或烘焙数据。",
    });
  }

  return findings;
}
