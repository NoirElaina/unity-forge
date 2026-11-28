export interface AssetTypeStyle {
  badge: string;
  dot: string;
  label: string;
}

const ASSET_TYPE_STYLES: Record<string, AssetTypeStyle> = {
  Prefab: {
    label: "Prefab",
    dot: "bg-blue-500",
    badge: "border-blue-500/35 bg-blue-500/10 text-blue-700 dark:border-blue-400/35 dark:bg-blue-400/15 dark:text-blue-300",
  },
  Model: {
    label: "Model",
    dot: "bg-orange-500",
    badge: "border-orange-500/35 bg-orange-500/10 text-orange-700 dark:border-orange-400/35 dark:bg-orange-400/15 dark:text-orange-300",
  },
  Animation: {
    label: "Animation",
    dot: "bg-amber-500",
    badge: "border-amber-500/40 bg-amber-500/10 text-amber-700 dark:border-amber-400/35 dark:bg-amber-400/15 dark:text-amber-300",
  },
  Material: {
    label: "Material",
    dot: "bg-pink-500",
    badge: "border-pink-500/35 bg-pink-500/10 text-pink-700 dark:border-pink-400/35 dark:bg-pink-400/15 dark:text-pink-300",
  },
  Texture: {
    label: "Texture",
    dot: "bg-emerald-500",
    badge: "border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:border-emerald-400/35 dark:bg-emerald-400/15 dark:text-emerald-300",
  },
  ScriptableObject: {
    label: "SO",
    dot: "bg-violet-500",
    badge: "border-violet-500/35 bg-violet-500/10 text-violet-700 dark:border-violet-400/35 dark:bg-violet-400/15 dark:text-violet-300",
  },
  Script: {
    label: "Script",
    dot: "bg-sky-500",
    badge: "border-sky-500/35 bg-sky-500/10 text-sky-700 dark:border-sky-400/35 dark:bg-sky-400/15 dark:text-sky-300",
  },
  Scene: {
    label: "Scene",
    dot: "bg-teal-500",
    badge: "border-teal-500/35 bg-teal-500/10 text-teal-700 dark:border-teal-400/35 dark:bg-teal-400/15 dark:text-teal-300",
  },
  Audio: {
    label: "Audio",
    dot: "bg-fuchsia-500",
    badge: "border-fuchsia-500/35 bg-fuchsia-500/10 text-fuchsia-700 dark:border-fuchsia-400/35 dark:bg-fuchsia-400/15 dark:text-fuchsia-300",
  },
  Other: {
    label: "Other",
    dot: "bg-slate-400",
    badge: "border-slate-400/35 bg-slate-500/10 text-slate-600 dark:border-slate-500/35 dark:bg-slate-400/10 dark:text-slate-300",
  },
};

export function getAssetTypeStyle(assetType: string): AssetTypeStyle {
  return ASSET_TYPE_STYLES[assetType] ?? ASSET_TYPE_STYLES.Other;
}

export function getAssetTypeBadgeClass(assetType: string): string {
  return getAssetTypeStyle(assetType).badge;
}

export function getAssetTypeDotClass(assetType: string): string {
  return getAssetTypeStyle(assetType).dot;
}

export function getAssetStatusBadgeClass(status: string): string {
  if (status === "orphan") {
    return "border-amber-500/40 bg-amber-500/10 text-amber-700 dark:border-amber-400/35 dark:bg-amber-400/15 dark:text-amber-300";
  }
  return "border-destructive/40 bg-destructive/10 text-destructive dark:bg-destructive/20";
}
