import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { nativeMode, windowLabel } from './bridge';

// Presentation only. Keep the user's card opacity and native blur preference
// intact when switching styles, including across the two WebView windows.
const key = 'taskdock.widget.presentation';
const inkKey = 'taskdock.widget.inkMode';
type InkMode = 'auto' | 'light' | 'dark';
export function useWidgetPresentation() {
  const textOnly = ref(false);
  const inkMode = ref<InkMode>('auto');
  const automaticLight = ref(false);
  const lightInk = computed(() =>
    inkMode.value === 'auto' ? automaticLight.value : inkMode.value === 'light',
  );
  function read() {
    try {
      textOnly.value = localStorage.getItem(key) === 'text';
      const saved = localStorage.getItem(inkKey);
      inkMode.value = saved === 'light' || saved === 'dark' ? saved : 'auto';
      if (saved === null)
        automaticLight.value = localStorage.getItem('taskdock.widget.plainInk') === 'light';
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
        let stopped = false;
        let sampling = false;
        let fastUntil = performance.now() + 350;
        let timer: ReturnType<typeof setTimeout> | undefined;
        let unlisten: (() => void) | undefined;
        function refresh() {
          fastUntil = performance.now() + 350;
          if (stopped || sampling) return;
          clearTimeout(timer);
          void sample();
        }
        void listen('taskdock://background-changed', refresh)
          .then((off) => {
            if (stopped) off();
            else unlisten = off;
          })
          .catch(() => {
            /* Timed samples still cover background changes. */
          });
        document.addEventListener('visibilitychange', refresh);
        onCleanup(() => {
          stopped = true;
          clearTimeout(timer);
          unlisten?.();
          document.removeEventListener('visibilitychange', refresh);
        });
        async function sample() {
          sampling = true;
          const start = performance.now();
          let failed = false;
          try {
            if (!document.hidden && !document.querySelector('.dialog-backdrop')) {
              const brightness = await invoke<number | null>('widget_background_brightness');
              if (!stopped && brightness !== null) {
                // Hysteresis keeps mixed backgrounds from flipping on small changes.
                if (brightness < 116) automaticLight.value = true;
                else if (brightness > 139) automaticLight.value = false;
              }
            }
          } catch {
            // Retain the last readable color while the desktop is unavailable.
            failed = true;
          }
          sampling = false;
          const now = performance.now();
          const interval = failed ? 1500 : now < fastUntil ? 75 : 250;
          if (!stopped) timer = setTimeout(sample, Math.max(32, interval - (now - start)));
        }
        void sample();
      },
      { immediate: true },
    );
  }
  onMounted(() => window.addEventListener('storage', sync));
  onUnmounted(() => window.removeEventListener('storage', sync));
  return { textOnly, toggleMode, lightInk, inkMode, setInk };
}
