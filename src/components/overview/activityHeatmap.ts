import type { GitCommitDay, RecentFileEvent } from "@/types/unity";

export interface ActivityDayCell {
  date: string;
  weekdayLabel: string;
  commits: number;
  commitSubjects: string[];
  files: RecentFileEvent[];
  score: number;
  level: 0 | 1 | 2 | 3 | 4;
  isToday: boolean;
  isFuture: boolean;
}

export interface ActivityWeekCol {
  weekIdx: number;
  monthLabel: string;
  days: ActivityDayCell[];
}

export interface ActivitySummary {
  weeks: ActivityWeekCol[];
  allDays: ActivityDayCell[];
  streakDays: number;
  activeDays30: number;
  totalCommits: number;
  totalFiles: number;
  todayCell: ActivityDayCell | null;
}

const WEEKDAY_ZH = ["日", "一", "二", "三", "四", "五", "六"];

export function toLocalDateKey(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function addDays(base: Date, offset: number): Date {
  const copy = new Date(base.getFullYear(), base.getMonth(), base.getDate() + offset);
  return copy;
}

function scoreToLevel(score: number): 0 | 1 | 2 | 3 | 4 {
  if (score <= 0) return 0;
  if (score <= 2) return 1;
  if (score <= 6) return 2;
  if (score <= 14) return 3;
  return 4;
}

export function buildActivityHeatmap(
  gitCommitsDaily: GitCommitDay[] = [],
  recentFileEvents: RecentFileEvent[] = [],
  weekCount = 20,
): ActivitySummary {
  const now = new Date();
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const todayKey = toLocalDateKey(today);

  // Align grid columns cleanly Monday -> Sunday
  const jsDay = today.getDay(); // 0=Sun..6=Sat
  const daysSinceMonday = (jsDay + 6) % 7;
  const currentMonday = addDays(today, -daysSinceMonday);
  const startDate = addDays(currentMonday, -(weekCount - 1) * 7);

  const commitMap = new Map<string, GitCommitDay>();
  for (const c of gitCommitsDaily) {
    commitMap.set(c.date, c);
  }

  const fileMap = new Map<string, RecentFileEvent[]>();
  for (const f of recentFileEvents) {
    if (!f.mtime_secs) continue;
    const key = toLocalDateKey(new Date(f.mtime_secs * 1000));
    const list = fileMap.get(key) ?? [];
    list.push(f);
    fileMap.set(key, list);
  }

  const weeks: ActivityWeekCol[] = [];
  const allDays: ActivityDayCell[] = [];
  let prevMonth = -1;
  let todayCell: ActivityDayCell | null = null;

  for (let w = 0; w < weekCount; w++) {
    const colStart = addDays(startDate, w * 7);
    const days: ActivityDayCell[] = [];
    let monthLabel = "";

    for (let r = 0; r < 7; r++) {
      const d = addDays(colStart, r);
      const dateKey = toLocalDateKey(d);
      const isFuture = d.getTime() > today.getTime();
      const isToday = dateKey === todayKey;

      if (!monthLabel && d.getMonth() !== prevMonth && !isFuture) {
        monthLabel = `${d.getMonth() + 1}月`;
        prevMonth = d.getMonth();
      }

      const cInfo = commitMap.get(dateKey);
      const fList = fileMap.get(dateKey) ?? [];
      const commits = isFuture ? 0 : cInfo?.count ?? 0;
      const files = isFuture ? [] : fList;
      const score = commits * 3 + files.length;

      const cell: ActivityDayCell = {
        date: dateKey,
        weekdayLabel: `周${WEEKDAY_ZH[d.getDay()]}`,
        commits,
        commitSubjects: cInfo?.subjects ?? [],
        files,
        score,
        level: isFuture ? 0 : scoreToLevel(score),
        isToday,
        isFuture,
      };
      if (isToday) todayCell = cell;
      days.push(cell);
      if (!isFuture) allDays.push(cell);
    }
    weeks.push({ weekIdx: w, monthLabel, days });
  }

  // Compute current active streak ending today (or yesterday if today not touched yet)
  let streakDays = 0;
  for (let i = allDays.length - 1; i >= 0; i--) {
    const c = allDays[i];
    if (c.score > 0) {
      streakDays++;
    } else if (c.isToday) {
      continue;
    } else {
      break;
    }
  }

  const recent30 = allDays.slice(-30);
  const activeDays30 = recent30.filter((d) => d.score > 0).length;
  const totalCommits = allDays.reduce((s, d) => s + d.commits, 0);
  const totalFiles = allDays.reduce((s, d) => s + d.files.length, 0);

  return {
    weeks,
    allDays,
    streakDays,
    activeDays30,
    totalCommits,
    totalFiles,
    todayCell,
  };
}
