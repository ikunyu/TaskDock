<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue';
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
const colors = ['#91dacf', '#d5ecff', '#ffe0aa', '#afeae8', '#b9d3f2', '#ffc9b1'];
const duration = ref(0);
const candidates = ref<HTMLElement>();
const wheelStyle = computed(() => {
  const stops = options.value.map((item, i) => {
    const fill = item === picked.value ? '#ffab62' : colors[i % colors.length];
    return fill + ' ' + i * segment.value + 'deg ' + (i + 1) * segment.value + 'deg';
  });
  return {
    background: stops.length ? 'conic-gradient(' + stops.join(',') + ')' : 'var(--fill)',
    transform: 'rotate(' + rotation.value + 'deg)',
    transitionDuration: duration.value + 'ms',
  };
});
const result = computed(() => (options.value.length === 1 ? options.value[0] : picked.value));
const number = (i: number) => String(i + 1).padStart(2, '0');
function reset() {
  window.clearTimeout(timer);
  spinning.value = false;
  duration.value = 0;
  rotation.value = 0;
  candidates.value?.scrollTo({ top: 0 });
  picked.value = null;
}
watch([place, price], reset);

function spin() {
  if (spinning.value || options.value.length < 2) return;
  duration.value = window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 3200;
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
    requestAnimationFrame(() =>
      candidates.value?.querySelector('.picked')?.scrollIntoView({ block: 'nearest' }),
    );
  }, duration.value);
}
onUnmounted(() => window.clearTimeout(timer));
</script>
<template>
  <section class="food-wheel">
    <header>
      <h2>今天吃什么？</h2>
      <span>{{ options.length }} 家可选</span>
    </header>
    <div class="wheel-filters">
      <label
        >位置<select v-model="place" :disabled="spinning">
          <option value="全部">全部位置</option>
          <option v-for="item in FOOD_PLACES" :key="item" :value="item">{{ item }}</option>
        </select></label
      >
      <div class="prices" role="group" aria-label="价格">
        <button
          v-for="p in ['全部', ...FOOD_PRICES]"
          :key="p"
          :disabled="spinning"
          :aria-pressed="price === p"
          @click="price = p"
        >
          {{ p === '全部' ? '不限' : p + '价' }}
        </button>
      </div>
    </div>
    <div class="wheel-stage">
      <div class="wheel-pointer" aria-hidden="true"></div>
      <div class="wheel" :style="wheelStyle" aria-hidden="true">
        <div
          v-for="(item, i) in options"
          :key="i"
          class="sector"
          :style="{ transform: 'rotate(' + i * segment + 'deg)' }"
        >
          <div class="sector-label" :style="{ transform: 'rotate(' + segment / 2 + 'deg)' }">
            <span v-if="options.length > 10">{{ number(i) }}</span>
            <span v-else class="shop">{{ item.name }}</span>
          </div>
        </div>
      </div>
      <button class="wheel-hub" :disabled="spinning || options.length < 2" @click="spin">
        <AppIcon name="food" :size="24" /><span>{{
          spinning
            ? '转动中'
            : !options.length
              ? '暂无'
              : options.length === 1
                ? '仅一家'
                : picked
                  ? '再转一次'
                  : '转一下'
        }}</span>
      </button>
    </div>
    <div class="wheel-panel" role="status" aria-live="polite">
      <strong>{{
        result?.name ??
        (spinning ? '正在挑选…' : options.length ? '点转盘中心开始' : '没有符合条件的店')
      }}</strong>
      <small v-if="result">{{ result.place }} · {{ result.price }}价</small>
      <small v-else-if="!options.length">试试其他位置或价格</small>
    </div>
    <ul v-if="options.length" class="wheel-candidates" ref="candidates" aria-label="候选餐厅">
      <li
        v-for="(item, i) in options"
        :key="i"
        :class="{ picked: item === result }"
        :title="item.name + ' · ' + item.place + ' · ' + item.price + '价'"
      >
        <span>{{ number(i) }}</span
        >{{ item.name }}
      </li>
    </ul>
  </section>
