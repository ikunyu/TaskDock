import { emptySchedule, type ScheduleConfig, type ReminderRepeat } from '../schedule-types';
import { toLocalDateTime, toUtcDateTime } from './tasks';
export function reminderForm(config?: ScheduleConfig | null) {
  return {
    enabled: !!(config?.at || config?.atDeadline || config?.beforeMinutes.length),
    explicit: !!config?.at,
    time: toLocalDateTime(config?.at ?? null),
    periodic: !!config?.reminderRepeat,
    interval: config?.reminderRepeat?.interval ?? 1,
    unit: config?.reminderRepeat?.unit ?? ('days' as ReminderRepeat['unit']),
    atDeadline: config?.atDeadline ?? false,
    before: [...(config?.beforeMinutes ?? [])],
    canUseDeadline: true,
  };
}
export type ReminderForm = ReturnType<typeof reminderForm>;
export function applyReminder(form: ReminderForm, config?: ScheduleConfig | null) {
  if (!form.enabled) return config ? { ...emptySchedule(), recurrence: config.recurrence } : config;
  if (form.explicit && !form.time) throw new Error('请选择首次提醒时间。');
  const at = form.explicit
    ? config?.at && form.time === toLocalDateTime(config.at)
      ? config.at
      : toUtcDateTime(form.time)
    : null;
  const beforeMinutes = form.canUseDeadline ? form.before : [];
  const atDeadline = form.canUseDeadline && form.atDeadline;
  if (!at && !beforeMinutes.length && !atDeadline) throw new Error('请选择提醒时间，或关闭提醒。');
  return {
    ...(config ?? emptySchedule()),
    at,
    atDeadline,
    beforeMinutes,
    reminderRepeat: at && form.periodic ? { interval: form.interval, unit: form.unit } : null,
  };
}
