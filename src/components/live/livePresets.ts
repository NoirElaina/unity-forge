export interface EvalPreset {
  id: string;
  label: string;
  code: string;
}

export const EVAL_PRESETS: EvalPreset[] = [
  {
    id: "active-scene",
    label: "当前场景信息",
    code: 'var s = UnityEngine.SceneManagement.SceneManager.GetActiveScene(); return s.name + " (" + s.path + ") | 根物体: " + s.rootCount + " | dirty=" + s.isDirty;',
  },
  {
    id: "missing-scripts",
    label: "扫描 Missing Script",
    code: 'var sb = new System.Text.StringBuilder(); foreach (var go in UnityEngine.Object.FindObjectsByType<UnityEngine.GameObject>(UnityEngine.FindObjectsInactive.Include, UnityEngine.FindObjectsSortMode.None)) { int c = UnityEditor.GameObjectUtility.GetMonoBehavioursWithMissingScriptCount(go); if (c > 0) sb.AppendLine(go.GetInstanceID() + "\\t" + go.name + "\\t丢失脚本组件数: " + c); } return sb.ToString();',
  },
  {
    id: "camera-audio",
    label: "体检相机与音频监听器",
    code: 'var sb = new System.Text.StringBuilder(); var cams = UnityEngine.Object.FindObjectsByType<UnityEngine.Camera>(UnityEngine.FindObjectsInactive.Exclude, UnityEngine.FindObjectsSortMode.None); var listeners = UnityEngine.Object.FindObjectsByType<UnityEngine.AudioListener>(UnityEngine.FindObjectsInactive.Exclude, UnityEngine.FindObjectsSortMode.None); sb.AppendLine("SUMMARY\\t激活相机: " + cams.Length + " 个 · 激活 AudioListener: " + listeners.Length + " 个"); if (listeners.Length > 1) foreach (var l in listeners) sb.AppendLine(l.gameObject.GetInstanceID() + "\\t" + l.gameObject.name + "\\t存在多个激活 AudioListener（建议只留 1 个）"); foreach (var c in cams) sb.AppendLine(c.gameObject.GetInstanceID() + "\\t" + c.gameObject.name + "\\tCamera 深度=" + c.depth + " · Tag=" + c.tag); return sb.ToString();',
  },
  {
    id: "unload-unused",
    label: "释放闲置资源内存",
    code: 'UnityEditor.EditorUtility.UnloadUnusedAssetsImmediate(); System.GC.Collect(); return "已清理未引用资源并执行 GC 回收";',
  },
  {
    id: "scene-component-stats",
    label: "统计灯光/物理/UI组件",
    code: 'var sb = new System.Text.StringBuilder(); var lights = UnityEngine.Object.FindObjectsByType<UnityEngine.Light>(UnityEngine.FindObjectsInactive.Include, UnityEngine.FindObjectsSortMode.None); var cols = UnityEngine.Object.FindObjectsByType<UnityEngine.Collider>(UnityEngine.FindObjectsInactive.Include, UnityEngine.FindObjectsSortMode.None); var cols2d = UnityEngine.Object.FindObjectsByType<UnityEngine.Collider2D>(UnityEngine.FindObjectsInactive.Include, UnityEngine.FindObjectsSortMode.None); var canvases = UnityEngine.Object.FindObjectsByType<UnityEngine.Canvas>(UnityEngine.FindObjectsInactive.Include, UnityEngine.FindObjectsSortMode.None); sb.AppendLine("SUMMARY\\tLight: " + lights.Length + " · Collider(3D/2D): " + cols.Length + "/" + cols2d.Length + " · Canvas UI: " + canvases.Length); foreach (var l in lights) sb.AppendLine(l.gameObject.GetInstanceID() + "\\t" + l.gameObject.name + "\\t灯光类型=" + l.type + " · 强度=" + l.intensity); foreach (var c in canvases) sb.AppendLine(c.gameObject.GetInstanceID() + "\\t" + c.gameObject.name + "\\tCanvas RenderMode=" + c.renderMode); return sb.ToString();',
  },
];

export interface LiveConsoleEntry {
  seq?: number;
  level?: string;
  logType?: string;
  type?: string;
  severity?: string;
  message?: string;
  condition?: string;
  stackTrace?: string;
  timestamp?: string;
}

export interface LiveHierarchyNode {
  name?: string;
  instanceId?: number;
  hierarchyPath?: string;
  activeSelf?: boolean;
  activeInHierarchy?: boolean;
  components?: string[];
  children?: LiveHierarchyNode[];
}

export interface AuditFindingRow {
  instanceId: number | null;
  name: string;
  detail: string;
  isSummary?: boolean;
}

export function extractEvalString(data: unknown): string {
  if (typeof data === "string") return data;
  if (data && typeof data === "object") {
    const d = data as Record<string, unknown>;
    if (typeof d.result === "string") return d.result;
    if (d.result !== undefined) return String(d.result);
    return JSON.stringify(data, null, 2);
  }
  return String(data ?? "");
}

export function parseTabAuditOutput(raw: string): AuditFindingRow[] {
  const rows: AuditFindingRow[] = [];
  for (const line of raw.split(/\r?\n/)) {
    const t = line.trim();
    if (!t) continue;
    const parts = t.split("\t");
    if (parts[0] === "SUMMARY") {
      rows.push({ instanceId: null, name: "巡检概览", detail: parts.slice(1).join(" · "), isSummary: true });
      continue;
    }
    if (parts.length >= 3) {
      const idNum = Number(parts[0]);
      rows.push({
        instanceId: Number.isFinite(idNum) && idNum !== 0 ? idNum : null,
        name: parts[1],
        detail: parts.slice(2).join(" "),
      });
    } else {
      rows.push({ instanceId: null, name: "结果", detail: t });
    }
  }
  return rows;
}
