import type { SoFieldDef, SoInstance } from "@/types/unity";

const INT_TYPES = new Set(["int", "long", "uint", "short", "byte"]);

export function isIntegerField(field: SoFieldDef): boolean {
  return INT_TYPES.has((field.raw_type || "").trim());
}

export function formatNumericByField(val: number, field: SoFieldDef): string {
  if (!Number.isFinite(val)) return "0";
  if (isIntegerField(field)) {
    return String(Math.round(val));
  }
  return String(Number(val.toFixed(4)));
}

export function clampNumericToField(val: number, field: SoFieldDef): number {
  let next = val;
  if (typeof field.range_min === "number") next = Math.max(field.range_min, next);
  if (typeof field.range_max === "number") next = Math.min(field.range_max, next);
  return isIntegerField(field) ? Math.round(next) : next;
}

export function isOutOfRange(raw: string | undefined, field: SoFieldDef): boolean {
  if (field.field_type !== "number") return false;
  if (typeof field.range_min !== "number" && typeof field.range_max !== "number") return false;
  const num = Number(raw);
  if (!Number.isFinite(num)) return true;
  if (typeof field.range_min === "number" && num < field.range_min) return true;
  if (typeof field.range_max === "number" && num > field.range_max) return true;
  return false;
}

export function computeFieldStep(field: SoFieldDef): number {
  if (isIntegerField(field)) return 1;
  if (typeof field.range_min === "number" && typeof field.range_max === "number") {
    const span = Math.abs(field.range_max - field.range_min);
    if (span <= 2) return 0.01;
    if (span <= 20) return 0.1;
    if (span <= 100) return 0.5;
  }
  return 0.1;
}

export function isTruthyBool(raw: string | undefined): boolean {
  return raw === "1" || raw?.toLowerCase() === "true";
}

export function formatRefDisplay(
  values: Record<string, string>,
  resolvedRefs: Record<string, string> | undefined,
  key: string,
): string {
  const resolved = resolvedRefs?.[key];
  if (resolved) return resolved;
  const raw = values[key];
  if (!raw || raw === "[]" || raw.includes("fileID: 0")) return "None";
  return raw;
}

export function getShortRefName(display: string): string {
  if (!display || display === "None" || display.startsWith("未赋值")) return "None";
  return display.split("/").pop() || display;
}

export function isImageAssetPath(path: string | undefined): boolean {
  if (!path) return false;
  return /\.(png|jpe?g|webp|gif)$/i.test(path.trim());
}

/**
 * Parses CSV or tab-separated Excel clipboard text while preserving quoted commas and escaped quotes.
 */
export function parseCsvOrTsv(input: string): string[][] {
  const clean = input.replace(/^\uFEFF/, "").replace(/\r\n/g, "\n").replace(/\r/g, "\n").trim();
  if (!clean) return [];

  const firstLine = clean.split("\n")[0] || "";
  const delimiter = (firstLine.match(/\t/g)?.length ?? 0) > (firstLine.match(/,/g)?.length ?? 0) ? "\t" : ",";

  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let inQuotes = false;

  for (let i = 0; i < clean.length; i++) {
    const ch = clean[i];
    if (ch === '"') {
      if (inQuotes && clean[i + 1] === '"') {
        cell += '"';
        i++;
      } else {
        inQuotes = !inQuotes;
      }
      continue;
    }
    if (!inQuotes && ch === delimiter) {
      row.push(cell.trim());
      cell = "";
      continue;
    }
    if (!inQuotes && ch === "\n") {
      row.push(cell.trim());
      if (row.some((c) => c !== "")) rows.push(row);
      row = [];
      cell = "";
      continue;
    }
    cell += ch;
  }
  row.push(cell.trim());
  if (row.some((c) => c !== "")) rows.push(row);
  return rows;
}

export function getInstanceDisplayName(inst: SoInstance): string {
  return inst.values.weaponDisplayName || inst.values.displayName || inst.values.title || inst.id;
}
