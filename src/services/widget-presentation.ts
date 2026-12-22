import { onMounted, onUnmounted, ref } from 'vue';

// Presentation only. Keep the user's card opacity and native blur preference
// intact when switching styles, including across the two WebView windows.
const key = 'taskdock.widget.presentation';
export function useWidgetPresentation() {
  const textOnly = ref(false);
  function read() {
    try {
      textOnly.value = localStorage.getItem(key) === 'text';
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
  function sync(event: StorageEvent) {
    if (event.key === key || event.key === null) read();
  }
  read();
  onMounted(() => window.addEventListener('storage', sync));
  onUnmounted(() => window.removeEventListener('storage', sync));
  return { textOnly, toggleMode };
}
