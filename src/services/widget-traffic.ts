import { ref, computed, onMounted } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { nativeMode } from './bridge';

type TrafficMode = 'off' | 'on' | 'hidden';
const key = 'widget.clash';

export function useWidgetTraffic(fail: (err: unknown) => void) {
  const mode = ref<TrafficMode>('off');
  const busy = ref(false);
  const visible = computed(() => mode.value === 'on');
  const enabled = computed(() => mode.value !== 'off');

  async function setMode(next: TrafficMode) {
    if (busy.value || next === mode.value) return;
    busy.value = true;
    try {
      if (!nativeMode) throw { code: 'DESKTOP_REQUIRED', message: '流量监测需要 Windows 桌面版。' };
      // Display changes must not restart the native sampler or clear its baseline.
      if ((next !== 'off') !== enabled.value) {
        await invoke('clash_traffic', { action: next === 'off' ? 'stop' : 'start' });
      }
      mode.value = next;
      localStorage.setItem(key, next);
    } catch (error) {
      fail(error);
    } finally {
      busy.value = false;
    }
  }
  onMounted(() => {
    if (!nativeMode) return;
    try {
      const saved = localStorage.getItem(key);
      if (saved === 'on' || saved === 'hidden') void setMode(saved);
    } catch {
      // Lack of a readable preference must never start collection.
    }
  });
  return { visible, enabled, busy, setMode };
}
