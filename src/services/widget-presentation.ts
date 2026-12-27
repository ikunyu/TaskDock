import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { nativeMode, windowLabel } from './bridge';
import { InkFilter } from '../domain/widget-ink';

// Presentation only. Keep the user's card opacity and native blur preference
// intact when switching styles, including across the two WebView windows.
const key = 'taskdock.widget.presentation';
const inkKey = 'taskdock.widget.inkMode';
type InkMode = 'auto' | 'light' | 'dark';
export function useWidgetPresentation() {
  const textOnly = ref(false);
  const inkMode = ref<InkMode>('auto');
  const autoDate = ref(false),
    autoControls = ref(false),
    autoList = ref(false);
  const inkFor = (zone: typeof autoList) =>
    computed(() => (inkMode.value === 'auto' ? zone.value : inkMode.value === 'light'));
  const dateLightInk = inkFor(autoDate);
  const controlsLightInk = inkFor(autoControls);
  const lightInk = inkFor(autoList);
  function read() {
    try {
      textOnly.value = localStorage.getItem(key) === 'text';
      const saved = localStorage.getItem(inkKey);
      inkMode.value = saved === 'light' || saved === 'dark' ? saved : 'auto';
      if (saved === null)
        autoDate.value =
          autoControls.value =
          autoList.value =
            localStorage.getItem('taskdock.widget.plainInk') === 'light';
    } catch {
      // Storage can be unavailable in an isolated preview.
    }
  }
  function toggleMode() {
    textOnly.value = !textOnly.value;
    try {
      localStorage.setItem(key, textOnly.value ? 'text' : 'card');
    } catch {
      // The current window can still switch even without persistent storage.
    }
  }
  function setInk(event: Event) {
    const mode = (event.target as HTMLSelectElement).value;
    if (mode !== 'auto' && mode !== 'dark' && mode !== 'light') return;
    inkMode.value = mode;
    try {
      localStorage.setItem(inkKey, mode);
    } catch {
      // Keep the preview usable without persistent storage.
    }
  }
  function sync(event: StorageEvent) {
    if (event.key === key || event.key === inkKey || event.key === null) read();
  }
  read();
  if (nativeMode && windowLabel() === 'widget') {
    watch(
      [textOnly, inkMode],
      ([plain, mode], _, onCleanup) => {
        if (!plain || mode !== 'auto') return;
        const zones = [autoDate, autoControls, autoList].map((ink) => ({
          ink,
          filter: new InkFilter(),
        }));
        let stopped = false;
        let sampling = false;
        let lastStart = -Infinity;
        let settleUntil = 0;
        let timer: ReturnType<typeof setTimeout> | undefined;
        let unlisten: (() => void) | undefined;
        function refresh() {
          if (stopped) return;
          clearTimeout(timer);
          const now = performance.now();
          if (document.hidden) {
            for (const { ink, filter } of zones) filter.update(ink.value, null, now);
            return;
          }
          // Coalesce native foreground/move bursts. Recheck once after the
          // window manager finishes composing the new background.
          settleUntil = now + 170;
          if (sampling) return;
          const wait = lastStart + 120 - now;
          if (wait <= 0) void sample();
          else timer = setTimeout(sample, wait);
        }
        void listen('taskdock://background-changed', refresh)
          .then((off) => {
            if (stopped) off();
            else unlisten = off;
          })
          .catch(() => {
            /* The idle check still covers foreground changes. */
          });
        document.addEventListener('visibilitychange', refresh);
        onCleanup(() => {
          stopped = true;
          clearTimeout(timer);
          unlisten?.();
          document.removeEventListener('visibilitychange', refresh);
        });
        async function sample() {
          if (document.hidden || stopped || sampling) return;
          sampling = true;
          lastStart = performance.now();
          let levels: (number | null)[] | null = null;
          try {
            if (!document.querySelector('.dialog-backdrop')) {
              levels = await invoke<(number | null)[] | null>('widget_background_brightness');
            }
          } catch {
            // Keep the previous colors while the desktop is unavailable.
          }
          sampling = false;
          if (stopped || document.hidden) return;
          const now = performance.now();
          let pending = false;
          for (const [index, { ink, filter }] of zones.entries()) {
            ink.value = filter.update(ink.value, levels?.[index] ?? null, now);
            pending ||= filter.pending;
          }
          // Only a tentative change needs fast confirmation. The slow fallback
          // catches in-place changes (e.g. a web page toggling its theme).
          const delay = pending ? 75 : now < settleUntil ? 180 : 3000;
          timer = setTimeout(sample, delay);
        }
        refresh();
      },
      { immediate: true },
    );
  }
  onMounted(() => window.addEventListener('storage', sync));
  onUnmounted(() => window.removeEventListener('storage', sync));
  return { textOnly, toggleMode, lightInk, dateLightInk, controlsLightInk, inkMode, setInk };
}
