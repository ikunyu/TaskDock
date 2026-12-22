<script setup lang="ts">
import { computed, ref, watch, nextTick, onMounted, onBeforeUnmount } from 'vue';
import AppIcon from '../components/AppIcon.vue';
import AppButton from '../components/AppButton.vue';
import TaskList from '../components/TaskList.vue';
import type { Task } from '../task-types';
import { bridge } from '../services/bridge';
import { useAppStore } from '../stores/app';
import { useTasksStore } from '../stores/tasks';
import { useUpdatesStore } from '../stores/updates';
import { widgetTasks, isTimedOut } from '../domain/tasks';
const app = useAppStore(),
  store = useTasksStore();
const updates = useUpdatesStore();
const hasUpdate = computed(() => !!updates.state.availableBuild);
const pendingReminders = computed(() => store.reminders.some((r) => r.state === 'notified'));
const expanded = ref(true);
const locking = ref(false);
// The widget is the workspace: tasks are listed here, while creating, editing
// and the food wheel open their own windows.
const view = ref<'tasks' | 'wish' | 'done'>('tasks');
// The blue row is only a short confirmation of what was clicked, not a state.
const contentFits = ref(true);
const highlight = ref<string | null>(null);
let highlightTimer: ReturnType<typeof setTimeout> | undefined;
function flash(taskId: string) {
  highlight.value = taskId;
  clearTimeout(highlightTimer);
  highlightTimer = setTimeout(() => {
    highlight.value = null;
  }, 1200);
}
const fontStyle = computed(() => {
  const fonts = app.desktop;
  return {
    '--widget-bg': (fonts.frosted ? Math.min(fonts.widgetOpacity, 85) : fonts.widgetOpacity) + '%',
    '--widget-ink': fonts.textOpacity / 100,
    '--widget-task-font': `${fonts.widgetFontSize}px`,
    '--widget-compact-font': `${fonts.widgetCompactFontSize}px`,
    '--widget-date-font': `${fonts.widgetDateFontSize}px`,
    '--widget-week-font': `${fonts.widgetWeekFontSize}px`,
  };
});
const todayTasks = computed(() => widgetTasks(store.tasks, store.today, store.now, 'today'));
const futureTasks = computed(() => widgetTasks(store.tasks, store.today, store.now, 'plan'));
const visibleTasks = computed(() => [...todayTasks.value, ...futureTasks.value]);
const surface = ref<HTMLElement>(),
  header = ref<HTMLElement>(),
  content = ref<HTMLElement>(),
  textProbe = ref<HTMLElement>();
let lockBoundsKey = '';
async function syncLockBounds() {
  const button = surface.value?.querySelector('.widget-lock');
  if (!button || !app.ready || disposed) return;
  const rect = button.getBoundingClientRect();
  if (!rect.width || !rect.height) return;
  // Whole pixels only: fractional layout positions flip between two values and
  // would keep repositioning the lock overlay, which reads as jitter.
  // A little slack around the icon: the overlay is the only clickable target
  // while the widget is locked, so a 22px exact box is easy to miss.
  const pad = 4;
  const bounds = {
    x: Math.round(rect.x - pad),
    y: Math.round(rect.y - pad),
    width: Math.round(rect.width + pad * 2),
    height: Math.round(rect.height + pad * 2),
  };
  const key = JSON.stringify(bounds);
  if (key === lockBoundsKey) return true;
  try {
    await bridge.widgetLockBounds(bounds);
    lockBoundsKey = key;
    return true;
  } catch (error) {
    lockBoundsKey = '';
    // A rejected overlay rectangle must not raise a global banner: doing so
    // re-triggers layout and can loop. The lock button simply stays inactive.
    console.warn('[TaskDock] widget lock bounds rejected', error);
    return false;
  }
}
let layoutQueue = Promise.resolve(),
  layoutRequest = 0,
  nativeExpanded = true,
  disposed = false;
let requestedKey = '',
  lastWidth = 160,
  lastHeight = 54;
// Last layout that actually reached the native window, used to stop a resize
// that feeds back into the measurement from oscillating.
let appliedMode = false,
  appliedHeight = 0,
  appliedWidth = 0,
  previousHeight = -1,
  previousWidth = -1,
  appliedAt = 0;
