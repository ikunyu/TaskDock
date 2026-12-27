import type { Task } from '../task-types';
import { inView, localDate, widgetTasks } from './tasks';

export interface Finding {
  // Only summary may be included in a shared report.
  summary: string;
  localTitle: string;
  advice: string;
}

export function inspectTasks(tasks: Task[], now = Date.now()) {
  const today = localDate(new Date(now));
  const visible = widgetTasks(tasks, today, now).filter((t) => t.status === 'pending');
  const shown = new Set(visible.map((t) => t.id));
  const bySeries = new Map<string, Task[]>();
  const byName = new Map<string, Task[]>();
  const findings: Finding[] = [];
  let missing = 0;
  const add = (groups: Map<string, Task[]>, key: string, task: Task) => {
    const group = groups.get(key);
    if (group) group.push(task);
    else groups.set(key, [task]);
  };
  for (const t of tasks) {
    if (t.deletedAt || t.status !== 'pending') continue;
    const s = t.schedule;
    if (s?.config.recurrence && (!s.seriesId || !s.occurrenceDate)) missing++;
    if (s?.seriesId && s.occurrenceDate && s.occurrenceDate <= today) add(bySeries, s.seriesId, t);
    if (inView(t, 'today', today, now)) add(byName, t.title.trim().replace(/\s+/g, ' '), t);
  }
  for (const group of bySeries.values()) {
    if (group.length < 2) continue;
    const dates = group.map((t) => t.schedule!.occurrenceDate!).sort();
    const days = Math.round((Date.parse(today) - Date.parse(dates[0]!)) / 86400000);
    findings.push({
      localTitle: group[0]!.title,
      summary: `同一系列有 ${group.length} 期待办，最早距今 ${days} 天，今日显示 ${group.filter((t) => shown.has(t.id)).length} 条`,
      advice: '先保留当前一期。稍后重新自检，若仍有多期，请复制报告排查。',
    });
  }
  for (const [name, group] of byName) {
    if (group.length < 2) continue;
    const series = new Set(group.map((t) => t.schedule?.seriesId).filter(Boolean)).size;
    const ordinary = group.filter((t) => !t.schedule?.seriesId).length;
    if (series + ordinary < 2) continue;
    const past = group.filter((t) => t.plannedDate && t.plannedDate < today).length;
    findings.push({
      localTitle: name,
      summary: `同名待办 ${group.length} 条，涉及 ${series} 个系列、${ordinary} 条无系列任务，早于今天 ${past} 条，今日显示 ${group.filter((t) => shown.has(t.id)).length} 条`,
      advice:
        series > 1
          ? '这些任务来自不同的重复计划。请核对各自的开始日期和重复规则。'
          : '这些是独立记录，同名不一定是重复。请核对各自的计划日期。',
    });
  }
  return { findings, missing, count: visible.length, series: bySeries.size };
}
