<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue';
import AppButton from './AppButton.vue';
import AppIcon from './AppIcon.vue';

// 转盘选项：框架阶段先用占位数据，后续接到设置/数据库里再改这里。
const options = ref<string[]>(['火锅', '烧烤', '面条', '米饭', '汉堡', '沙拉', '饺子', '麻辣烫']);

const spinning = ref(false);
const rotation = ref(0);
const result = ref('');
const winner = ref(-1);
let timer: number | undefined;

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
const highlight = computed(() =>
  winner.value < 0
    ? 'none'
    : `conic-gradient(from ${winner.value * segment.value}deg, var(--accent-soft) 0deg ${segment.value}deg, transparent ${segment.value}deg 360deg)`,
);
const labels = computed(() =>
  options.value.map((text, i) => ({
    text,
    style: { transform: `rotate(${(i + 0.5) * segment.value}deg)` },
  })),
);
const ticks = computed(() => options.value.map((_, i) => ({ transform: `rotate(${i * segment.value}deg)` })));

function spin() {
  if (spinning.value || options.value.length < 2) return;
  spinning.value = true;
  result.value = '';
  winner.value = -1;
  const index = Math.floor(Math.random() * options.value.length);
  const current = ((rotation.value % 360) + 360) % 360;
  const target = (360 - (index + 0.5) * segment.value + 360) % 360;
  rotation.value += 360 * 5 + ((target - current + 360) % 360);
  window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    spinning.value = false;
    winner.value = index;
    result.value = options.value[index] ?? '';
  }, 3400);
}
onUnmounted(() => window.clearTimeout(timer));
</script>
<template>
  <section class="food-wheel">
    <div class="wheel-stage">
      <div class="wheel-pointer" aria-hidden="true" />
      <div class="wheel-frame" />
      <div class="wheel" :style="wheelStyle" role="img" aria-label="今天吃什么转盘">
        <div class="wheel-highlight" :style="{ background: highlight }" />
        <div v-for="(tick, i) in ticks" :key="`t${i}`" class="wheel-tick" :style="tick" />
        <div v-for="(item, i) in labels" :key="`l${i}`" class="wheel-label" :style="item.style">
          <span :class="{ picked: winner === i }">{{ item.text }}</span>
        </div>
      </div>
      <button class="wheel-hub" :disabled="spinning" @click="spin">
        <AppIcon name="food" :size="20" />
      </button>
    </div>
    <div class="wheel-panel">
      <p class="wheel-eyebrow">今天吃什么</p>
      <p class="wheel-result" :class="{ active: !!result }">
        {{ result || (spinning ? '转动中…' : '还没有结果') }}
      </p>
      <AppButton variant="primary" :disabled="spinning" @click="spin">{{
        spinning ? '转动中…' : '开始转'
      }}</AppButton>
      <ul class="wheel-options">
        <li v-for="(item, i) in options" :key="i" :class="{ picked: winner === i }">{{ item }}</li>
      </ul>
      <p class="wheel-hint">选项暂时是占位内容，后续在选项管理里自定义。</p>
    </div>
  </section>
</template>
<style scoped>
.food-wheel {
  --hairline: rgba(120, 120, 128, 0.18);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
  gap: 56px;
  padding: 24px 0 40px;
}
.wheel-stage {
  position: relative;
  width: 320px;
  height: 320px;
  display: grid;
  place-items: center;
}
.wheel-frame {
  position: absolute;
  inset: -14px;
  border-radius: 50%;
  border: 1px solid var(--hairline);
  background: var(--surface);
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
.wheel-label {
  position: absolute;
  inset: 0;
  transform-origin: 50% 50%;
}
.wheel-label span {
  position: absolute;
  top: 26px;
  left: 50%;
  width: 92px;
  margin-left: -46px;
  color: var(--text);
  font-size: 13px;
  font-weight: 600;
  letter-spacing: -0.01em;
  text-align: center;
  line-height: 1.25;
  transition: color 0.2s ease;
}
.wheel-label span.picked {
  color: var(--accent);
}
.wheel-hub {
  position: relative;
  z-index: 2;
  width: 62px;
  height: 62px;
  border-radius: 50%;
  border: 1px solid var(--hairline);
  display: grid;
  place-items: center;
  color: var(--accent);
  background: var(--surface);
  cursor: pointer;
  transition:
    transform 0.16s ease,
    border-color 0.16s ease;
}
.wheel-hub:hover:not(:disabled) {
  transform: scale(1.04);
  border-color: var(--accent);
}
.wheel-hub:active:not(:disabled) {
  transform: scale(0.98);
}
.wheel-hub:disabled {
  cursor: progress;
  color: var(--muted);
}
.wheel-panel {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 16px;
  width: 260px;
}
.wheel-eyebrow {
  margin: 0;
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--muted);
}
.wheel-result {
  margin: 0;
  min-height: 44px;
  font-size: 30px;
  font-weight: 700;
  letter-spacing: -0.03em;
  color: var(--muted);
  animation: none;
}
.wheel-result.active {
  color: var(--text);
  animation: result-in 0.28s ease;
}
@keyframes result-in {
  from {
    opacity: 0;
    transform: translateY(4px);
  }
}
.wheel-options {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.wheel-options li {
  padding: 5px 11px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--hairline);
  color: var(--muted);
  font-size: 12px;
  transition:
    color 0.16s ease,
    border-color 0.16s ease,
    background 0.16s ease;
}
.wheel-options li.picked {
  color: var(--accent);
  border-color: var(--accent);
  background: var(--accent-soft);
}
.wheel-hint {
  margin: 0;
  color: var(--muted);
  font-size: 12px;
  line-height: 1.5;
}
@media (max-width: 760px) {
  .wheel-stage {
    width: 264px;
    height: 264px;
  }
  .wheel-label span {
    top: 22px;
    font-size: 12px;
  }
  .wheel-panel {
    width: 100%;
    align-items: center;
    text-align: center;
  }
}
</style>
