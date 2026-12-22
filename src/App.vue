<script setup lang="ts">
import { computed, onMounted, onUnmounted, watch, ref } from 'vue';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { useAppStore } from './stores/app';
import { nativeMode, windowLabel } from './services/bridge';
import WidgetWindow from './windows/WidgetWindow.vue';
import QuickEntryWindow from './windows/QuickEntryWindow.vue';
import EditorWindow from './windows/EditorWindow.vue';
import FoodWindow from './windows/FoodWindow.vue';
import SettingsWindow from './windows/SettingsWindow.vue';
import AppButton from './components/AppButton.vue';
import { useTasksStore } from './stores/tasks';
import { useUpdatesStore } from './stores/updates';

const store = useAppStore();
const tasks = useTasksStore();
const updates = useUpdatesStore();
watch(
  () => store.ready,
  (ready) => {
    if (ready) void tasks.initialize();
  },
  { immediate: true },
);
const label = windowLabel();
const toolWindow = nativeMode && label !== 'widget' ? getCurrentWindow() : null;
// Even with a low widget opacity, forms must remain readable over wallpaper.
const toolOpacity = computed(() => {
  const { frosted, widgetOpacity } = store.desktop;
  return (frosted ? 70 + Math.min(widgetOpacity, 55) * 0.2 : 80 + widgetOpacity * 0.2) + '%';
});
document.documentElement.dataset.window = label;
const restoredEpoch = ref(0),
  restoreNote = ref('');
let stopRestore: (() => void) | undefined,
  restoreDisposed = false;
if (nativeMode)
  void listen<{ safetyId: string; warnings: string[] }>('taskdock://database-restored', (event) => {
    restoreNote.value =
      '数据库已恢复，恢复前安全备份已保留。' + (event.payload.warnings?.join('；') || '');
    restoredEpoch.value++;
    tasks.dispose();
    void store.initialize();
  }).then((stop) => {
    if (restoreDisposed) stop();
    else stopRestore = stop;
  });
const media = window.matchMedia('(prefers-color-scheme: dark)');
const syncSystem = () => {
  store.systemDark = media.matches;
};
const refresh = () => {
  if (store.ready) void store.refresh();
  tasks.tick();
  if (tasks.ready) void tasks.refresh();
};
const uiError = () => store.fail(null);
watch(
  () => store.resolvedTheme,
  (theme) => {
    document.documentElement.dataset.theme = theme;
  },
  { immediate: true },
);
onMounted(() => {
  syncSystem();
  media.addEventListener('change', syncSystem);
  window.addEventListener('focus', refresh);
  window.addEventListener('taskdock-ui-error', uiError);
  void store.initialize();
  void updates.initialize(label === 'settings');
});
onUnmounted(() => {
  restoreDisposed = true;
  stopRestore?.();
  updates.dispose();
  store.dispose();
  tasks.dispose();
  media.removeEventListener('change', syncSystem);
  window.removeEventListener('focus', refresh);
  window.removeEventListener('taskdock-ui-error', uiError);
});
</script>

<template>
  <div class="application" :class="`window-${label}`" :style="{ '--tool-opacity': toolOpacity }">
    <div v-if="!nativeMode" class="preview-banner">浏览器预览 · 设置仅保存在内存中</div>
    <div v-if="toolWindow" class="tool-caption">
      <span @mousedown.left="toolWindow.startDragging()">TaskDock</span>
      <button type="button" aria-label="最小化" title="最小化" @click="toolWindow.minimize()">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 8h12" /></svg>
      </button>
      <button type="button" aria-label="关闭" title="关闭" @click="toolWindow.close()">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 3l10 10M13 3L3 13" /></svg>
      </button>
    </div>
    <div v-if="store.error" class="error-banner" role="alert">
      <span
        >{{ store.error.message }} <small>{{ store.error.code }}</small></span
      >
      <AppButton variant="ghost" @click="store.initialize">重新连接</AppButton>
    </div>
    <div v-if="!store.ready" class="loading-state" role="status">
      <p v-if="tasks.error" role="alert">{{ tasks.error.message }}</p>
      <span class="brand-mark">✓</span>
      <h1>TaskDock</h1>
      <p>{{ store.error ? '基础服务暂不可用，请尝试重新连接。' : '正在连接本地工作台…' }}</p>
    </div>
    <div v-if="store.ready && tasks.error" class="error-banner task-error" role="alert">
      <span
        >{{ tasks.error.message }} <small>{{ tasks.error.code }}</small></span
      ><AppButton
        variant="ghost"
        :disabled="tasks.refreshing"
        @click="tasks.ready ? tasks.refresh() : tasks.initialize()"
        >刷新任务</AppButton
      >
    </div>
    <p v-if="restoreNote" class="success-note" role="status">{{ restoreNote }}</p>
    <div v-if="updates.state.phase === 'installing'" class="update-installing" role="alert">
      正在安装更新，请稍候…
    </div>
    <WidgetWindow v-if="label === 'widget'" :key="restoredEpoch" />
    <EditorWindow v-else-if="label === 'editor'" :key="restoredEpoch" />
    <FoodWindow v-else-if="label === 'food'" :key="restoredEpoch" />
    <SettingsWindow v-else-if="label === 'settings'" :key="restoredEpoch" />
    <QuickEntryWindow v-else :key="restoredEpoch" />
  </div>
</template>
