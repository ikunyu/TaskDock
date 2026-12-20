<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { ScheduleConfig, Recurrence } from '../schedule-types';
import DateField from './DateField.vue';
const props = withDefaults(
  defineProps<{
    modelValue: ScheduleConfig;
    busy?: boolean;
    minimumDate?: string;
    startDate?: string | null;
    startVisible?: boolean;
    followingDateChanged?: boolean;
  }>(),
  { minimumDate: '0001-01-01', startDate: null, startVisible: false },
);
const emit = defineEmits<{
  'update:modelValue': [value: ScheduleConfig];
  'update:startDate': [value: string | null];
}>();
function update(patch: Partial<ScheduleConfig>) {
  emit('update:modelValue', { ...props.modelValue, ...patch });
}
const frequency = computed(() => props.modelValue.recurrence?.frequency ?? 'none');
const intervalLabel = computed(() =>
  frequency.value === 'weekly' ? '周' : frequency.value === 'monthly' ? '月' : '天',
);
const WEEK = ['一', '二', '三', '四', '五', '六', '日'];
function weekdayOf(value: string) {
  return (new Date(`${value}T00:00:00`).getDay() + 6) % 7;
}
function defaultRule(from: string | null | undefined) {
  const day = from ? new Date(`${from}T00:00:00`) : new Date();
  return {
    weekdays: [(day.getDay() + 6) % 7],
    monthDay: day.getDate(),
  };
}
function setFrequency(event: Event) {
  const value = (event.target as HTMLSelectElement).value;
  const rule = defaultRule(props.startDate);
  update({
    recurrence:
      value === 'none'
        ? null
        : {
            frequency: value as Recurrence['frequency'],
            interval: 1,
            weekdays: rule.weekdays,
            monthDay: rule.monthDay,
            until: null,
          },
  });
}
function repeat(patch: Partial<Recurrence>) {
  if (props.modelValue.recurrence)
    update({ recurrence: { ...props.modelValue.recurrence, ...patch } });
}
// 第一次开始决定第一份落在哪天，也决定"每周几 / 每月几号"，不再单独问一遍；
// 只有旧数据里已经写过别的日子（多天或别的号数）时才不覆盖，并在说明里显示出来。
const derived = ref<{ weekday: number; monthDay: number } | null>(null);
watch(
  () => [props.startDate, props.modelValue.recurrence?.frequency] as const,
  ([start, current]) => {
    const recurrence = props.modelValue.recurrence;
    if (!start || !recurrence || !props.startVisible) return;
    const weekday = weekdayOf(start);
    const monthDay = Number(start.slice(8, 10));
    const untouched =
      derived.value === null ||
      (current === 'weekly'
        ? recurrence.weekdays.length === 1 && recurrence.weekdays[0] === derived.value.weekday
        : recurrence.monthDay === derived.value.monthDay);
    derived.value = { weekday, monthDay };
    if (!untouched) return;
    if (
      current === 'weekly' &&
      (recurrence.weekdays.length !== 1 || recurrence.weekdays[0] !== weekday)
    )
      repeat({ weekdays: [weekday] });
    if (current === 'monthly' && recurrence.monthDay !== monthDay) repeat({ monthDay });
  },
  { immediate: true },
);
const summary = computed(() => {
  const recurrence = props.modelValue.recurrence;
  if (!recurrence) return '';
  const n = recurrence.interval;
  const start = props.followingDateChanged ? props.startDate : null;
  if (recurrence.frequency === 'daily') return `每 ${n} 天一次`;
  if (recurrence.frequency === 'interval') return `每 ${n} 天一次`;
  if (recurrence.frequency === 'weekly') {
    const weekdays =
      start && recurrence.weekdays.length === 1 ? [weekdayOf(start)] : recurrence.weekdays;
    const days = weekdays.length
      ? weekdays.map((d) => `周${WEEK[d] ?? '一'}`).join('、')
      : '同一天';
    return `每 ${n} 周在${days}一次`;
  }
  const monthDay = start ? Number(start.slice(8, 10)) : (recurrence.monthDay ?? 1);
  return `每 ${n} 个月在 ${monthDay} 号一次`;
});
</script>
<template>
  <div class="repeat-editor" :class="{ active: !!modelValue.recurrence }">
    <label class="repeat-toggle"
      >重复<select :value="frequency" :disabled="busy" @change="setFrequency">
        <option value="none">不重复</option>
        <option value="daily">每天</option>
        <option value="weekly">每周</option>
        <option value="monthly">每月</option>
        <option value="interval">自定义天数</option>
      </select></label
    >
    <template v-if="modelValue.recurrence">
      <label
        >间隔（{{ intervalLabel }}）<input
          type="number"
          min="1"
          max="3650"
          :value="modelValue.recurrence.interval"
          :disabled="busy"
          required
          @input="repeat({ interval: Number(($event.target as HTMLInputElement).value) })"
      /></label>
      <DateField
        v-if="startVisible"
        label="第一次开始"
        :model-value="startDate ?? null"
        :min="minimumDate"
        :disabled="busy"
        required
        @update:model-value="emit('update:startDate', $event)"
      />
      <DateField
        label="结束日期（留空无限）"
        :model-value="modelValue.recurrence.until"
        :min="minimumDate"
        :disabled="busy"
        @update:model-value="repeat({ until: $event })"
      />
      <p class="muted small">
        {{
          summary
        }}。同一天只保留一份：勾完这一份，下个周期开始时再生成；没完成的会在下个周期开始时被替换。
      </p>
    </template>
  </div>
</template>
<style scoped>
.repeat-editor {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 12px;
}
.repeat-editor.active {
  padding: 12px;
  border-radius: var(--radius-md);
  background: var(--accent-soft);
}
.repeat-toggle select {
  min-width: 96px;
}
.repeat-editor .muted {
  flex-basis: 100%;
  margin: 0;
}
</style>
