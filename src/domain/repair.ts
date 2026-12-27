import type { Task, TaskDraft, TaskSnapshot } from '../task-types';
import type { Recurrence, ScheduleConfig } from '../schedule-types';

export interface Source {
  key: string;
  title: string;
  start: string;
  rule: Recurrence | null;
  active: boolean;
  continues: boolean;
  missingDate: boolean;
  pending: string[];
  current: string | null;
  template: TaskDraft | null;
}
export interface Inspection {
  snapshot: TaskSnapshot;
  groups: Source[][];
  epoch: number;
  today: string;
}

export function aligned(source: Source, day: string) {
  const r = source.rule;
  if (!r || day < source.start || (r.until && day > r.until)) return false;
  const d = new Date(day),
    start = new Date(source.start);
  const delta = (+d - +start) / 86400000;
  if (r.frequency === 'weekly')
    return (
      Math.floor((delta + ((start.getUTCDay() + 6) % 7)) / 7) % r.interval === 0 &&
      r.weekdays.includes((d.getUTCDay() + 6) % 7)
    );
  if (r.frequency === 'monthly') {
    const months =
      12 * (d.getUTCFullYear() - start.getUTCFullYear()) + d.getUTCMonth() - start.getUTCMonth();
    const last = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + 1, 0)).getUTCDate();
    return (
      months % r.interval === 0 &&
      d.getUTCDate() === Math.min(last, r.monthDay ?? start.getUTCDate())
    );
  }
  return delta % r.interval === 0;
}
export function ruleText(s: Source) {
  const r = s.rule;
  if (!r) return '独立任务';
  const unit =
    r.frequency === 'weekly'
      ? '周（' +
        [...r.weekdays]
          .sort()
          .map((i) => '一二三四五六日'[i])
          .join('、') +
        '）'
      : r.frequency === 'monthly'
        ? '个月 ' + (r.monthDay ?? Number(s.start.slice(-2))) + ' 日'
        : '天';
  return '每 ' + r.interval + ' ' + unit + (r.until ? '，至 ' + r.until : '');
}
export function clock(at?: string | null) {
  if (!at) return '';
  const d = new Date(at);
  return Number.isNaN(+d)
    ? at
    : d.toLocaleTimeString('zh-CN', { hour12: false, hour: '2-digit', minute: '2-digit' });
}
function reminder(c?: ScheduleConfig | null) {
  return JSON.stringify([
    clock(c?.at),
    c?.atDeadline ?? false,
    [...(c?.beforeMinutes ?? [])].sort(),
    c?.reminderRepeat ?? null,
  ]);
}
export function compare(a: Source, b: Source, tasks: Map<string, Task>) {
  const notes: string[] = [];
  if (a.rule && b.rule) notes.push(ruleText(a) === ruleText(b) ? '规则相同' : '规则不同');
  const [earlier, later] = a.start <= b.start ? [a, b] : [b, a];
  if (earlier.rule) notes.push(aligned(earlier, later.start) ? '日期符合周期' : '日期偏离周期');
  else if (a.start === b.start) notes.push('同一天');
  const pick = (s: Source) => tasks.get(s.current ?? s.pending[0] ?? '');
  const x = pick(a),
    y = pick(b);
  const u = x ?? a.template,
    v = y ?? b.template;
  if (u && v) {
    const sub = (t: Task | TaskDraft) => JSON.stringify(t.subtasks.map((z) => z.title.trim()));
    if (u.description || v.description)
      notes.push(u.description === v.description ? '备注相同' : '备注不同');
    if (u.subtasks.length || v.subtasks.length)
      notes.push(sub(u) === sub(v) ? '子任务相同' : '子任务不同');
    const m = reminder(x ? x.schedule?.config : a.template?.schedule),
      n = reminder(y ? y.schedule?.config : b.template?.schedule);
    if (m !== n) notes.push('提醒不同');
    else if (m !== reminder()) notes.push('提醒相同');
    if (u.categoryId !== v.categoryId) notes.push('分类不同');
  }
  if (x && y && Math.abs(Date.parse(x.createdAt) - Date.parse(y.createdAt)) <= 300000)
    notes.push('创建相隔不超过 5 分钟');
  return notes.join(' · ') || '仅名称相同，请谨慎核对';
}
export function preview(view: Inspection, keep: Source, removed: Source[], tidy: boolean) {
  return {
    revision: view.snapshot.revision,
    today: view.today,
    epoch: view.epoch,
    keep: keep.key,
    remove: removed.map((s) => s.key),
    tidy,
    expectedRules: removed.filter((s) => s.active).map((s) => s.key),
    expectedTasks: [
      ...removed.flatMap((s) => s.pending),
      ...(tidy ? keep.pending.filter((id) => id !== keep.current) : []),
    ],
  };
}
