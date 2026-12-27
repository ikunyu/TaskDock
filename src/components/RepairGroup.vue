<script setup lang="ts">
import { computed, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { compare, clock, ruleText, preview, type Inspection, type Source } from '../domain/repair';
import type { Task } from '../task-types';
import { toAppError } from '../services/errors';
import AppButton from './AppButton.vue';
import ConfirmDialog from './ConfirmDialog.vue';
const props = defineProps<{
  view: Inspection;
  group: Source[];
  tasks: Map<string, Task>;
  disabled: boolean;
}>();
const emit = defineEmits<{ busy: [boolean]; done: [string] }>();
const rows = computed(() =>
  [...props.group].sort(
    (a, b) =>
      Number(b.continues) - Number(a.continues) ||
      Number(a.start > props.view.today) - Number(b.start > props.view.today) ||
      (a.start > props.view.today
        ? a.start.localeCompare(b.start)
        : b.start.localeCompare(a.start)),
  ),
);
const index = ref(0),
  selected = ref<string[]>([]),
  tidy = ref(false),
  confirming = ref(false),
  saving = ref(false),
  error = ref('');
const keep = computed(() => rows.value[index.value]!);
const removed = computed(() => rows.value.filter((s) => selected.value.includes(s.key)));
const plan = computed(() => preview(props.view, keep.value, removed.value, tidy.value));
const affected = computed(() => new Set(plan.value.expectedTasks));
const dates = computed(() =>
  [...new Set(rows.value.map((s) => Date.parse(s.start)))].sort((a, b) => a - b),
);
const cadence = computed(() => {
  const d = dates.value;
  if (d.length < 3) return 0;
  const gap = d[1]! - d[0]!;
  return d.every((v, i) => v === d[0]! + i * gap) ? gap / 86400000 : 0;
});
function choose(i: number) {
  index.value = i;
  selected.value = [];
  tidy.value = false;
}
function label(id: string) {
  const t = props.tasks.get(id)!;
  return [
    t.plannedDate,
    clock(t.schedule?.config.at),
    t.title,
    t.description,
    t.subtasks.map((c) => c.title).join('、'),
    new Date(t.createdAt).toLocaleString('zh-CN') + ' 创建',
  ]
    .filter(Boolean)
    .join(' · ');
}
const summary = computed(
  () =>
    '保留第 ' +
    (index.value + 1) +
    ' 项' +
    (keep.value.continues ? '的重复规则' : '') +
    '。停用 ' +
    plan.value.expectedRules.length +
    ' 条规则，移除 ' +
    affected.value.size +
    ' 条待办并取消对应提醒。已完成记录和未选择的项目不变。',
);
async function save() {
  if (saving.value || props.disabled) return;
  saving.value = true;
  emit('busy', true);
  try {
    const file = await invoke<string>('repair_recurrences', {
      request: { ...plan.value, confirmed: true },
    });
    confirming.value = false;
    emit('done', file);
  } catch (e) {
    error.value = toAppError(e).message + ' 请取消后重新检查。';
  } finally {
    saving.value = false;
    emit('busy', false);
  }
}
</script>
<template>
  <details class="pref-block repair">
    <summary>
      {{ group[0]!.title }} · {{ group.length }} 项，{{
        group.reduce((n, s) => n + s.pending.length, 0)
      }}
      条待办
    </summary>
    <p v-if="cadence">开始日期每隔 {{ cadence }} 天出现一次</p>
    <p>先选要保留的项目，再勾选确认多余的记录。同名可能是独立任务，未勾选的项目不会变化。</p>
    <section v-for="(s, i) in rows" :key="s.key">
      <label
        ><input
          type="radio"
          :checked="index === i"
          :disabled="disabled"
          @change="choose(i)"
        />保留第 {{ i + 1 }} 项 · {{ s.start }} · {{ ruleText(s) }}
        {{ s.rule ? (s.continues ? '（生效中）' : '（无后续周期）') : '' }}</label
      >
      <p v-if="i !== index" class="muted">与保留项对比 · {{ compare(keep, s, tasks) }}</p>
      <p v-if="!s.pending.length">
        暂无待办 · {{ s.template?.description }} {{ clock(s.template?.schedule?.at) }}
      </p>
      <div class="records">
        <p v-for="id in s.pending" :key="id">
          <strong v-if="affected.has(id)">将移除 · </strong
          ><strong v-else-if="i === index && s.current === id">保留 · </strong>{{ label(id) }}
        </p>
      </div>
      <p v-if="s.missingDate">周期日期缺失，请手动核对本项，已禁止清理。</p>
      <label v-else-if="i !== index"
        ><input
          v-model="selected"
          type="checkbox"
          :value="s.key"
          :disabled="disabled || (s.continues && !keep.continues)"
        />{{ s.active ? '停用此规则' : ''
        }}{{ s.pending.length ? ' 移除 ' + s.pending.length + ' 条待办' : ''
        }}{{ s.continues && !keep.continues ? '（需保留另一条生效规则）' : '' }}</label
      >
      <label v-else-if="(s.continues || s.current) && s.pending.some((id) => id !== s.current)"
        ><input
          v-model="tidy"
          type="checkbox"
          :disabled="disabled"
        />移除本项的旧期待办和提前生成的副本{{ s.continues ? '，后续按期生成' : '' }}</label
      >
    </section>
    <template v-if="affected.size || plan.expectedRules.length">
      <p>{{ summary }}</p>
      <AppButton
        :disabled="disabled"
        @click="
          error = '';
          confirming = true;
        "
        >核对修复方案</AppButton
      >
    </template>
    <ConfirmDialog
      v-if="confirming"
      danger
      title="确认修复"
      :message="'「' + keep.title + '」' + summary + ' 修复前会自动创建安全备份。'"
      confirm-label="备份并修复"
      :error="error"
      :busy="saving"
      @cancel="confirming = false"
      @confirm="save"
    />
  </details>
</template>
<style scoped>
.repair {
  font-size: 13px;
  line-height: 1.65;
  overflow-wrap: anywhere;
  min-width: 0;
}
summary,
label {
  cursor: pointer;
  font-weight: 600;
}
section {
  padding: 10px 0;
  border-top: 1px solid var(--tool-edge);
}
.records {
  max-height: 170px;
  overflow: auto;
}
p {
  margin: 5px 0;
}
input {
  width: 16px;
  height: 16px;
  vertical-align: middle;
  margin-right: 7px;
  accent-color: var(--glass-accent);
}
strong {
  color: var(--glass-accent);
}
</style>
