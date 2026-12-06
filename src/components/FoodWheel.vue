<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue';
import AppButton from './AppButton.vue';
import AppIcon from './AppIcon.vue';
import { FOOD_OPTIONS, FOOD_PLACES, FOOD_PRICES, type FoodOption } from '../data/food-options';

const place = ref('全部');
const price = ref('全部');
const spinning = ref(false);
const rotation = ref(0);
const picked = ref<FoodOption | null>(null);
let timer: number | undefined;

// One wheel; the filters decide what goes on it.
const options = computed(() =>
  FOOD_OPTIONS.filter(
    (item) =>
      (place.value === '全部' || item.place === place.value) &&
      (price.value === '全部' || item.price === price.value),
  ),
);
const segment = computed(() => 360 / Math.max(options.value.length, 1));
const wheelStyle = computed(() => {
  if (!options.value.length) return { background: 'var(--surface)', transform: 'none' };
  const stops = options.value.map(
    (_, i) =>
      `${i % 2 ? 'transparent' : 'rgba(120, 120, 128, 0.09)'} ${i * segment.value}deg ${(i + 1) * segment.value}deg`,
  );
  return {
    background: `conic-gradient(${stops.join(', ')})`,
    transform: `rotate(${rotation.value}deg)`,
  };
});
const highlight = computed(() => {
  const index = options.value.findIndex((item) => item === picked.value);
  if (index < 0) return 'none';
  return `conic-gradient(from ${index * segment.value}deg, var(--accent-soft) 0deg ${segment.value}deg, transparent ${segment.value}deg 360deg)`;
});
const ticks = computed(() =>
  options.value.length > 40
    ? []
    : options.value.map((_, i) => ({ transform: `rotate(${i * segment.value}deg)` })),
);

function reset() {
  window.clearTimeout(timer);
  spinning.value = false;
  rotation.value = 0;
  picked.value = null;
}
watch([place, price], reset);

function spin() {
  if (spinning.value || options.value.length < 2) return;
  spinning.value = true;
  picked.value = null;
  const index = Math.floor(Math.random() * options.value.length);
  const current = ((rotation.value % 360) + 360) % 360;
  const target = (360 - (index + 0.5) * segment.value + 360) % 360;
  rotation.value += 360 * 5 + ((target - current + 360) % 360);
  window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    spinning.value = false;
    picked.value = options.value[index] ?? null;
  }, 3400);
}
onUnmounted(() => window.clearTimeout(timer));
</script>
<template>
  <section class="food-wheel">
    <div class="wheel-filters">
      <label
        >位置<select v-model="place" :disabled="spinning">
          <option value="全部">全部</option>
          <option v-for="item in FOOD_PLACES" :key="item" :value="item">{{ item }}</option>
        </select></label
      >
      <label
        >价格<select v-model="price" :disabled="spinning">
          <option value="全部">全部</option>
          <option v-for="item in FOOD_PRICES" :key="item" :value="item">{{ item }}</option>
        </select></label
      >
    </div>
    <div class="wheel-stage">
      <div class="wheel-pointer" aria-hidden="true" />
      <div class="wheel" :style="wheelStyle" role="img" aria-label="今天吃什么转盘">
        <div class="wheel-highlight" :style="{ background: highlight }" />
        <div v-for="(tick, i) in ticks" :key="`t${i}`" class="wheel-tick" :style="tick" />
      </div>
      <button class="wheel-hub" :disabled="spinning || options.length < 2" @click="spin">
        <AppIcon name="food" :size="20" />
      </button>
    </div>
    <div class="wheel-panel">
      <p class="wheel-result" :class="{ active: !!picked }">
        {{ picked?.name ?? (spinning ? '转动中…' : options.length ? '还没有结果' : '这个条件下没有店') }}
      </p>
      <p v-if="picked" class="wheel-sub">{{ picked.place }} · {{ picked.price }}价</p>
      <AppButton variant="primary" :disabled="spinning || options.length < 2" @click="spin">{{
        spinning ? '转动中…' : '开始转'
      }}</AppButton>
      <p class="wheel-hint">当前条件 {{ options.length }} 家 · 选项来自「吃什么.xlsx」</p>
      <ul v-if="options.length" class="wheel-candidates">
        <li v-for="item in options" :key="item.name" :class="{ picked: item === picked }">
          {{ item.name }}
        </li>
      </ul>
    </div>
  </section>
</template>
<style scoped>
.food-wheel {
  --hairline: rgba(120, 120, 128, 0.18);
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  align-items: center;
  justify-content: flex-start;
  gap: 12px;
  padding: 4px 0 0;
  min-height: 0;
}
.wheel-filters {
  display: flex;
  gap: 12px;
  width: 100%;
  max-width: 420px;
}
.wheel-filters label {
  display: flex;
  flex: 1 1 0;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--muted);
}
.wheel-filters select {
  width: 100%;
}
.wheel-stage {
  position: relative;
  width: 280px;
  height: 280px;
  display: grid;
  place-items: center;
}
.wheel-pointer {
  position: absolute;
  top: -6px;
  left: 50%;
  z-index: 3;
  width: 12px;
  height: 12px;
  translate: -50% 0;
  rotate: 45deg;
  border-radius: 3px;
  background: var(--accent);
}
.wheel {
  position: absolute;
  inset: 0;
  border-radius: 50%;
  overflow: hidden;
  background-color: var(--surface);
  border: 1px solid var(--hairline);
  transition: transform 3.4s cubic-bezier(0.16, 0.66, 0.09, 1);
}
.wheel-highlight {
  position: absolute;
  inset: 0;
  transition: background 0.2s ease;
}
.wheel-tick {
  position: absolute;
  inset: 0;
}
.wheel-tick::after {
  content: '';
  position: absolute;
  left: 50%;
  top: 0;
  width: 1px;
  height: 50%;
  background: var(--hairline);
}
.wheel-hub {
  position: relative;
  z-index: 2;
  width: 56px;
  height: 56px;
  border-radius: 50%;
  border: 1px solid var(--hairline);
  display: grid;
  place-items: center;
  color: var(--accent);
  background: var(--surface);
  cursor: pointer;
  transition: transform 0.16s ease;
}
.wheel-hub:hover:not(:disabled) {
  transform: scale(1.04);
}
.wheel-hub:disabled {
  cursor: progress;
  color: var(--muted);
}
.wheel-panel {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  text-align: center;
}
.wheel-result {
  margin: 0;
  min-height: 40px;
  font-size: 26px;
  font-weight: 700;
  letter-spacing: -0.02em;
  color: var(--muted);
}
.wheel-result.active {
  color: var(--text);
}
.wheel-sub {
  margin: 0;
  color: var(--muted);
  font-size: 13px;
}
.wheel-hint {
  margin: 0;
  color: var(--muted);
  font-size: 12px;
}
.wheel-candidates {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 6px;
  flex: 0 1 auto;
  max-height: 132px;
  min-height: 0;
  /* A chip cloud reads better without a bar; the wheel spins over it. */
  scrollbar-width: none;
  width: 100%;
  max-width: 460px;
  margin: 4px 0 0;
  padding: 0;
  overflow: auto;
  list-style: none;
}

.wheel-candidates::-webkit-scrollbar {
  width: 0;
  height: 0;
  display: none;
}
.wheel-candidates li {
  padding: 4px 10px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--hairline);
  color: var(--muted);
  font-size: 12px;
  white-space: nowrap;
}
.wheel-candidates li.picked {
  color: var(--accent);
  border-color: var(--accent);
  background: var(--accent-soft);
}
</style>
