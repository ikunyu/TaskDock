<script setup lang="ts">
import { computed, ref, watch, nextTick, onMounted, onBeforeUnmount } from 'vue';
import { useWidgetPresentation } from '../services/widget-presentation';
import { useWidgetTraffic } from '../services/widget-traffic';
import AppIcon from '../components/AppIcon.vue';
import AppButton from '../components/AppButton.vue';
import TrafficPanel from '../components/TrafficPanel.vue';
import TaskList from '../components/TaskList.vue';
import type { Task } from '../task-types';
import { frostedOpacityLimit } from '../desktop-types';
import { bridge } from '../services/bridge';
import { useAppStore } from '../stores/app';
import { useTasksStore } from '../stores/tasks';
import { useUpdatesStore } from '../stores/updates';
import { widgetTasks } from '../domain/tasks';
const app = useAppStore(),
  store = useTasksStore();
const updates = useUpdatesStore();
const hasUpdate = computed(() => !!updates.state.availableBuild);
const pendingReminders = computed(() => store.reminders.some((r) => r.state === 'notified'));
const expanded = ref(true);
const {
  visible: trafficVisible,
  enabled: trafficEnabled,
  busy: trafficBusy,
  setMode: setTraffic,
} = useWidgetTraffic(app.fail);
const { textOnly, toggleMode, lightInk, dateLightInk, controlsLightInk } = useWidgetPresentation();
function toggleExpanded() {
  closeMenu();
  expanded.value = !expanded.value;
}
const locking = ref(false);

const menuOpen = ref(false);
const futureOpen = ref(true);
function closeMenu() {
  menuOpen.value = false;
}
function outside(event: Event) {
  if (!(event.target as HTMLElement).closest('.dock-menu,.more-trigger')) closeMenu();
}
const view = ref<'tasks' | 'wish' | 'done'>('tasks');
watch(() => app.desktop.widgetLocked, closeMenu);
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
    '--widget-bg':
      (fonts.frosted ? Math.min(fonts.widgetOpacity, frostedOpacityLimit) : fonts.widgetOpacity) +
      '%',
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
  content = ref<HTMLElement>();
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
let appliedPlain = false,
  appliedMode = false,
  appliedHeight = 0,
  appliedWidth = 0,
  previousHeight = -1,
  previousWidth = -1,
  appliedAt = 0;
