<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue';
import AppButton from './AppButton.vue';
import AppIcon from './AppIcon.vue';

// 转盘选项：框架阶段先用占位数据，后续接到设置/数据库里再改这里。
const options = ref<string[]>(['火锅', '烧烤', '面条', '米饭', '汉堡', '沙拉', '饺子', '麻辣烫']);
const colors = ['#007aff', '#34c759', '#ff9500', '#af52de', '#ff2d55', '#5ac8fa'];

const spinning = ref(false);
const rotation = ref(0);
const result = ref('');
let timer: number | undefined;

const segment = computed(() => 360 / Math.max(options.value.length, 1));
const wheelStyle = computed(() => {
  if (!options.value.length) return { background: 'var(--surface)', transform: 'none' };
  const stops = options.value.map(
    (_, i) => `${colors[i % colors.length]} ${i * segment.value}deg ${(i + 1) * segment.value}deg`,
  );
  return {
    background: `conic-gradient(from 0deg, ${stops.join(', ')})`,
    transform: `rotate(${rotation.value}deg)`,
  };
});
const labels = computed(() =>
  options.value.map((text, i) => ({
    text,
    style: { transform: `rotate(${(i + 0.5) * segment.value}deg)` },
  })),
);

function spin() {
  if (spinning.value || options.value.length < 2) return;
  spinning.value = true;
  result.value = '';
  const index = Math.floor(Math.random() * options.value.length);
  const current = ((rotation.value % 360) + 360) % 360;
  const target = (360 - (index + 0.5) * segment.value + 360) % 360;
  rotation.value += 360 * 5 + ((target - current + 360) % 360);
  window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    spinning.value = false;
    result.value = options.value[index] ?? '';
  }, 3400);
}
onUnmounted(() => window.clearTimeout(timer));
</script>
<template>
  <section class="food-wheel">
    <div class="wheel-stage">
      <div class="wheel-pointer" aria-hidden="true" />
      <div class="wheel" :style="wheelStyle" role="img" aria-label="今天吃什么转盘">
        <div v-for="(item, i) in labels" :key="i" class="wheel-label" :style="item.style">
          <span>{{ item.text }}</span>
        </div>
      </div>
      <button class="wheel-hub" :disabled="spinning" @click="spin">
        <AppIcon name="food" :size="22" />
      </button>
    </div>
    <div class="wheel-panel">
      <p class="eyebrow">今天吃什么</p>
      <p class="wheel-result" :class="{ active: !!result }">
        {{ result || (spinning ? '转动中…' : '点中间按钮，交给运气') }}
      </p>
      <AppButton variant="primary" :disabled="spinning" @click="spin">{{
        spinning ? '转动中…' : '开始转'
      }}</AppButton>
      <div class="wheel-options">
        <span v-for="(item, i) in options" :key="i" class="wheel-chip">{{ item }}</span>
      </div>
      <p class="wheel-hint">选项暂时是占位内容，后续在选项管理里自定义。</p>
    </div>
  </section>
</template>
<style scoped>
.food-wheel {
  display: flex;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
  gap: 48px;
  padding: 24px 0 40px;
}
.wheel-stage {
  position: relative;
  width: 340px;
  height: 340px;
  display: grid;
  place-items: center;
}
.wheel-pointer {
  position: absolute;
  top: -10px;
  left: 50%;
  translate: -50% 0;
  width: 0;
  height: 0;
  border-left: 11px solid transparent;
  border-right: 11px solid transparent;
  border-top: 20px solid var(--accent);
  z-index: 3;
  filter: drop-shadow(0 2px 4px rgba(0, 0, 0, 0.25));
}
.wheel {
  position: absolute;
  inset: 0;
  border-radius: 50%;
  transition: transform 3.4s cubic-bezier(0.17, 0.67, 0.12, 1);
  box-shadow:
    0 0 0 6px var(--surface),
    0 0 0 7px rgba(0, 0, 0, 0.08),
    0 18px 40px rgba(0, 0, 0, 0.18);
}
.wheel-label {
  position: absolute;
  inset: 0;
  transform-origin: 50% 50%;
}
.wheel-label span {
  position: absolute;
  top: 22px;
  left: 50%;
  width: 96px;
  margin-left: -48px;
  color: #fff;
  font-size: 13px;
  font-weight: 600;
  text-align: center;
  line-height: 1.2;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
}
.wheel-hub {
  position: relative;
  z-index: 2;
  width: 74px;
  height: 74px;
  border-radius: 50%;
  border: none;
  display: grid;
  place-items: center;
  color: var(--accent);
  background: var(--surface);
  box-shadow:
    0 0 0 6px rgba(255, 255, 255, 0.55),
    0 6px 16px rgba(0, 0, 0, 0.18);
  cursor: pointer;
}
.wheel-hub:disabled {
  cursor: progress;
}
.wheel-panel {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 14px;
  max-width: 320px;
}
.wheel-result {
  margin: 0;
  font-size: 28px;
  font-weight: 700;
  letter-spacing: -0.02em;
  color: var(--muted);
  min-height: 40px;
}
.wheel-result.active {
  color: var(--text);
}
.wheel-options {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.wheel-chip {
  padding: 6px 12px;
  border-radius: var(--radius-pill);
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 13px;
}
.wheel-hint {
  margin: 0;
  color: var(--muted);
  font-size: 13px;
}
@media (max-width: 760px) {
  .wheel-stage {
    width: 280px;
    height: 280px;
  }
}
</style>
