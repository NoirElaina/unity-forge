import { useWorkbench } from "@/composables/useWorkbench";
import type { DocItem, RoadmapTask } from "@/types/unity";

export interface OutboundKnowledgeRef {
  kind: "asset" | "so" | "doc";
  target: string;
  label: string;
  ok: boolean;
}

export interface DocBacklinkItem {
  doc: DocItem;
  excerpt: string;
}

export interface TargetBacklinks {
  docs: DocBacklinkItem[];
  tasks: RoadmapTask[];
}

function stripMdExt(name: string): string {
  return name.replace(/\.md$/i, "");
}

function docMatchesToken(doc: DocItem, rawToken: string): boolean {
  const token = rawToken.split("#")[0].trim().toLowerCase();
  if (!token) return false;
  return (
    doc.rel_path.toLowerCase() === token ||
    doc.filename.toLowerCase() === token ||
    stripMdExt(doc.filename).toLowerCase() === stripMdExt(token) ||
    doc.title.toLowerCase() === stripMdExt(token)
  );
}

function firstMatchingLine(content: string, patterns: string[]): string {
  for (const line of content.split("\n")) {
    const low = line.toLowerCase();
    if (patterns.some((p) => p && low.includes(p))) {
      return line.trim().slice(0, 90);
    }
  }
  return "";
}

export function useKnowledgeLinks() {
  const { project } = useWorkbench();

  function extractOutboundRefs(content: string): OutboundKnowledgeRef[] {
    const out: OutboundKnowledgeRef[] = [];
    const seen = new Set<string>();

    for (const match of content.matchAll(/@(asset|so|doc):([^\s<)\]]+)/g)) {
      const kind = match[1] as "asset" | "so" | "doc";
      const target = match[2];
      const key = `${kind}:${target}`;
      if (seen.has(key)) continue;
      seen.add(key);

      let ok = false;
      if (kind === "so") {
        ok = Boolean(project.value?.so_schemas.some((s) => s.instances.some((i) => i.id === target)));
      } else if (kind === "doc") {
        ok = Boolean(project.value?.docs.some((d) => docMatchesToken(d, target)));
      } else {
        ok = Boolean(project.value?.assets.some((a) => a.rel_path === target || a.name === target));
      }
      out.push({ kind, target, label: target.split("/").pop() || target, ok });
    }

    for (const match of content.matchAll(/\[\[([^\]|]+)(?:\|[^\]]+)?\]\]/g)) {
      const rawTarget = match[1].trim();
      const key = `wiki:${rawTarget}`;
      if (!rawTarget || seen.has(key)) continue;
      seen.add(key);

      const matchedDoc = project.value?.docs.find((d) => docMatchesToken(d, rawTarget));
      out.push({
        kind: "doc",
        target: matchedDoc?.rel_path ?? rawTarget,
        label: rawTarget.split("#")[0],
        ok: Boolean(matchedDoc),
      });
    }

    return out;
  }

  function getBacklinksForDoc(doc: DocItem): TargetBacklinks {
    if (!project.value) return { docs: [], tasks: [] };

    const docs: DocBacklinkItem[] = [];
    for (const other of project.value.docs) {
      if (other.id === doc.id) continue;
      const refs = extractOutboundRefs(other.content);
      const hit = refs.find((r) => r.kind === "doc" && docMatchesToken(doc, r.target));
      if (hit) {
        const excerpt = firstMatchingLine(other.content, [
          `[[${doc.title.toLowerCase()}`,
          `[[${stripMdExt(doc.filename).toLowerCase()}`,
          `@doc:${doc.rel_path.toLowerCase()}`,
          hit.label.toLowerCase(),
        ]);
        docs.push({ doc: other, excerpt });
      }
    }

    const tasks = project.value.roadmap.filter(
      (t) => t.ref_kind === "doc" && docMatchesToken(doc, t.ref_id),
    );
    return { docs, tasks };
  }

  function getBacklinksForAsset(relPath: string, soId?: string): TargetBacklinks {
    if (!project.value || (!relPath && !soId)) return { docs: [], tasks: [] };
    const cleanPath = relPath.replace(/\\/g, "/");
    const fileName = cleanPath.split("/").pop() || "";

    const docs: DocBacklinkItem[] = [];
    for (const doc of project.value.docs) {
      const refs = extractOutboundRefs(doc.content);
      const hit = refs.find((r) => {
        if (r.kind === "asset" && cleanPath) {
          return r.target === cleanPath || (fileName && r.target === fileName);
        }
        if (r.kind === "so" && soId) {
          return r.target === soId;
        }
        return false;
      });
      if (hit) {
        const excerpt = firstMatchingLine(doc.content, [
          cleanPath.toLowerCase(),
          soId ? `@so:${soId.toLowerCase()}` : "",
          fileName.toLowerCase(),
        ]);
        docs.push({ doc, excerpt });
      }
    }

    const tasks = project.value.roadmap.filter((t) => {
      if (t.ref_kind === "so" && soId && t.ref_id === soId) return true;
      if (t.ref_kind === "asset" && cleanPath) {
        return t.ref_id === cleanPath || (fileName && t.ref_id === fileName);
      }
      return false;
    });
    return { docs, tasks };
  }

  return {
    extractOutboundRefs,
    getBacklinksForDoc,
    getBacklinksForAsset,
  };
}
