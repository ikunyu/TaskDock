<script setup lang="ts">
import { onMounted, ref } from 'vue';
import DetailDrawer from '../components/DetailDrawer.vue';
import { bridge } from '../services/bridge';
import { useAppStore } from '../stores/app';
import { useTasksStore } from '../stores/tasks';
import type { Task } from '../task-types';
const app = useAppStore(),
  store = useTasksStore();
const task = ref<Task | null>(null);
const plannedDate = ref<string | null>(null);
const wishlist = ref(false);
const ready = ref(false);
onMounted(async () => {
  try {
    const target = await bridge.editorTarget();
    plannedDate.value = target?.plannedDate ?? null;
    wishlist.value = target?.wishlist ?? false;
    if (target?.taskId) {
      await store.refresh();
      task.value = store.tasks.find((item) => item.id === target.taskId) ?? null;
    }
  } catch (error) {
    app.fail(error);
  } finally {
    ready.value = true;
    // The window is opened repeatedly; start every draft at the title.
    requestAnimationFrame(() => {
      document.querySelector('.dialog-bare .task-form')?.scrollTo({ top: 0 });
    });
  }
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
/* Only the frame is new: the editor owns the window instead of sitting in a
   rounded dialog card, and the window title bar carries the title and close
   button. Field layout, colours and typography stay the original ones. */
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
.editor-frame :deep(.task-form::-webkit-scrollbar) {
  width: 10px;
}
.editor-frame :deep(.task-form::-webkit-scrollbar-track) {
  background: transparent;
}
.editor-frame :deep(.task-form::-webkit-scrollbar-thumb) {
  background: rgba(120, 120, 128, 0.32);
  border: 3px solid transparent;
  background-clip: content-box;
  border-radius: 999px;
}
.editor-frame :deep(.task-form::-webkit-scrollbar-button) {
  display: none;
  width: 0;
  height: 0;
}
.editor-frame :deep(.dialog-actions) {
  position: sticky;
  bottom: 0;
  margin: 8px 0 0;
  padding: 12px 0;
  background: var(--surface);
}
</style>
