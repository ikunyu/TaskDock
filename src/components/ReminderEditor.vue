<script setup lang="ts">
import type { ReminderForm } from '../domain/reminders';
const form = defineModel<ReminderForm>({ required: true });
defineProps<{ busy: boolean; deadline: string; minimum: string; recurring: boolean }>();
const offsets = [
  [10, '10 分钟'],
  [30, '30 分钟'],
  [60, '1 小时'],
  [1440, '1 天'],
] as const;
const presets = [
  [30, 'minutes', '半小时'],
  [1, 'hours', '1 小时'],
  [1, 'days', '1 天'],
] as const;
function toggle(enabled: boolean) {
  const value = form.value;
  value.enabled = enabled;
  if (enabled && !value.explicit && !value.atDeadline && !value.before.length) {
    if (value.canUseDeadline) value.atDeadline = true;
    else value.explicit = true;
  }
}
</script>
<template>
  <fieldset class="schedule-editor" :disabled="busy">
    <label class="schedule-check"
      ><input
        type="checkbox"
        :checked="form.enabled"
        @change="toggle(($event.target as HTMLInputElement).checked)"
      />提醒</label
    >
    <template v-if="form.enabled">
      <div class="schedule-options">
        <label class="schedule-check"
          ><input type="checkbox" v-model="form.explicit" />指定时间</label
        >
        <label v-if="form.canUseDeadline" class="schedule-check"
          ><input type="checkbox" v-model="form.atDeadline" />截止时</label
        >
      </div>
      <template v-if="form.explicit">
        <label
          >首次提醒<input
            type="datetime-local"
            required
            v-model="form.time"
            :min="minimum + 'T00:00'"
            :max="deadline || undefined"
        /></label>
        <label class="schedule-check"
          ><input type="checkbox" v-model="form.periodic" />定期提醒</label
        >
        <template v-if="form.periodic">
          <div class="schedule-options reminder-presets">
            <button
              v-for="[n, unit, label] in presets"
              type="button"
              :key="label"
              :aria-pressed="form.interval === n && form.unit === unit"
              @click="
                form.interval = n;
                form.unit = unit;
              "
            >
              每 {{ label }}
            </button>
          </div>
          <div class="form-grid">
            <label
              >每隔<input type="number" min="1" step="1" required v-model.number="form.interval"
            /></label>
            <label
              >单位<select v-model="form.unit">
                <option value="minutes">分钟</option>
                <option value="hours">小时</option>
                <option value="days">天</option>
              </select></label
            >
          </div>
          <small class="muted">完成或到达截止时间后停止。</small>
        </template>
      </template>
      <template v-if="form.canUseDeadline">
        <div class="schedule-options">
          <span class="small">截止前</span>
          <label v-for="[n, label] in offsets" :key="n" class="schedule-check">
            <input type="checkbox" v-model="form.before" :value="n" />{{ label }}
          </label>
        </div>
        <small v-if="deadline" class="muted">本次截止 {{ deadline.replace('T', ' ') }}</small>
      </template>
      <small v-if="recurring" class="muted"
        >后续任务按每期日期平移提醒，早于本期生成时间的提醒会在生成时补发。</small
      >
    </template>
  </fieldset>
</template>
