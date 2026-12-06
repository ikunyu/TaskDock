<script setup lang="ts">
import FoodWheel from '../components/FoodWheel.vue';
</script>
<template>
  <main class="food-window">
    <FoodWheel />
  </main>
</template>
<style scoped>
/* The window owns its content: the title bar closes it and the layout fits, so
   there is no outer scrollbar — only the candidate list scrolls. */
.food-window {
  display: flex;
  flex-direction: column;
  height: 100vh;
  padding: 14px 22px 18px;
  background: var(--surface);
  overflow: hidden;
}
.food-window :deep(.wheel-filters select) {
  appearance: none;
  padding: 8px 30px 8px 12px;
  border-radius: var(--radius-md);
  border: 1px solid rgba(120, 120, 128, 0.22);
  background-color: rgba(120, 120, 128, 0.1);
  background-image: linear-gradient(45deg, transparent 50%, currentColor 50%),
    linear-gradient(135deg, currentColor 50%, transparent 50%);
  background-position:
    calc(100% - 16px) calc(50% + 1px),
    calc(100% - 11px) calc(50% + 1px);
  background-size:
    5px 5px,
    5px 5px;
  background-repeat: no-repeat;
  color: var(--text);
  font-size: 14px;
}
.food-window :deep(.wheel-filters select:focus) {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
  outline: none;
}
.food-window :deep(.food-wheel) {
  min-height: 0;
  height: 100%;
}
.food-window :deep(.wheel-stage) {
  width: 236px;
  height: 236px;
}
</style>
