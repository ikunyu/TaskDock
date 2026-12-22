<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from 'vue';
import ReminderEditor from './ReminderEditor.vue';
import { reminderForm, applyReminder } from '../domain/reminders';
import { shiftDate } from '../domain/weeks';
import RepeatEditor from './RepeatEditor.vue';
import { emptySchedule } from '../schedule-types';
import type { Task, TaskDraft } from '../task-types';
import {
  blankDraft,
  taskDraft,
  validateDraft,
  validateCreationDates,
  toLocalDateTime,
  toUtcDateTime,
  formatInstant,
} from '../domain/tasks';
import { useTasksStore } from '../stores/tasks';
import { toAppError } from '../services/errors';
import DialogFrame from './DialogFrame.vue';
import ConfirmDialog from './ConfirmDialog.vue';
import DeleteTaskDialog from './DeleteTaskDialog.vue';
import AppButton from './AppButton.vue';
import DateField from './DateField.vue';
const props = defineProps<{
  task: Task | null;
  plannedDate?: string | null;
  wishlist?: boolean;
  bare?: boolean;
  header?: boolean;
}>();
const emit = defineEmits<{ close: []; saved: [id: string]; deleted: [] }>();
const store = useTasksStore();
const activeReminders = computed(() =>
  store.reminders.filter((r) => r.taskId === props.task?.id && r.state === 'notified'),
);
async function snooze(id: string, minutes: number) {
  try {
    await store.reminderAction(id, minutes);
    error.value = '';
  } catch (e) {
    error.value = toAppError(e).message;
  }
}
const draft = reactive<TaskDraft>(
  props.task
    ? taskDraft(props.task)
    : blankDraft(
        props.wishlist
          ? null
          : props.plannedDate && props.plannedDate >= store.today
            ? props.plannedDate
            : store.today,
      ),
);
const minimumDate = computed(() => (props.task ? '0001-01-01' : store.today));
const wishlist = ref(props.task ? props.task.plannedDate === null : !!props.wishlist);
// A repeating task has no deadline field of its own: its single date is the first
// start of the cycle, chosen inside the repeat section when the task is created.
const repeating = computed(() => !!draft.schedule?.recurrence);
const legacyScheduling = computed(
  () =>
    !!props.task &&
    (!!props.task.dueDate ||
      !!props.task.dueAt ||
      !!props.task.schedule?.config.at ||
      !!props.task.schedule?.config.atDeadline ||
      !!props.task.schedule?.config.reminderRepeat ||
      !!props.task.schedule?.config.beforeMinutes.length ||
      !!props.task.schedule?.config.recurrence),
);
const baseVersion = ref(props.task?.version ?? 0);
function deadlineFields(value: TaskDraft, creating = false) {
  const local = toLocalDateTime(value.dueAt);
  return {
    date: local ? local.slice(0, 10) : (value.dueDate ?? value.plannedDate ?? ''),
    time: local,
    kind: (value.dueAt
      ? 'time'
      : value.dueDate ||
          (value.plannedDate &&
            (creating || value.schedule?.atDeadline || value.schedule?.beforeMinutes.length))
        ? 'date'
        : 'none') as 'none' | 'date' | 'time',
  };
}
let savedDeadline = deadlineFields(draft, !props.task);
const deadlineDate = ref(savedDeadline.date),
  dueTime = ref(savedDeadline.time),
  dueKind = ref(savedDeadline.kind);
