<script setup lang="ts">
import { ref } from 'vue';
import { bridge, nativeMode } from '../services/bridge';
import { invoke } from '@tauri-apps/api/core';
import { computed, shallowRef } from 'vue';
import type { Inspection } from '../domain/repair';
import RepairGroup from './RepairGroup.vue';
const emit = defineEmits<{ busy: [boolean] }>();
const view = shallowRef<Inspection>();
const tasks = computed(() => new Map(view.value?.snapshot.tasks.map((t) => [t.id, t])));
const success = ref('');
function finished(file: string) {
  success.value = '已修复。安全备份 ' + file + ' 可在「数据管理」恢复，恢复会替换全部数据。';
  void run();
}
import { useAppStore } from '../stores/app';
import { inspectTasks, type Finding } from '../domain/self-check';
import AppButton from './AppButton.vue';

defineProps<{ disabled: boolean }>();
const app = useAppStore();
const busy = ref(false);
const findings = ref<Finding[]>([]);
const checks = ref<string[]>([]);
const report = ref('');
const notice = ref('');
const output = ref<HTMLTextAreaElement>();

async function run() {
  if (busy.value) return;
  busy.value = true;
  view.value = undefined;
  notice.value = report.value = '';
  findings.value = [];
  checks.value = [];
  try {
    const [snapshot, desktop] = await Promise.allSettled([
      invoke<Inspection>('inspect_recurrences'),
      bridge.desktopStatus(),
    ]);
    const lines: string[] = [];
    if (snapshot.status === 'fulfilled') {
      view.value = snapshot.value;
      const result = inspectTasks(snapshot.value.snapshot.tasks);
      lines.push('含未来待办和生效规则，共 ' + snapshot.value.groups.length + ' 组可核对。');
      findings.value = result.findings;
      lines.push(
        `任务读取正常 · 今日显示 ${result.count} 条待办`,
        `已开始且有待办的重复系列 ${result.series} 个 · 周期信息缺失 ${result.missing} 条`,
        result.findings.length
          ? `发现 ${result.findings.length} 组需要核对的记录`
          : '未发现同系列多期待办或今日同名待办',
      );
    } else lines.push('任务读取失败，无法检查重复任务。请重启应用后重试。');
    if (desktop.status === 'fulfilled') {
      const d = desktop.value;
      lines.push(
        `桌面服务${d.ready ? '已就绪' : '未就绪'} · 快捷键${d.effectiveShortcut ? '已注册' : '未注册'}`,
        `启动项${d.autostartEnabled === null ? '无法读取' : d.autostartEnabled ? '已开启' : '已关闭'} · 系统提示 ${d.warnings.length} 条${d.warnings.length ? '，请查看「关于」' : ''}`,
      );
    } else lines.push('桌面服务状态读取失败，请查看「关于」。');
    checks.value = lines;
    report.value = [
      `TaskDock ${app.appVersion} · Schema ${app.schemaVersion} · ${new Date().toLocaleString('zh-CN')}`,
      ...lines,
      ...findings.value.map((f, i) => `第 ${i + 1} 组 · ${f.summary}`),
    ].join('\n');
  } catch {
    notice.value = '自检未完成，请重新检查。';
  } finally {
    busy.value = false;
  }
}
async function copyReport() {
  try {
    await navigator.clipboard.writeText(report.value);
    notice.value = '已复制脱敏报告。';
  } catch {
    output.value?.select();
    notice.value = '报告已选中，请按 Ctrl+C 复制。';
  }
}
</script>
<template>
  <div class="pref-block">
    <h3>自检与修复</h3>
    <p class="muted small">
      检查同名待办、未来副本、重复规则和桌面服务。自检只读取本机数据，确认修复前不会修改任务。
    </p>
    <AppButton
      variant="primary"
      :disabled="disabled || busy || !nativeMode"
      @click="
        success = '';
        run();
      "
      >{{ busy ? '检查中…' : report ? '重新检查' : '开始自检' }}</AppButton
    >
    <div v-if="checks.length" class="check-lines" role="status">
      <p v-for="line in checks" :key="line">{{ line }}</p>
    </div>
    <p v-if="notice" role="status" class="small">{{ notice }}</p>
  </div>
  <p v-if="success" role="status" style="overflow-wrap: anywhere">{{ success }}</p>
  <template v-if="view">
    <RepairGroup
      v-for="group in view.groups"
      :key="view.epoch + '-' + view.snapshot.revision + group[0]!.key"
      :view="view"
      :group="group"
      :tasks="tasks"
      :disabled="disabled || busy"
      @busy="emit('busy', $event)"
      @done="finished"
    />
  </template>
  <div v-if="report" class="pref-block">
    <h3>脱敏报告</h3>
    <p class="muted small">
      可复制下方内容发给维护者。报告不含任务名称、备注、记录 ID 或本机路径。
    </p>
    <textarea ref="output" readonly rows="5" aria-label="脱敏自检报告" :value="report" />
    <AppButton @click="copyReport">复制脱敏报告</AppButton>
  </div>
  <div v-for="(item, i) in findings" :key="i" class="pref-block check-item">
    <small class="muted">第 {{ i + 1 }} 组 · 名称仅本机显示</small>
    <h3>{{ item.localTitle }}</h3>
    <p>{{ item.summary }}</p>
    <p class="muted small">{{ item.advice }}</p>
  </div>
</template>
<style scoped>
.check-lines,
.check-item {
  font-size: 13px;
  line-height: 1.65;
  overflow-wrap: anywhere;
  min-width: 0;
}
textarea {
  width: 100%;
  min-width: 0;
  padding: 10px;
  resize: vertical;
  font-family: inherit;
  font-size: 12px;
  line-height: 1.65;
  scrollbar-width: thin;
}
</style>
