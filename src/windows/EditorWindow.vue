<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { listen } from '@tauri-apps/api/event';
import ConfirmDialog from '../components/ConfirmDialog.vue';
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

const drawer = ref<InstanceType<typeof DetailDrawer>>();
type Target = NonNullable<Awaited<ReturnType<typeof bridge.editorTarget>>>;
const pending = ref<Target | null>(null);
let request = 0;
async function open(target: Target) {
  const token = ++request;
  try {
    if (target.taskId) await store.refresh();
    if (token !== request || disposed) return;
    const selected = target.taskId
      ? store.tasks.find((t) => t.id === target.taskId && !t.deletedAt)
      : null;
    if (target.taskId && !selected) {
      app.fail({ code: 'NOT_FOUND', message: '这条任务已不存在。' });
      return;
    }
    task.value = selected ?? null;
    plannedDate.value = target.plannedDate;
    wishlist.value = target.wishlist;
    pending.value = null;
    ready.value = true;
    openToken.value++;
    requestAnimationFrame(() => {
      document.querySelector('.dialog-bare .task-form')?.scrollTo({ top: 0 });
      document
        .querySelector<HTMLInputElement>('.editor-title-input')
        ?.focus({ preventScroll: true });
    });
  } catch (error) {
    app.fail(error);
  }
}
async function load() {
  try {
    const target = await bridge.editorTarget();
    if (!target || disposed || store.busy) return;
    if (drawer.value?.dirty) {
      if (
        (task.value?.id ?? null) === target.taskId &&
        (target.taskId ||
          (wishlist.value === target.wishlist && plannedDate.value === target.plannedDate))
      ) {
        pending.value = null;
        return;
      }
      pending.value = target;
      return;
    }
    await open(target);
  } catch (error) {
    app.fail(error);
  }
}
onMounted(async () => {
  if (!nativeMode) {
    await open({ taskId: null, plannedDate: null, wishlist: false });
    return;
  }
  const unlisten = await listen('taskdock://editor-open', () => void load());
  if (disposed) {
    unlisten();
    return;
  }
  stop = unlisten;
  await load();
});
onUnmounted(() => {
  disposed = true;
  stop?.();
});
async function close() {
  request++;
  pending.value = null;
  ready.value = false;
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
      ref="drawer"
      :key="openToken"
      :task="task ? (store.tasks.find((t) => t.id === task?.id) ?? task) : null"
      :planned-date="plannedDate"
      :wishlist="wishlist"
      bare
      :header="false"
      @close="close"
      @saved="close"
      @deleted="close"
    />
    <ConfirmDialog
      v-if="pending"
      title="切换任务？"
      message="当前有未保存的修改。取消可继续编辑，切换将放弃这份草稿。"
      confirm-label="放弃并切换"
      danger
      @cancel="pending = null"
      @confirm="pending && open(pending)"
    />
  </div>
</template>
<style scoped>
.editor-frame {
  height: 100vh;
}
.editor-frame :deep(.dialog-bare) {
  display: block;
  height: 100%;
  padding: 0;
}
.editor-frame :deep(.dialog-bare-panel) {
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
</style>