const reminder = ref(reminderForm(draft.schedule));
const reminderDeadline = computed(() => {
  if (!deadlineDate.value) return '';
  if (!repeating.value && dueKind.value === 'time') return dueTime.value;
  if (repeating.value && draft.dueAt && savedDeadline.date === deadlineDate.value)
    return toLocalDateTime(draft.dueAt);
  return deadlineDate.value + 'T23:59';
});
watch(
  [dueKind, repeating, deadlineDate],
  () => {
    reminder.value.canUseDeadline =
      !!deadlineDate.value && (repeating.value || dueKind.value !== 'none');
  },
  { immediate: true, flush: 'sync' },
);
let anchorDay = deadlineDate.value;
watch(
  deadlineDate,
  (day) => {
    if (!day) return;
    const r = reminder.value;
    if (anchorDay && r.time && r.explicit && r.enabled) {
      const days = (Date.parse(day) - Date.parse(anchorDay)) / 86400000;
      r.time = shiftDate(r.time.slice(0, 10), days) + r.time.slice(10);
    }
    anchorDay = day;
  },
  { flush: 'sync' },
);
function setDeadlineDate(value: string | null) {
  deadlineDate.value = value ?? '';
  if (dueTime.value || dueKind.value === 'time')
    dueTime.value = value ? value + 'T' + (dueTime.value.slice(11) || '23:59') : '';
}
function setDueKind(event: Event) {
  dueKind.value = (event.target as HTMLSelectElement).value as typeof dueKind.value;
  if (dueKind.value === 'time' && !dueTime.value && deadlineDate.value)
    dueTime.value = `${deadlineDate.value}T23:59`;
  if (dueKind.value === 'none' && draft.schedule) {
    draft.schedule = { ...draft.schedule, atDeadline: false, beforeMinutes: [] };
  }
}
function syncExactDate(event: Event) {
  const value = (event.target as HTMLInputElement).value;
  if (value) deadlineDate.value = value.slice(0, 10);
}
const error = ref(''),
  deleteError = ref(''),
  discard = ref(false),
  removing = ref(false);
