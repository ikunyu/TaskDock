<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue';
import { useWidgetPresentation } from '../services/widget-presentation';
import { useAppStore } from '../stores/app';
import { bridge, nativeMode } from '../services/bridge';
import { toAppError } from '../services/errors';
import DialogFrame from './DialogFrame.vue';
import AppButton from './AppButton.vue';
import ThemeSelect from './ThemeSelect.vue';
import { frostedOpacityLimit, widgetFontOptions, type DesktopSettings } from '../desktop-types';
import DataManagement from './DataManagement.vue';
import UpdatePanel from './UpdatePanel.vue';
import ReminderCenter from './ReminderCenter.vue';
import SelfCheck from './SelfCheck.vue';
const { textOnly, toggleMode, lightInk, inkMode, setInk } = useWidgetPresentation();
const dataBusy = ref(false);
const groups = [
  { id: 'desktop', label: '外观' },
  { id: 'behavior', label: '窗口与快捷键' },
  { id: 'reminders', label: '提醒' },
  { id: 'data', label: '数据管理' },
  { id: 'check', label: '自检与修复' },
  { id: 'status', label: '关于' },
] as const;
const tab = ref<(typeof groups)[number]['id']>('desktop');
const props = withDefaults(defineProps<{ bare?: boolean }>(), { bare: false });
const emit = defineEmits<{ close: [] }>();
const app = useAppStore();
const draft = reactive({ ...app.desktop });
const changed = computed(() =>
  (Object.keys(draft) as (keyof DesktopSettings)[]).some((key) => draft[key] !== app.desktop[key]),
);
const opacityMax = computed(() => (draft.frosted ? frostedOpacityLimit : 100));
const opacity = computed({
  get: () => Math.min(draft.widgetOpacity, opacityMax.value),
  set: (v: number) => {
    draft.widgetOpacity = v;
  },
});
const page = ref<HTMLElement>();
watch(
  tab,
  () => {
    page.value?.scrollTo({ top: 0 });
  },
  { flush: 'post' },
);
let baseline = { ...app.desktop };
const baseRevision = ref(app.revision);
const error = ref(''),
  notice = ref('');
