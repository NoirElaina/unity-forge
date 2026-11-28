export const VENDOR_FOLDER_PREFIXES = [
  "Assets/Plugins/",
  "Assets/Synty/",
  "Assets/Invector",
  "Assets/TextMesh Pro/",
  "Assets/ThirdParty/",
  "Assets/DOTween/",
  "Assets/Demigiant/",
  "Assets/TutorialInfo/",
  "Assets/External/",
];

/** 判断资产/场景路径是否属于项目自身核心目录（非三方插件 Demo 目录） */
export function isCoreProjectAsset(relPath: string): boolean {
  return !VENDOR_FOLDER_PREFIXES.some((prefix) => relPath.startsWith(prefix));
}

export function formatAssetSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}
