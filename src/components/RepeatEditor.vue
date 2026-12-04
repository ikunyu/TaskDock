<script setup lang="ts">
import { computed } from 'vue';
import type { ScheduleConfig, Recurrence } from '../schedule-types';
import DateField from './DateField.vue';
const props = withDefaults(
  defineProps<{
    modelValue: ScheduleConfig;
    busy?: boolean;
    minimumDate?: string;
    startDate?: string | null;
    startVisible?: boolean;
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
function setFrequency(event: Event) {
  const value = (event.target as HTMLSelectElement).value;
  update({
    recurrence:
      value === 'none'
        ? null
        : {
            frequency: value as Recurrence['frequency'],
            interval: 1,
            weekdays: [new Date().getDay() === 0 ? 6 : new Date().getDay() - 1],
            monthDay: new Date().getDate(),
            until: null,
          },
  });
}
function repeat(patch: Partial<Recurrence>) {
  if (props.modelValue.recurrence)
    update({ recurrence: { ...props.modelValue.recurrence, ...patch } });
}
function toggleDay(day: number) {
  const days = props.modelValue.recurrence?.weekdays ?? [];
  repeat({ weekdays: days.includes(day) ? days.filter((v) => v !== day) : [...days, day].sort() });
}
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
      <label v-if="frequency === 'monthly'"
        >每月几号<input
          type="number"
          min="1"
          max="31"
          :value="modelValue.recurrence.monthDay"
          :disabled="busy"
          required
          @input="repeat({ monthDay: Number(($event.target as HTMLInputElement).value) })"
      /></label>
      <div v-if="frequency === 'weekly'" class="repeat-days">
        <label v-for="(name, day) in ['一', '二', '三', '四', '五', '六', '日']" :key="day">
          <input
            type="checkbox"
            :checked="modelValue.recurrence.weekdays.includes(day)"
            :disabled="busy"
            @change="toggleDay(day)"
          /><span>{{ name }}</span>
        </label>
      </div>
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
        同一天只有一份：勾完这一份，下个周期开始时再生成；没完成的会在下个周期开始时被替换。所选月份没有该日期时取最后一天。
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
.repeat-days {
  display: flex;
  gap: 4px;
  padding-bottom: 6px;
}
.repeat-days label {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  border-radius: var(--radius-sm);
  border: 1px solid rgba(120, 120, 128, 0.24);
  font-size: 12px;
  cursor: pointer;
}
.repeat-days input {
  position: absolute;
  opacity: 0;
  width: 0;
  height: 0;
}
.repeat-days label:has(input:checked) {
  border-color: var(--accent);
  color: var(--accent);
}
.repeat-editor .muted {
  flex-basis: 100%;
  margin: 0;
}
</style>