watch(
  draft,
  () => {
    notice.value = '';
  },
  { flush: 'sync' },
);
const stale = computed(() => baseRevision.value !== app.revision);
// The settings window stays mounted while hidden. Merge changes from the widget
// without overwriting local edits or advancing past a conflicting revision.
watch([() => app.revision, () => app.desktop, draft], () => {
  if (!stale.value) return;
  const keys = Object.keys(baseline) as (keyof DesktopSettings)[];
  const merged = { ...app.desktop };
  for (const key of keys) {
    if (draft[key] === baseline[key]) continue;
    if (app.desktop[key] !== baseline[key] && draft[key] !== app.desktop[key]) return;
    Object.assign(merged, { [key]: draft[key] });
  }
  baseline = { ...app.desktop };
  baseRevision.value = app.revision;
  Object.assign(draft, merged);
});
let timer: ReturnType<typeof setInterval> | undefined;
let stopOpen: (() => void) | undefined;
let disposed = false;
async function openReminderTask(taskId: string) {
  try {
    await bridge.openTaskEditor({ taskId });
  } catch (error) {
    app.fail(error);
  }
}
function reload() {
  baseline = { ...app.desktop };
  Object.assign(draft, app.desktop);
  baseRevision.value = app.revision;
  error.value = '';
  notice.value = '';
}
function resetFonts() {
  for (const font of widgetFontOptions) draft[font.key] = font.defaultValue;
}
async function setFrosted(event: Event) {
  const enabled = (event.target as HTMLInputElement).checked;
  draft.frosted = enabled;
  if (!nativeMode) return;
  error.value = '';
  try {
    // Only persist this switch. The revision watcher merges other unsaved edits.
    await app.saveDesktop({ ...app.desktop, frosted: enabled }, baseRevision.value);
  } catch (value) {
    draft.frosted = app.desktop.frosted;
    error.value = toAppError(value).message;
  }
}
async function save() {
  if (
    stale.value ||
    app.busy ||
    dataBusy.value ||
    !changed.value ||
    !nativeMode ||
    !app.desktopStatus.ready
  )
    return;
  error.value = '';
  notice.value = '';
  if (
    !Number.isInteger(draft.widgetOpacity) ||
    draft.widgetOpacity < 20 ||
    draft.widgetOpacity > 100
  ) {
    error.value = '不透明度需为 20–100。';
    return;
  }
  for (const font of widgetFontOptions) {
    const value = draft[font.key];
    if (!Number.isInteger(value) || value < font.min || value > font.max) {
      error.value = `${font.label}字号需为 ${font.min}–${font.max}。`;
      return;
    }
  }
  try {
    await app.saveDesktop({ ...draft }, baseRevision.value);
    reload();
    notice.value = '桌面设置已保存并应用。';
  } catch (value) {
    error.value = toAppError(value).message;
  }
}
async function reset() {
  error.value = '';
  try {
    await bridge.resetPositions();
    notice.value = '窗口已恢复到当前主显示器的安全默认位置。';
  } catch (value) {
    error.value = toAppError(value).message;
  }
}
async function exit() {
  try {
    await bridge.exitApp();
  } catch (value) {
    error.value = toAppError(value).message;
  }
}
onMounted(() => {
  void app.refreshDesktopStatus();
  void bridge
    .onOpenSettings((section) => {
      tab.value = section;
    })
    .then((stop) => {
      if (disposed) stop();
      else stopOpen = stop;
    })
    .catch(app.fail);
  timer = setInterval(() => {
    void app.refreshDesktopStatus();
  }, 2000);
});
onUnmounted(() => {
  disposed = true;
  stopOpen?.();
  if (timer) clearInterval(timer);
});
</script>
<template>
  <DialogFrame
    title="软件设置"
    :bare="props.bare"
    :header="!props.bare"
    :busy="app.busy || dataBusy"
    @close="emit('close')"
  >
    <div class="desktop-settings">
      <div class="settings-tabs" role="tablist" aria-label="设置分组">
        <button
          v-for="item in groups"
          :id="`settings-tab-${item.id}`"
          :key="item.id"
          type="button"
          role="tab"
          :aria-selected="tab === item.id"
          :aria-controls="`settings-page-${item.id}`"
          :disabled="app.busy || dataBusy"
          @click="tab = item.id"
        >
          {{ item.label }}
        </button>
      </div>
      <div v-if="stale" class="note-card" role="alert">
        同一设置已在其他窗口修改，当前输入已保留。<AppButton @click="reload"
          >放弃草稿并重新载入</AppButton
        >
      </div>
      <div ref="page" class="settings-body">
        <form
          id="preferences"
          v-show="!['data', 'status', 'check'].includes(tab)"
          @submit.prevent="save"
        >
          <fieldset :disabled="app.busy || dataBusy">
            <section
              class="settings-page"
              v-show="tab === 'desktop'"
              id="settings-page-desktop"
              role="tabpanel"
              aria-labelledby="settings-tab-desktop"
            >
              <div class="pref-preview">
                <div
                  class="sample-widget"
                  :data-ink="textOnly && lightInk ? 'light' : undefined"
                  :class="{ frost: !textOnly && draft.frosted, plain: textOnly }"
                  :style="{ '--sample-bg': opacity + '%' }"
                >
                  <div :style="{ opacity: draft.textOpacity / 100 }">
                    <strong :style="{ fontSize: draft.widgetWeekFontSize + 'px' }">今日</strong>
                    <div class="sample-line" :style="{ fontSize: draft.widgetFontSize + 'px' }">
                      整理资料<small :style="{ fontSize: draft.widgetDateFontSize + 'px' }"
                        >16:00</small
                      ><i />
                    </div>
                  </div>
                </div>
                <span>效果预览</span>
              </div>
              <div class="pref-block">
                <ThemeSelect id="settings-appearance-theme" :disabled="dataBusy" />
                <label class="setting-check"
                  ><input
                    type="checkbox"
                    :checked="textOnly"
                    @change="toggleMode"
                  />纯文字模式</label
                >
                <small class="muted"
                  >主题、纯文字模式和磨砂开关立即生效。纯文字模式隐藏背景和磨砂。</small
                >
                <label v-if="textOnly">
                  文字与图标颜色
                  <select :value="inkMode" @change="setInk">
                    <option value="auto">自动分区适应</option>
                    <option value="dark">固定深色</option>
                    <option value="light">固定浅色</option>
                  </select>
                </label>
                <small v-if="textOnly && inkMode === 'auto'" class="muted">
                  日期、顶部按钮和任务列表分别适应背景明暗。仅在本机检测亮度，不保存截图。
                </small>
                <label v-if="!textOnly" class="setting-check">
                  <input
                    type="checkbox"
                    role="switch"
                    :checked="draft.frosted"
                    :disabled="stale || (nativeMode && !app.desktopStatus.ready)"
                    @change="setFrosted"
                  />
                  <span>磨砂玻璃背景 · {{ draft.frosted ? '开启' : '关闭' }}</span>
                </label>
                <label v-if="!textOnly"
                  >背景不透明度 {{ opacity }}%<input
                    v-model.number="opacity"
                    type="range"
                    min="20"
                    :max="opacityMax"
                    step="1"
                    :disabled="app.busy || dataBusy"
                /></label>
                <label
                  >内容不透明度 {{ draft.textOpacity }}%
                  <input v-model.number="draft.textOpacity" type="range" min="20" max="100" />
                </label>
                <small v-if="!textOnly && draft.frosted" class="muted"
                  >磨砂模式的不透明度上限为 {{ frostedOpacityLimit }}%，需要开启 Windows
                  透明效果。</small
                >
              </div>
              <div class="pref-block">
                <h3>字号</h3>
                <label v-for="font in widgetFontOptions" :key="font.key">
                  {{ font.label }}字号 {{ draft[font.key] }} px
                  <input
                    v-model.number="draft[font.key]"
                    type="range"
                    :min="font.min"
                    :max="font.max"
                    step="1"
                    :disabled="app.busy || dataBusy"
                  />
                </label>
                <div>
                  <AppButton :disabled="app.busy || dataBusy" @click="resetFonts"
                    >默认字号</AppButton
                  >
                </div>
              </div>
            </section>
            <section
              class="settings-page"
              v-show="tab === 'behavior'"
              id="settings-page-behavior"
              role="tabpanel"
              aria-labelledby="settings-tab-behavior"
            >
              <div class="pref-block">
                <h3>窗口位置</h3>
                <label class="setting-check"
                  ><input v-model="draft.snapEdges" type="checkbox" />靠近屏幕边缘时吸附</label
                >
                <label v-if="draft.snapEdges"
                  >边缘间距 {{ draft.snapGap }} px · 拖动时按住 Shift 暂停吸附
                  <input v-model.number="draft.snapGap" type="range" min="0" max="32" />
                </label>
                <label class="setting-check"
                  ><input
                    v-model="draft.widgetTopmost"
                    type="checkbox"
                    :disabled="app.busy || dataBusy"
                  />悬浮窗置顶</label
                >
                <label v-if="draft.widgetTopmost"
                  >置顶方式
                  <select v-model="draft.alwaysAbove">
                    <option :value="false">智能置顶 · 全屏时隐藏</option>
                    <option :value="true">始终置顶</option>
                  </select>
                </label>

                <label class="setting-check"
                  ><input
                    v-model="draft.widgetLocked"
                    type="checkbox"
                    :disabled="app.busy || dataBusy"
                  />锁定悬浮窗（鼠标穿透）</label
                >
                <p class="muted small">锁定后点击小组件的锁形按钮即可解锁，也可从托盘解锁。</p>
                <label class="setting-check"
                  ><input
                    v-model="draft.widgetVisible"
                    type="checkbox"
                    :disabled="app.busy || dataBusy"
                  />显示悬浮窗（重启后保留）</label
                >
                <AppButton @click="reset">恢复窗口默认位置</AppButton>
              </div>
              <div class="pref-block">
                <h3>快捷键与启动</h3>
                <label
                  >全局快捷键<input
                    v-model="draft.shortcut"
                    maxlength="100"
                    :disabled="app.busy || dataBusy"
                    placeholder="Ctrl+Alt+T"
                /></label>
                <p class="muted small">
                  支持 Ctrl、Alt、Shift 加字母、数字或 F1–F12；必须包含 Ctrl 或 Alt。
                </p>
                <label class="setting-check"
                  ><input
                    v-model="draft.autostart"
                    type="checkbox"
                    :disabled="app.busy || dataBusy"
                  />开机自动启动</label
                >
                <p class="muted small">
                  仅在勾选并保存后注册。登录时在托盘后台运行，按保存的设置显示悬浮窗。
                </p>
                <label
                  >关闭悬浮工作台时<select
                    v-model="draft.closeBehavior"
                    :disabled="app.busy || dataBusy"
                  >
                    <option value="hide">隐藏到系统托盘</option>
                    <option value="exit">退出 TaskDock</option>
                  </select></label
                >
              </div>
            </section>
            <section
              class="settings-page"
              v-show="tab === 'reminders'"
              id="settings-page-reminders"
              role="tabpanel"
              aria-labelledby="settings-tab-reminders"
            >
              <div class="pref-block">
                <h3>到期提醒</h3>
                <label
                  >提醒方式<select v-model.number="draft.alertMode">
                    <option :value="0">Windows 系统通知</option>
                    <option :value="1">悬浮提醒</option>
                    <option :value="2">系统通知和悬浮提醒</option>
                  </select></label
                >
                <label v-if="draft.alertMode"
                  >悬浮时长 {{ draft.alertSeconds }} 秒
                  <input v-model.number="draft.alertSeconds" type="range" min="5" max="60" />
                  <small class="muted">同屏全屏时暂缓显示，提醒中心保留记录。</small>
                </label>
              </div>
            </section>
          </fieldset>
        </form>
        <ReminderCenter v-if="tab === 'reminders'" @open="openReminderTask" />
        <section
          v-show="tab === 'check'"
          id="settings-page-check"
          role="tabpanel"
          aria-labelledby="settings-tab-check"
          class="settings-page"
        >
          <SelfCheck @busy="dataBusy = $event" :disabled="dataBusy || app.busy" />
        </section>
        <section
          v-show="tab === 'status'"
          id="settings-page-status"
          role="tabpanel"
          aria-labelledby="settings-tab-status"
          class="settings-page"
        >
          <h3>TaskDock {{ app.appVersion }}</h3>
          <UpdatePanel :disabled="dataBusy || app.busy" />
          <p class="muted small">本地工作台 · Schema {{ app.schemaVersion }} · 未签名构建</p>
          <div class="desktop-runtime muted small">
            <p>
              当前有效快捷键：{{
                app.desktopStatus.effectiveShortcut ?? '未注册，可使用托盘快速添加'
              }}
            </p>
            <p>
              系统启动项：{{
                app.desktopStatus.autostartEnabled === null
                  ? '无法读取'
                  : app.desktopStatus.autostartEnabled
                    ? '已启用'
                    : '已关闭'
              }}
            </p>
            <p v-for="warning in app.desktopStatus.warnings" :key="warning" role="alert">
              {{ warning }}
            </p>
          </div>
        </section>
        <section
          v-show="tab === 'data'"
          id="settings-page-data"
          role="tabpanel"
          aria-labelledby="settings-tab-data"
          class="settings-page"
        >
          <DataManagement @busy="dataBusy = $event" />
        </section>
      </div>
      <div class="preferences-actions">
        <span v-if="error" class="form-error" role="alert">{{ error }}</span>
        <span v-else-if="changed" class="muted small">有未保存的设置</span>
        <span v-else-if="notice" role="status" class="success-note">{{ notice }}</span>
        <AppButton
          v-if="tab === 'status' && !changed"
          :disabled="app.busy || dataBusy || !nativeMode"
          @click="exit"
          >退出 TaskDock</AppButton
        >
        <template v-if="changed || !['data', 'status', 'check'].includes(tab)">
          <AppButton :disabled="!changed || app.busy || dataBusy" @click="reload"
            >撤销修改</AppButton
          >
          <AppButton
            variant="primary"
            :disabled="
              !changed || app.busy || dataBusy || stale || !nativeMode || !app.desktopStatus.ready
            "
            @click="save"
            >{{ app.busy ? '正在应用…' : '保存设置' }}</AppButton
          >
        </template>
      </div>
    </div>
  </DialogFrame>
</template>
