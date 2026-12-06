<script setup lang="ts">
import SettingsPanel from '../components/SettingsPanel.vue';
import { bridge } from '../services/bridge';
import { useAppStore } from '../stores/app';
const app = useAppStore();
async function close() {
  try {
    await bridge.hideCurrent();
  } catch (error) {
    app.fail(error);
  }
}
</script>
<template>
  <div class="settings-frame">
    <SettingsPanel bare @close="close" />
  </div>
</template>
<style scoped>
.settings-frame {
  height: 100vh;
}
.settings-frame :deep(.dialog-bare) {
  display: block;
  height: 100%;
  padding: 0;
}
.settings-frame :deep(.dialog-bare-panel) {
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
  overflow-y: auto;
  box-sizing: border-box;
  padding: 20px 22px 0;
}
.settings-frame :deep(.dialog-bare-panel::-webkit-scrollbar) {
  width: 0;
  height: 0;
}
</style>