function formState() {
  return JSON.stringify({
    draft,
    reminder: reminder.value,
    date: deadlineDate.value,
    time: dueTime.value,
    kind: dueKind.value,
  });
}
const baseline = ref(formState());
const dirty = computed(() => formState() !== baseline.value);
defineExpose({ dirty });
const notesOpen = ref(!!draft.description);
watch(error, async (message) => {
  if (!message) return;
  await nextTick();
  document.querySelector('.task-form > .form-error')?.scrollIntoView({ block: 'nearest' });
});
const stepsOpen = ref(!!draft.subtasks.length);
const steps = ref<HTMLElement>();
async function addStep() {
  if (store.busy || draft.subtasks.length >= 200) return;
  stepsOpen.value = true;
  draft.subtasks.push({ id: null, title: '', completed: false });
  await nextTick();
  steps.value
    ?.querySelector<HTMLInputElement>('.subtask-edit-row:last-child input:not([type=checkbox])')
    ?.focus();
}
const stale = computed(() => !!props.task && props.task.version !== baseVersion.value);
const previewProgress = computed(
  () => `${draft.subtasks.filter((item) => item.completed).length}/${draft.subtasks.length}`,
);
function close() {
  if (dirty.value) discard.value = true;
  else emit('close');
}
function move(index: number, direction: number) {
  const other = index + direction;
  if (other < 0 || other >= draft.subtasks.length) return;
  const item = draft.subtasks.splice(index, 1)[0];
  if (item) draft.subtasks.splice(other, 0, item);
}
async function reload() {
  await store.refresh();
  const latest = store.tasks.find((item) => item.id === props.task?.id);
  if (!latest || latest.deletedAt) {
    error.value = '此任务已被删除，当前草稿保留，请关闭窗口返回任务列表。';
    return;
  }
  Object.assign(draft, taskDraft(latest));
  wishlist.value = latest.plannedDate === null;
  baseVersion.value = latest.version;
  savedDeadline = deadlineFields(draft);
  deadlineDate.value = savedDeadline.date;
  dueTime.value = savedDeadline.time;
  dueKind.value = savedDeadline.kind;
  reminder.value = reminderForm(draft.schedule);
  reminder.value.canUseDeadline =
    !!deadlineDate.value && (repeating.value || dueKind.value !== 'none');
  anchorDay = deadlineDate.value;
  baseline.value = formState();
  notesOpen.value = !!draft.description;
  stepsOpen.value = !!draft.subtasks.length;
  error.value = '';
}
function saveShortcut(event: KeyboardEvent) {
  if (event.isComposing || event.repeat || discard.value || removing.value) return;
  (event.currentTarget as HTMLFormElement).requestSubmit();
}
async function save() {
  if (store.busy || stale.value || discard.value || removing.value) return;
  error.value = '';
  store.tick();
  try {
    if ((!wishlist.value || dueKind.value !== 'none') && !deadlineDate.value) {
      error.value = repeating.value ? '请选择第一次开始日期。' : '请选择截止日期。';
      return;
    }
    if (dueKind.value === 'time' && !dueTime.value) {
      error.value = '请选择截止时间。';
      return;
    }
    const unchanged =
      !!props.task &&
      deadlineDate.value === savedDeadline.date &&
      dueTime.value === savedDeadline.time &&
      dueKind.value === savedDeadline.kind;
    const exactTime =
      dueKind.value === 'time'
        ? draft.dueAt && dueTime.value === toLocalDateTime(draft.dueAt)
          ? draft.dueAt
          : toUtcDateTime(dueTime.value)
        : null;
    const value: TaskDraft = {
      ...draft,
      schedule: applyReminder(reminder.value, draft.schedule),
      // Preserve legacy independent date fields unless the user edits the date,
      // deadline mode or exact time. Date/time inputs share the same local day.
      plannedDate: wishlist.value
        ? null
        : unchanged
          ? draft.plannedDate
          : deadlineDate.value || null,
      categoryId: draft.categoryId || null,
      dueDate: repeating.value
        ? unchanged
          ? draft.dueDate
          : null
        : unchanged
          ? draft.dueDate
          : dueKind.value === 'date'
            ? deadlineDate.value || null
            : null,
      dueAt: unchanged ? draft.dueAt : repeating.value ? null : exactTime,
      subtasks: draft.subtasks.map((item) => ({ ...item })),
    };
    const reminderAt = value.schedule?.at;
    if (reminderAt && reminderAt !== draft.schedule?.at && Date.parse(reminderAt) < Date.now()) {
      error.value = '首次提醒时间已过，请选择以后的时间。';
      return;
    }
    if (value.schedule && reminderDeadline.value) {
      const deadline = Date.parse(reminderDeadline.value);
      const previous = props.task?.schedule?.config;
      const moved = !unchanged;
      const invalidOffset = value.schedule.beforeMinutes.some(
        (minutes) =>
          (moved || !previous?.beforeMinutes.includes(minutes)) &&
          deadline - minutes * 60000 <= Date.now(),
      );
      if (
        invalidOffset ||
        (value.schedule.atDeadline && (moved || !previous?.atDeadline) && deadline <= Date.now())
      ) {
        error.value = '所选提醒时间已过，请调整截止时间或提前量。';
        return;
      }
    }
    const invalid = validateDraft(value) || (!props.task ? validateCreationDates(value) : null);
    if (invalid) {
      error.value = invalid;
      return;
    }
    const result = props.task
      ? await store.update(props.task.id, baseVersion.value, value)
      : await store.create(value);
    if (result.taskId) emit('saved', result.taskId);
  } catch (value) {
    error.value = value instanceof Error ? value.message : toAppError(value).message;
  }
}
async function remove() {
  if (!props.task || store.busy) return;
  deleteError.value = '';
  try {
    await store.purge({ ...props.task, version: baseVersion.value });
    emit('deleted');
  } catch (value) {
    deleteError.value = toAppError(value).message;
  }
}
</script>
<template>
  <DialogFrame
    :title="wishlist ? (task ? '心愿详情' : '添加心愿') : task ? '任务详情' : '新建任务'"
    drawer
    :bare="bare"
    :header="header"
    :busy="store.busy"
    @close="close"
  >
    <form class="task-form" @submit.prevent="save" @keydown.ctrl.enter.prevent="saveShortcut">
      <div class="tool-heading">
        <h2>{{ wishlist ? (task ? '编辑心愿' : '新建心愿') : task ? '编辑任务' : '新建任务' }}</h2>
        <small v-if="dirty">未保存</small>
      </div>
      <p v-if="task" class="muted small">
        {{
          task.status === 'completed'
            ? `${wishlist ? '已划掉' : '已完成'} · ${formatInstant(task.completedAt)}`
            : wishlist
              ? '等待实现'
              : '进行中'
        }}
      </p>
      <div v-if="stale" class="note-card">
        其他窗口已修改此任务，当前草稿已保留。<AppButton
          variant="ghost"
          :disabled="store.busy"
          @click="reload"
          >放弃草稿并重新载入</AppButton
        >
      </div>
      <label class="edit-title"
        >{{ wishlist ? '心愿' : '任务标题'
        }}<input
          v-model="draft.title"
          class="editor-title-input"
          required
          maxlength="500"
          :disabled="store.busy"
          :placeholder="wishlist ? '比如：买一台电脑' : '想完成什么？'"
      /></label>
      <div v-if="!wishlist || legacyScheduling" class="edit-schedule">
        <DateField
          v-if="!wishlist && (!repeating || task)"
          :model-value="deadlineDate"
          @update:model-value="setDeadlineDate"
          :label="repeating ? '本次日期' : '截止日期'"
          :min="minimumDate"
          required
          :disabled="store.busy"
        />
        <template v-if="(!wishlist || legacyScheduling) && !repeating">
          <DateField
            v-if="wishlist && (dueKind !== 'none' || draft.dueAt || draft.dueDate)"
            :model-value="deadlineDate"
            @update:model-value="setDeadlineDate"
            label="截止日期（旧记录）"
            :min="minimumDate"
            :disabled="store.busy"
          />
          <label
            >截止方式<select :value="dueKind" :disabled="store.busy" @change="setDueKind">
              <option value="none">无截止</option>
              <option value="date">仅日期</option>
              <option value="time">精确时间</option>
            </select></label
          >
          <label v-if="dueKind === 'time'"
            >截止时间<input
              v-model="dueTime"
              type="datetime-local"
              required
              :min="`${minimumDate}T00:00`"
              max="9999-12-31T23:59"
              :disabled="store.busy"
              @input="syncExactDate"
          /></label>
        </template>
        <RepeatEditor
          v-if="!wishlist"
          :minimum-date="minimumDate"
          :model-value="draft.schedule ?? emptySchedule()"
          :busy="store.busy"
          :start-date="deadlineDate"
          :start-visible="!task"
          :following-date-changed="
            !!task?.schedule?.seriesId &&
            draft.repeatScope === 'following' &&
            deadlineDate !== savedDeadline.date &&
            deadlineDate !== task.plannedDate
          "
          @update:model-value="draft.schedule = $event"
          @update:start-date="setDeadlineDate"
        />
      </div>
      <div class="form-grid edit-meta">
        <label
          >优先级<select v-model="draft.priority" :disabled="store.busy">
            <option value="none">无优先级</option>
            <option value="low">低</option>
            <option value="medium">中</option>
            <option value="high">高</option>
          </select></label
        >
        <label
          >分类<select v-model="draft.categoryId" :disabled="store.busy">
            <option :value="null">无分类</option>
            <option v-for="category in store.categories" :key="category.id" :value="category.id">
              {{ category.name }}
            </option>
          </select></label
        >
      </div>
      <template v-if="!wishlist || legacyScheduling">
        <ReminderEditor
          v-model="reminder"
          :busy="store.busy"
          :minimum="minimumDate"
          :deadline="reminderDeadline"
          :recurring="repeating"
        />
        <div v-for="reminder in activeReminders" :key="reminder.id" class="note-card">
          <p>到期提醒 · {{ formatInstant(reminder.scheduledAt) }}</p>
          <div class="schedule-options">
            <AppButton
              v-for="[m, label] in [
                [10, '10分钟'],
                [30, '30分钟'],
                [60, '1小时'],
              ] as const"
              :key="m"
              :disabled="store.busy"
              @click="snooze(reminder.id, m)"
              >稍后{{ label }}</AppButton
            >
          </div>
        </div>
        <label v-if="task?.schedule?.seriesId"
          >修改范围<select v-model="draft.repeatScope" :disabled="store.busy">
            <option value="once">仅此一次（后续规则不变）</option>
            <option value="following">此次及此后所有实例</option>
          </select></label
        >
        <p v-if="task?.schedule?.seriesId" class="muted small">
          修改后续规则会保留完成历史，重新安排此后未完成实例。选择“不重复”并保存此次及此后，可结束重复。
        </p>
      </template>
      <div class="editor-extras">
        <AppButton :aria-expanded="notesOpen" @click="notesOpen = !notesOpen">{{
          notesOpen ? '收起备注' : draft.description ? '查看备注' : '＋ 备注'
        }}</AppButton>
        <AppButton
          v-if="draft.subtasks.length"
          :aria-expanded="stepsOpen"
          @click="stepsOpen = !stepsOpen"
          >子任务 {{ previewProgress }}</AppButton
        >
        <AppButton :disabled="store.busy || draft.subtasks.length >= 200" @click="addStep"
          >＋ 子任务</AppButton
        >
      </div>
      <label v-show="notesOpen"
        >备注<textarea
          v-model="draft.description"
          rows="3"
          maxlength="20000"
          :disabled="store.busy"
          placeholder="补充说明、步骤或想法…"
        />
      </label>

      <div
        ref="steps"
        v-show="stepsOpen && draft.subtasks.length"
        class="subtask-editor"
        @invalid.capture="stepsOpen = true"
      >
        <div
          v-for="(item, index) in draft.subtasks"
          :key="item.id ?? `draft-${index}`"
          class="subtask-edit-row"
        >
          <input
            v-model="item.completed"
            type="checkbox"
            :disabled="store.busy"
            :aria-label="`子任务完成：${index + 1}`"
          /><input
            v-model="item.title"
            maxlength="500"
            required
            :disabled="store.busy"
            :aria-label="`子任务标题：${index + 1}`"
            placeholder="输入子任务…"
          /><button
            type="button"
            :disabled="store.busy || index === 0"
            :aria-label="`上移子任务：${index + 1}`"
            @click="move(index, -1)"
          >
            ↑</button
          ><button
            type="button"
            :disabled="store.busy || index === draft.subtasks.length - 1"
            :aria-label="`下移子任务：${index + 1}`"
            @click="move(index, 1)"
          >
            ↓</button
          ><button
            type="button"
            :disabled="store.busy"
            :aria-label="`删除子任务：${index + 1}`"
            @click="draft.subtasks.splice(index, 1)"
          >
            ×
          </button>
        </div>
      </div>
      <p v-if="error" class="form-error" role="alert">
        {{ error
        }}<AppButton v-if="task && !stale" variant="ghost" :disabled="store.busy" @click="reload"
          >放弃草稿并重新载入</AppButton
        >
      </p>
      <div class="dialog-actions">
        <AppButton
          v-if="task"
          variant="danger"
          :disabled="store.busy"
          @click="
            deleteError = '';
            removing = true;
          "
          >{{ wishlist ? '删除心愿' : '删除任务' }}</AppButton
        ><AppButton :disabled="store.busy" @click="close">取消</AppButton
        ><AppButton
          type="submit"
          title="Ctrl + Enter 保存"
          variant="primary"
          :disabled="store.busy || stale"
          >{{ store.busy ? '正在保存…' : wishlist ? '保存心愿' : '保存任务' }}</AppButton
        >
      </div>
    </form>
  </DialogFrame>
  <ConfirmDialog
    v-if="discard"
    title="放弃修改"
    message="关闭后将放弃这次修改，已保存内容不受影响。"
    confirm-label="放弃修改"
    @cancel="discard = false"
    @confirm="emit('close')"
  />
  <DeleteTaskDialog
    v-if="removing && task"
    :task="task"
    :unsaved="dirty"
    :error="deleteError"
    :busy="store.busy"
    @cancel="removing = false"
    @confirm="remove"
  />
</template>
