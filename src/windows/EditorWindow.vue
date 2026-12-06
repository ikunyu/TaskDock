<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { listen } from '@tauri-apps/api/event';
import DetailDrawer from '../components/DetailDrawer.vue';
import { bridge, nativeMode } from '../services/bridge';
import { useAppStore } from '../stores/app';
import { useTasksStore } from '../stores/tasks';
import type { Task } from '../task-types';
const app = useAppStore(),
  store = useTasksStore();
const task = ref<Task | null>(null);
const plannedDate = ref<string | null>(null);
const wishlist = ref(false);
const ready = ref(false);
// Bumped on every open so the form is rebuilt for the new target instead of
// keeping the previous draft.
const openToken = ref(0);
let stop: (() => void) | undefined,
  disposed = false;

async function load() {
  try {
    const target = await bridge.editorTarget();
    plannedDate.value = target?.plannedDate ?? null;
    wishlist.value = target?.wishlist ?? false;
    task.value = null;
    if (target?.taskId) {
      await store.refresh();
      task.value = store.tasks.find((item) => item.id === target.taskId) ?? null;
    }
    ready.value = true;
    openToken.value += 1;
    requestAnimationFrame(() => {
      document.querySelector('.dialog-bare .task-form')?.scrollTo({ top: 0 });
    });
  } catch (error) {
    app.fail(error);
  }
}
onMounted(async () => {
  await load();
  if (!nativeMode) return;
  // The window is created once at startup, so later opens arrive as an event.
  const unlisten = await listen('taskdock://editor-open', () => void load());
  if (disposed) unlisten();
  else stop = unlisten;
});
onUnmounted(() => {
  disposed = true;
  stop?.();
});
async function close() {
  try {
    await bridge.hideCurrent();
  } catch (error) {
    app.fail(error);
  }
}
</script>
<template>
  <div class="editor-frame">
    <DetailDrawer
      v-if="ready"
      :key="openToken"
      :task="task"
      :planned-date="plannedDate"
      :wishlist="wishlist"
      bare
      :header="false"
      @close="close"
      @saved="close"
      @deleted="close"
    />
  </div>
</template>
<style scoped>
/* The editor window is not a dialog card: the form owns the whole window.
   Field layout, colours and typography stay the original ones. */
.editor-frame {
  height: 100vh;
}
.editor-frame :deep(.dialog-bare) {
  display: block;
  height: 100%;
  padding: 0;
}
.editor-frame :deep(.dialog-bare-panel) {
  clip-path: inset(0 16px 0 0);
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  max-width: none;
  max-height: none;
  padding: 0;
  border: none;
  border-radius: 0;
  background: var(--surface);
  box-shadow: none;
}
.editor-frame :deep(.task-form) {
  flex: 1 1 auto;
  min-height: 0;
  overflow-x: hidden;
  overflow-y: auto;
  box-sizing: border-box;
  width: 100%;
  padding: 20px 22px 0 22px;
}
.editor-frame :deep(.dialog-actions) {
  position: sticky;
  bottom: 0;
  margin: 8px 0 0;
  padding: 12px 0;
  background: var(--surface);
}
.editor-frame :deep(.dialog-actions .button-primary) {
  margin-left: auto;
}
</style>