</template>
<style scoped>
.food-wheel {
  display: flex;
  flex-direction: column;
  width: 100%;
  gap: 14px;
  min-height: 0;
  align-items: center;
}
header,
.wheel-filters {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
header h2 {
  font-size: 21px;
  margin: 0;
  letter-spacing: 0.03em;
}
header span,
.wheel-filters label {
  font-size: 12px;
  color: var(--muted);
}
.wheel-filters {
  background: var(--tool-card);
  border-radius: 16px;
  border: 1px solid var(--tool-edge);
  padding: 9px 12px;
}
.wheel-filters label {
  display: flex;
  align-items: center;
  gap: 9px;
  white-space: nowrap;
  min-width: 0;
  flex: 1;
}
.wheel-filters select {
  min-width: 0;
  max-width: 100%;
  color: var(--text);
  background: var(--fill);
  border: 0;
  border-radius: 10px;
  font-size: 13px;
  padding: 8px;
}
.wheel-filters option {
  background: var(--surface);
}
.prices {
  display: flex;
  gap: 2px;
}
.prices button {
  padding: 8px 10px;
  color: var(--muted);
  border: none;
  background: transparent;
  border-radius: 10px;
  font-size: 12px;
}
.prices button:hover {
  background: var(--fill);
}
.prices button[aria-pressed='true'] {
  background: var(--accent);
  color: white;
}
.wheel-stage {
  position: relative;
  display: grid;
  grid-template: 100% / 100%;
  place-items: center;
  width: min(94%, clamp(230px, 46vh, 356px));
  aspect-ratio: 1;
  flex: none;
  border-radius: 50%;
  background: linear-gradient(145deg, #fff, #d9ecf5 60%, #f7ffff);
  box-shadow:
    0 12px 26px -9px #18466340,
    inset 0 1px 3px white,
    0 0 0 1px #43829727;
  margin-top: 3px;
  container-type: inline-size;
}
.wheel-pointer {
  position: absolute;
  z-index: 2;
  top: -9px;
  left: 50%;
  translate: -50% 0;
  width: 23px;
  height: 23px;
  filter: drop-shadow(0 2px 2px #62361a42);
}
.wheel-pointer::before {
  content: '';
  position: absolute;
  inset: 0;
  background: linear-gradient(#fa9755, #ed6637);
  clip-path: polygon(0 0, 100% 0, 50% 100%);
  border-radius: 6px;
}
.wheel-pointer::after {
  content: '';
  position: absolute;
  top: 5px;
  left: 8px;
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: white;
}
.wheel {
  position: absolute;
  inset: 3%;
  border-radius: 50%;
  overflow: hidden;
  transition-property: transform;
  transition-timing-function: cubic-bezier(0.15, 0.63, 0.12, 1);
  box-shadow: inset 0 0 14px #234e7124;
}
.sector,
.sector-label {
  position: absolute;
  inset: 0;
}
.sector::before {
  content: '';
  position: absolute;
  left: 50%;
  height: 50%;
  width: 1px;
  background: #fff9;
}
.sector-label span {
  position: absolute;
  top: 4%;
  left: 50%;
  translate: -50% 0;
  font:
    600 clamp(9px, 3.5cqw, 13px)/1 'Segoe UI',
    sans-serif;
  color: #163e53;
  font-variant-numeric: tabular-nums;
}
.sector-label .shop {
  writing-mode: vertical-rl;
  letter-spacing: 0.04em;
  font-size: min(14px, 4.25cqw);
  white-space: nowrap;
  max-height: 32%;
  overflow: hidden;
  text-overflow: ellipsis;
}
.wheel-hub {
  position: relative;
  padding: 0;
  white-space: nowrap;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 3px;
  width: 29%;
  aspect-ratio: 1;
  border-radius: 50%;
  border: 4px solid #ffffffeb;
  background: linear-gradient(155deg, #10b6b5, #007384);
  color: #fff;
  box-shadow: 0 4px 14px #10344540;
  transition: transform 0.16s;
  font-size: clamp(11px, 4cqw, 14px);
  font-weight: 600;
}
.wheel-hub:hover:enabled {
  transform: scale(1.045);
}
.wheel-hub:active:enabled {
  transform: scale(0.96);
}
.wheel-hub:disabled {
  opacity: 1;
}
.wheel-panel {
  display: grid;
  text-align: center;
  min-height: 49px;
  align-content: center;
  gap: 3px;
}
.wheel-panel strong {
  font-size: 19px;
  color: var(--text);
}
.wheel-panel small {
  color: var(--muted);
}
.wheel-candidates {
  width: 100%;
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
  list-style: none;
  overflow: auto;
  min-height: 36px;
  padding: 0;
  margin: 0;
  align-content: start;
  justify-content: center;
}
.wheel-candidates li {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  font-size: 12px;
  background: var(--tool-card);
  border: 1px solid var(--tool-edge);
  border-radius: 10px;
}
.wheel-candidates li span {
  font-size: 11px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.wheel-candidates .picked {
  background: #ffdfb9;
  color: #573119;
  border-color: #ffa35c;
  font-weight: 600;
}
.picked span {
  color: inherit;
}
@media (max-width: 520px) {
  .prices button {
    padding: 7px 6px;
  }
  .wheel-filters {
    gap: 5px;
    padding: 8px;
  }
}
@media (max-height: 580px) {
  .food-wheel {
    gap: 9px;
  }
  .wheel-panel {
    min-height: 40px;
  }
  .wheel-stage {
    width: 226px;
  }
}
</style>