let measureTimer: ReturnType<typeof setTimeout> | undefined;
let observer: ResizeObserver | undefined;
let dialogObserver: MutationObserver | undefined;
let confirming = false;
function syncConfirmation() {
  const open = !!document.querySelector('.dialog-backdrop .confirmation-panel');
  if (open === confirming) return;
  confirming = open;
  previousHeight = previousWidth = -1;
  scheduleLayout();
}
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
  if (disposed || !app.ready || !surface.value || !header.value || !content.value) return;
  const mode = expanded.value;
  const root = surface.value.querySelector<HTMLElement>('.widget-card') ?? surface.value,
    top = header.value,
    body = content.value;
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
    // Measure the actual single-line titles, including prefixes and the active view.
    const titleWidth = Array.from(body.querySelectorAll('.task-title')).reduce(
      (max, title) => Math.max(max, title.getBoundingClientRect().width),
      0,
    );
    const topStyle = getComputedStyle(top);
    const headerWidth =
      Array.from(top.children).reduce(
        (sum, child) => sum + child.getBoundingClientRect().width,
        0,
      ) +
      number(topStyle.columnGap) * 2;
    const gutter = panel.offsetWidth - panel.clientWidth;
    lastWidth = Math.max(
      trafficVisible.value ? 204 : 120,
      Math.ceil(
        number(css.paddingLeft) +
          number(css.paddingRight) +
          Math.max(headerWidth, titleWidth + gutter) +
          4,
      ),
    );
  }
  if (mode) {
    // Opened workspace: fixed column width, height follows the real content so a
    // short list does not leave a tall empty card. The ceiling keeps long lists
    // scrolling instead of growing past the work area.
    lastWidth = 288;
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
  // Teleported confirmations are outside the measured task list. Reserve
  // enough space even when the compact widget holds a single short task.
  if (confirming) {
    lastWidth = Math.max(lastWidth, 288);
    lastHeight = Math.max(lastHeight, 204);
  }
  const plain = textOnly.value;
  const key = [mode, plain, lastWidth, lastHeight].join(':');
  if (key === requestedKey) return;
  // Anti-flap: when a native resize feeds back into the measurement, some
  // environments alternate between two neighbouring sizes forever. Keep the size
  // that is already applied instead of chasing the oscillation, and ignore the
  // few pixels of noise that cannot change what is visible. Compact mode compares
  // the width as well, because its width is derived from the measured header.
  const stamp = performance.now();
  if (mode === appliedMode && plain === appliedPlain) {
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
      await bridge.widgetLayout(mode, width, height, plain);
      appliedPlain = plain;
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
// A deliberate toggle can return to the previous height in under two seconds.
// Only suppress that pattern when it was caused by a native resize.
watch([expanded, textOnly, menuOpen, futureOpen, view, hasUpdate, pendingReminders, trafficVisible], () => {
  previousHeight = previousWidth = -1;
  scheduleLayout();
});
watch(
  [visibleTasks, fontStyle, () => store.ready, () => app.ready, () => app.error, () => store.error],
  scheduleLayout,
  { flush: 'post' },
);
onMounted(() => {
  window.addEventListener('blur', closeMenu);
  dialogObserver = new MutationObserver(() => {
    syncConfirmation();
    if (!expanded.value) scheduleLayout();
  });
  dialogObserver.observe(document.body, { childList: true });
  if (content.value)
    dialogObserver.observe(content.value, { childList: true, characterData: true, subtree: true });
  syncConfirmation();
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
  window.removeEventListener('blur', closeMenu);
  clearTimeout(highlightTimer);
  disposed = true;
  layoutRequest++;
  observer?.disconnect();
  dialogObserver?.disconnect();
  clearTimeout(measureTimer);
});
const completed = computed(
  () => todayTasks.value.filter((task) => task.status === 'completed').length,
);
const date = computed(() => new Date(store.today + 'T12:00:00'));
const tabs = [
  { id: 'tasks', title: '任务' },
  { id: 'wish', title: '心愿' },
  { id: 'done', title: '已完成' },
] as const;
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
  closeMenu();
  store.tick();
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
    :data-ink="textOnly && lightInk ? 'light' : undefined"
    :class="{
      'widget-collapsed': !expanded,
      'text-only': textOnly,
      frosted: !textOnly && app.desktop.frosted,
    }"
    :style="fontStyle"
    @pointerdown.capture="outside"
    @keydown.esc="closeMenu"
  >
    <section class="widget-card">
      <header
        ref="header"
        class="widget-header"
        :data-ink="textOnly && dateLightInk ? 'light' : undefined"
        @mousedown="drag"
      >
        <div v-if="expanded" class="calendar-date">
          <span class="day-number">{{ date.getDate() }}</span>
          <span
            >{{ date.getMonth() + 1 }}月<br />{{
              date.toLocaleDateString('zh-CN', { weekday: 'long' })
            }}</span
          >
        </div>
        <span v-else class="mini-brand">{{ tabs.find((tab) => tab.id === view)?.title }}</span>
        <div
          class="widget-header-controls"
          :data-ink="textOnly && controlsLightInk ? 'light' : undefined"
        >
          <button
            v-if="expanded"
            class="more-trigger add-trigger"
            :aria-label="view === 'wish' ? '新建心愿' : '新建任务'"
            :title="view === 'wish' ? '新建心愿' : '新建任务'"
            @click="addTask"
          >
            <AppIcon name="plus" :size="22" />
          </button>
          <button
            v-if="expanded"
            class="more-trigger collapse-trigger"
            aria-label="收起悬浮窗"
            title="收起"
            aria-controls="widget-task-panel"
            :aria-expanded="expanded"
            @click="toggleExpanded"
          >
            <AppIcon name="chevron" :size="19" />
          </button>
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
            ><AppIcon
              :name="app.desktop.widgetLocked ? 'lock' : 'unlock'"
              :size="expanded ? 20 : 14"
          /></AppButton>
          <button
            v-if="expanded"
            class="more-trigger"
            aria-label="更多操作"
            title="更多操作"
            :aria-expanded="menuOpen"
            :class="{ notify: hasUpdate || pendingReminders }"
            @click="menuOpen = !menuOpen"
          >
            <svg width="21" height="20" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
              <circle v-for="x in [4, 12, 20]" :key="x" :cx="x" cy="12" r="1.8" />
            </svg>
          </button>
          <AppButton
            v-else
            variant="ghost"
            class="widget-expand"
            :disabled="store.busy"
            @click="toggleExpanded"
            >展开</AppButton
          >
        </div>
      </header>
      <nav v-if="menuOpen && expanded" class="dock-menu" aria-label="工作台菜单" @click="closeMenu">
        <button
          v-for="tab in tabs"
          :key="tab.id"
          :aria-pressed="view === tab.id"
          @click="view = tab.id"
        >
          {{ tab.title }}
        </button>
        <button
          :aria-pressed="trafficVisible"
          :disabled="trafficBusy"
          :title="trafficEnabled ? '隐藏面板后继续统计代理流量' : '开启 Clash 代理流量监测'"
          @click="setTraffic(trafficVisible ? 'hidden' : 'on')"
        >
          {{ trafficVisible ? '隐藏流量' : trafficEnabled ? '显示流量' : 'Clash 流量' }}
        </button>
        <button
          v-if="trafficEnabled"
          :disabled="trafficBusy"
          title="停止后台监测，保留本期累计"
          @click="setTraffic('off')"
        >
          停止监测
        </button>
        <button @click="openFood">吃什么</button>
        <button @click="openSettings()">设置</button>
        <button :disabled="store.refreshing" @click="store.refresh()">刷新</button>
        <button @click="toggleMode">{{ textOnly ? '卡片模式' : '纯文字' }}</button>
        <button @click="windowAction('hide')">隐藏</button>
        <button v-if="hasUpdate" @click="openSettings('status')">有更新</button>
        <button v-if="pendingReminders" @click="openSettings('reminders')">提醒</button>
      </nav>
      <div v-if="expanded && view !== 'tasks'" class="view-title">
        {{ view === 'wish' ? '心愿' : '已完成' }}<button @click="view = 'tasks'">返回任务</button>
      </div>
      <div
        id="widget-task-panel"
        class="widget-scroll"
        :class="{ 'has-tasks': visibleTasks.length, 'widget-scroll-fit': contentFits }"
        role="region"
        aria-label="悬浮任务"
        tabindex="0"
      >
        <div ref="content" class="widget-content">
          <TrafficPanel v-if="trafficVisible" :expanded="expanded" @layout="scheduleLayout" />
          <p v-if="!store.ready" class="muted small">正在读取任务…</p>
          <template v-else-if="view === 'tasks'">
            <section v-if="todayTasks.length" class="widget-group" aria-label="今日">
              <h2 class="widget-group-heading">
                <span class="widget-group-title">今日</span>
                <span v-if="expanded && !textOnly" class="day-count"
                  >{{ completed }}/{{ todayTasks.length }}</span
                >
              </h2>
              <progress
                v-if="expanded && !textOnly"
                class="widget-progress"
                :value="completed"
                :max="todayTasks.length"
                aria-label="今日完成进度"
              />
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
                <button
                  v-if="expanded"
                  class="widget-group-title future-toggle"
                  :aria-expanded="futureOpen"
                  @click="futureOpen = !futureOpen"
                >
                  未来<AppIcon name="chevron" :size="16" />
                </button>
                <span v-else class="widget-group-title">未来</span>
              </h2>
              <TaskList
                v-if="!expanded || futureOpen"
                :tasks="futureTasks"
                compact
                :minimal="!expanded"
                :inline-date="expanded"
                :selected-id="highlight"
                @open="openTask"
              />
            </section>
          </template>
          <template v-else>
            <TaskList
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
      <button
        v-if="expanded"
        class="widget-resize"
        aria-label="调整悬浮窗大小"
        @mousedown.prevent.stop="resize"
      />
    </section>
  </main>
</template>