let measureTimer: ReturnType<typeof setTimeout> | undefined;
let observer: ResizeObserver | undefined;
function scheduleLayout() {
  if (disposed) return;
  clearTimeout(measureTimer);
  measureTimer = setTimeout(() => {
    void syncLayout();
  }, 0);
}
async function syncLayout() {
  await nextTick();
  await syncLockBounds();
  if (
    disposed ||
    !app.ready ||
    !surface.value ||
    !header.value ||
    !content.value ||
    !textProbe.value
  )
    return;
  const mode = expanded.value;
  const root = surface.value.querySelector<HTMLElement>('.widget-card') ?? surface.value,
    top = header.value,
    body = content.value,
    probe = textProbe.value;
  const panel = body.parentElement!;
  const number = (value: string) => Number.parseFloat(value) || 0;
  const outerHeight = (element: Element) => {
    const css = getComputedStyle(element);
    return (
      element.getBoundingClientRect().height + number(css.marginTop) + number(css.marginBottom)
    );
  };
  // The scroll container stretches its single child, so its scrollHeight mirrors
  // the window height. Sum the children instead: that is the real content height.
  const contentHeight = () =>
    Array.from(body.children).reduce((sum: number, child: Element) => sum + outerHeight(child), 0);
  const css = getComputedStyle(root),
    panelCss = getComputedStyle(panel);
  if (!mode) {
    const textWidth = (text: string, element: Element) => {
      probe.style.font = getComputedStyle(element).font;
      probe.textContent = text;
      return probe.getBoundingClientRect().width;
    };
    const titleElement = root.querySelector('.task-title') ?? body;
    let titleWidth = 0;
    for (const task of visibleTasks.value) {
      titleWidth = Math.max(
        titleWidth,
        textWidth(
          `${isTimedOut(task, store.today, store.now) ? '超时 · ' : ''}${task.title.replace(/\s+/g, ' ')}`,
          titleElement,
        ),
      );
    }
    probe.textContent = '';
    const topStyle = getComputedStyle(top);
    const headerWidth =
      Array.from(top.children).reduce(
        (sum, child) => sum + child.getBoundingClientRect().width,
        0,
      ) +
      number(topStyle.columnGap) * 2;
    const gutter = panel.offsetWidth - panel.clientWidth;
    lastWidth = Math.min(
      180,
      Math.max(
        120,
        Math.ceil(
          number(css.paddingLeft) +
            number(css.paddingRight) +
            Math.max(headerWidth, titleWidth + gutter) +
            2,
        ),
      ),
    );
  }
  if (mode) {
    // Opened workspace: fixed column width, height follows the real content so a
    // short list does not leave a tall empty card. The ceiling keeps long lists
    // scrolling instead of growing past the work area.
    lastWidth = 360;
    const bannersOpen = Array.from(root.parentElement?.children ?? [])
      .filter((element) => element !== root)
      .reduce((sum, element) => sum + outerHeight(element), 0);
    const controlsOpen = Array.from(root.children)
      .filter((element) => {
        if (element === panel) return false;
        const position = getComputedStyle(element).position;
        return position !== 'absolute' && position !== 'fixed';
      })
      .reduce((sum, element) => sum + outerHeight(element), 0);
    const spacingOpen =
      number(panelCss.marginTop) +
      number(panelCss.marginBottom) +
      number(panelCss.paddingTop) +
      number(panelCss.paddingBottom) +
      number(panelCss.borderTopWidth) +
      number(panelCss.borderBottomWidth);
    const fixedOpen =
      bannersOpen + controlsOpen + spacingOpen + number(css.paddingTop) + number(css.paddingBottom);
    const workAreaOpen = Math.round(((window.screen?.availHeight || 900) * 7) / 10);
    const limitOpen = Math.max(260, Math.min(760, workAreaOpen));
    const contentOpen = contentHeight();
    const wantedOpen = Math.ceil(fixedOpen + contentOpen + 6);
    lastHeight = Math.min(limitOpen, Math.max(44, wantedOpen));
    contentFits.value = wantedOpen <= limitOpen;
  } else {
    // Compact mode keeps sizing itself to the real content. The ceiling only stops
    // a long list from growing past the screen work area.
    const banners = Array.from(root.parentElement?.children ?? [])
      .filter((element) => element !== root)
      .reduce((sum, element) => sum + outerHeight(element), 0);
    const controls = Array.from(root.children)
      .filter((element) => {
        if (element === panel) return false;
        const position = getComputedStyle(element).position;
        return position !== 'absolute' && position !== 'fixed';
      })
      .reduce((sum, element) => sum + outerHeight(element), 0);
    const panelSpacing =
      number(panelCss.marginTop) +
      number(panelCss.marginBottom) +
      number(panelCss.paddingTop) +
      number(panelCss.paddingBottom) +
      number(panelCss.borderTopWidth) +
      number(panelCss.borderBottomWidth);
    const fixedHeight =
      banners + controls + panelSpacing + number(css.paddingTop) + number(css.paddingBottom);
    const workArea = Math.round(((window.screen?.availHeight || 900) * 7) / 10);
    const limit = Math.min(600, Math.max(workArea, Math.ceil(fixedHeight + 24)));
    const contentCompact = contentHeight();
    const wantedCompact = Math.ceil(fixedHeight + contentCompact + 6);
    lastHeight = Math.min(limit, Math.max(44, wantedCompact));
    contentFits.value = wantedCompact <= limit;
  }
  const key = mode ? `expanded:${lastWidth}:${lastHeight}` : `${lastWidth}:${lastHeight}`;
  if (key === requestedKey) return;
  // Anti-flap: when a native resize feeds back into the measurement, some
  // environments alternate between two neighbouring sizes forever. Keep the size
  // that is already applied instead of chasing the oscillation, and ignore the
  // few pixels of noise that cannot change what is visible. Compact mode compares
  // the width as well, because its width is derived from the measured header.
  const stamp = performance.now();
  if (mode === appliedMode) {
    const heightNoise =
      Math.abs(lastHeight - appliedHeight) < 3 ||
      (lastHeight === previousHeight && lastHeight !== appliedHeight && stamp - appliedAt < 2000);
    const widthNoise =
      Math.abs(lastWidth - appliedWidth) < 3 ||
      (lastWidth === previousWidth && lastWidth !== appliedWidth && stamp - appliedAt < 2000);
    if (heightNoise && widthNoise) {
      requestedKey = key;
      return;
    }
  }
  requestedKey = key;
  const request = ++layoutRequest,
    width = lastWidth,
    height = lastHeight;
  layoutQueue = layoutQueue.then(async () => {
    if (disposed || request !== layoutRequest) return;
    try {
      await bridge.widgetLayout(mode, width, height);
      nativeExpanded = mode;
      appliedMode = mode;
      previousHeight = appliedHeight;
      appliedHeight = height;
      previousWidth = appliedWidth;
      appliedWidth = width;
      appliedAt = performance.now();
    } catch (error) {
      if (!disposed && request === layoutRequest) {
        requestedKey = '';
        expanded.value = nativeExpanded;
        app.fail(error);
      }
    }
  });
}
watch(
  [
    expanded,
    view,
    visibleTasks,
    fontStyle,
    () => store.ready,
    () => app.ready,
    () => app.error,
    () => store.error,
  ],
  scheduleLayout,
  { flush: 'post' },
);
onMounted(() => {
  if (typeof ResizeObserver !== 'undefined') {
    observer = new ResizeObserver(scheduleLayout);
    if (content.value) observer.observe(content.value);
    if (header.value) observer.observe(header.value);
    if (surface.value) observer.observe(surface.value);
  }
  void document.fonts?.ready.then(scheduleLayout);
  scheduleLayout();
});
onBeforeUnmount(() => {
  disposed = true;
  layoutRequest++;
  observer?.disconnect();
  clearTimeout(measureTimer);
});
const completed = computed(
  () => todayTasks.value.filter((task) => task.status === 'completed').length,
);
const date = computed(() =>
  new Date(`${store.today}T12:00:00`).toLocaleDateString('zh-CN', {
    month: 'numeric',
    day: 'numeric',
    weekday: 'short',
  }),
);
const tabs = [
  { id: 'tasks', title: '任务' },
  { id: 'wish', title: '心愿' },
  { id: 'done', title: '已完成' },
] as const;
function tabCount(id: (typeof tabs)[number]['id']) {
  if (id === 'tasks') return store.view('today').length + store.view('plan').length;
  return store.view(id === 'wish' ? 'inbox' : 'done').length;
}
async function openTask(task: Task) {
  try {
    flash(task.id);
    await bridge.openTaskEditor({ taskId: task.id });
  } catch (error) {
    app.fail(error);
  }
}
async function openSettings(section?: 'status' | 'reminders') {
  try {
    await bridge.openSettingsWindow(section);
  } catch (error) {
    app.fail(error);
  }
}
async function addTask() {
  try {
    await bridge.openTaskEditor({
      plannedDate: view.value === 'wish' ? null : store.today,
      wishlist: view.value === 'wish',
    });
  } catch (error) {
    app.fail(error);
  }
}
async function openFood() {
  try {
    await bridge.openFoodWindow();
  } catch (error) {
    app.fail(error);
  }
}
async function windowAction(action: 'drag' | 'resize' | 'hide' | 'lock' | 'unlock') {
  const changesLock = action === 'lock' || action === 'unlock';
  if (changesLock && locking.value) return;
  if (changesLock) locking.value = true;
  try {
    if (changesLock) await syncLockBounds();
    await bridge.widgetAction(action);
  } catch (error) {
    app.fail(error);
  } finally {
    if (changesLock) locking.value = false;
  }
}
function drag(event: MouseEvent) {
  if (
    event.button === 0 &&
    !(event.target as HTMLElement).closest('button,input,select,textarea,a')
  ) {
    event.preventDefault();
    void windowAction('drag');
  }
}
function resize(event: MouseEvent) {
  if (event.button === 0) void windowAction('resize');
}
</script>
<template>
  <main
    ref="surface"
    class="widget-layout widget-shell"
    :class="{ 'widget-collapsed': !expanded }"
    :style="fontStyle"
  >
    <section class="widget-card">
      <header ref="header" class="widget-header" @mousedown="drag">
        <span class="mini-brand"><span v-if="expanded" class="brand-mark tiny">✓</span>任务</span>
        <div v-if="expanded" class="widget-header-actions">
          <span class="muted small widget-date">{{ date }}</span>
          <AppButton v-if="hasUpdate" variant="ghost" @click="openSettings('status')"
            >有更新</AppButton
          >
          <AppButton v-if="pendingReminders" variant="ghost" @click="openSettings('reminders')"
            >提醒</AppButton
          >
          <AppButton
            variant="ghost"
            :disabled="store.refreshing"
            aria-label="刷新任务"
            @click="store.refresh()"
            >↻</AppButton
          >
          <AppButton variant="ghost" aria-label="关闭悬浮工作台" @click="windowAction('hide')">
            ×
          </AppButton>
        </div>
        <div class="widget-header-controls">
          <AppButton
            variant="ghost"
            class="widget-lock"
            :aria-label="app.desktop.widgetLocked ? '解锁悬浮窗' : '锁定悬浮窗'"
            :title="
              app.desktop.widgetLocked ? '点击解锁悬浮窗' : '锁定后鼠标穿透，再点锁形按钮解锁'
            "
            :aria-pressed="app.desktop.widgetLocked"
            :disabled="locking || store.busy || app.busy"
            @click="windowAction(app.desktop.widgetLocked ? 'unlock' : 'lock')"
            ><AppIcon :name="app.desktop.widgetLocked ? 'lock' : 'unlock'" :size="14"
          /></AppButton>
          <AppButton
            variant="ghost"
            class="widget-expand"
            :aria-expanded="expanded"
            aria-controls="widget-task-panel"
            :disabled="store.busy"
            @click="expanded = !expanded"
            >{{ expanded ? '收起' : '展开' }}</AppButton
          >
        </div>
      </header>
      <nav v-if="expanded" class="widget-tabs" aria-label="任务视图">
        <button
          v-for="tab in tabs"
          :key="tab.id"
          :aria-pressed="view === tab.id"
          :disabled="store.busy"
          @click="view = tab.id"
        >
          {{ tab.title }}<span v-if="tabCount(tab.id)">{{ tabCount(tab.id) }}</span>
        </button>
      </nav>
      <div v-if="expanded && view === 'tasks' && todayTasks.length" class="widget-summary">
        <span>今日完成 {{ completed }}/{{ todayTasks.length }}</span
        ><span class="muted">{{ Math.round((completed / todayTasks.length) * 100) }}%</span>
      </div>
      <progress
        v-if="expanded && view === 'tasks' && todayTasks.length"
        class="widget-progress"
        :value="completed"
        :max="todayTasks.length"
        aria-label="今日完成进度"
      />
      <div
        id="widget-task-panel"
        class="widget-scroll"
        :class="{ 'has-tasks': visibleTasks.length, 'widget-scroll-fit': contentFits }"
        role="region"
        aria-label="悬浮任务"
        tabindex="0"
      >
        <div ref="content" class="widget-content">
          <p v-if="!store.ready" class="muted small">正在读取任务…</p>
          <template v-else-if="view === 'tasks'">
            <section v-if="todayTasks.length" class="widget-group" aria-label="今日">
              <h2 class="widget-group-heading">
                <span class="widget-group-title">今日</span>
              </h2>
              <TaskList
                :tasks="todayTasks"
                compact
                :minimal="!expanded"
                :inline-date="expanded"
                :selected-id="highlight"
                @open="openTask"
              />
            </section>
            <section v-if="futureTasks.length" class="widget-group" aria-label="未来">
              <h2 class="widget-group-heading">
                <span class="widget-group-title">未来</span>
              </h2>
              <TaskList
                :tasks="futureTasks"
                compact
                :minimal="!expanded"
                :inline-date="expanded"
                :selected-id="highlight"
                @open="openTask"
              />
            </section>
            <p v-if="!todayTasks.length && !futureTasks.length" class="widget-empty-simple">
              还没有任务
            </p>
          </template>
          <template v-else>
            <p v-if="!tabCount(view)" class="widget-empty-simple">
              {{ view === 'done' ? '还没有完成的任务' : '这里还没有任务' }}
            </p>
            <TaskList
              v-else
              :tasks="store.view(view === 'wish' ? 'inbox' : 'done')"
              compact
              :minimal="!expanded"
              :inline-date="expanded"
              :selected-id="highlight"
              @open="openTask"
            />
          </template>
        </div>
      </div>
      <div v-if="expanded" class="widget-footer">
        <AppButton variant="primary" :disabled="!store.ready" @click="addTask"
          ><AppIcon name="plus" :size="16" />新建</AppButton
        >
        <AppButton :disabled="!store.ready" @click="openFood">吃什么</AppButton>
        <AppButton variant="ghost" aria-label="软件设置" @click="openSettings()">设置</AppButton>
      </div>
      <button
        v-if="expanded"
        class="widget-resize"
        aria-label="调整悬浮窗大小"
        @mousedown.prevent.stop="resize"
      />
      <span ref="textProbe" class="widget-text-probe" aria-hidden="true" />
    </section>
  </main>
</template>
<style scoped>
.widget-shell {
  display: flex;
  flex-direction: column;
  height: 100%;
}
.widget-card {
  opacity: var(--widget-ink, 1);
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  min-width: 0;
  height: 100%;
}
.widget-tabs {
  display: flex;
  gap: 4px;
  padding: 6px 10px 10px;
  border-bottom: 1px solid rgba(120, 120, 128, 0.14);
}
.widget-tabs button {
  flex: 1 1 0;
  border: none;
  background: transparent;
  color: var(--muted);
  font-size: 12px;
  padding: 5px 4px;
  border-radius: var(--radius-sm);
  cursor: pointer;
}
.widget-tabs button[aria-pressed='true'] {
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 600;
}
.widget-tabs button span {
  margin-left: 4px;
  font-size: 11px;
  opacity: 0.7;
}
.widget-card :deep(.widget-scroll) {
  padding-top: 10px;
}
.widget-footer {
  display: flex;
  gap: 6px;
  padding: 8px 10px 10px;
}
.widget-footer > * {
  flex: 1 1 0;
}
</style>
