<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { TrafficMeter, volume, type Sample } from '../domain/traffic';
const props = defineProps<{ expanded: boolean }>();
const emit = defineEmits<{ layout: [] }>();
const open = ref(false);
const proxyOnly = ref(false);
const online = ref<boolean>();
const meter = new TrafficMeter();
const stats = shallowRef<ReturnType<TrafficMeter['record']>>();
const quota = computed(() => stats.value?.quota);
const gib = (n: number) => (n / 2 ** 30).toFixed(2);
const date = (s: number) => new Date(s * 1000).toLocaleDateString('zh-CN');
const stamp = (s: number) =>
  date(s) +
  ' ' +
  new Date(s * 1000).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' });
const rows = computed(() => {
  const all = stats.value?.rows ?? [];
  return (
    proxyOnly.value ? all.filter((r) => r.billed).sort((a, b) => b.billed - a.billed) : all
  ).slice(0, 5);
});
const amount = (r: (typeof rows.value)[number]) => (proxyOnly.value ? r.billed : r.up + r.down);
watch(
  [
    open,
    online,
    proxyOnly,
    () => rows.value.length,
    () => stats.value?.rates.length,
    () => quota.value?.updated,
  ],
  () => emit('layout'),
  { flush: 'post' },
);
let stopped = false;
let timer: number;
async function poll() {
  const sample = await invoke<Sample | null>('clash_traffic').catch(() => null);
  if (stopped) return;
  online.value = !!sample;
  if (sample) stats.value = meter.record(sample, performance.now());
  else meter.disconnect();
  timer = window.setTimeout(poll, sample ? 1000 : 3000);
}
void poll();
onBeforeUnmount(() => {
  stopped = true;
  window.clearTimeout(timer);
});
</script>
<template>
  <section class="traffic" aria-label="Clash 流量">
    <button
      class="speeds"
      :aria-expanded="expanded && open"
      :disabled="!expanded"
      @click="open = !open"
      title="Clash 流量详情"
    >
      <template v-if="online && stats">
        <span>↓ {{ stats.down == null ? '—' : volume(stats.down) + '/s' }}</span>
        <span>↑ {{ stats.up == null ? '—' : volume(stats.up) + '/s' }}</span>
      </template>
      <span v-else>{{ online === false ? 'Clash 未连接' : '正在连接 Clash…' }}</span>
      <span v-if="expanded">{{ open ? '收起' : '详情' }}</span>
    </button>
    <div
      v-if="quota"
      class="balance"
      :title="'订阅缓存 ' + stamp(quota.updated) + '，仅扣除监控期间采样的估算消耗'"
    >
      <div class="line">
        <span>{{ online ? '预计剩余' : '离线快照' }}</span
        ><strong>{{ gib(quota.estimate) }} / {{ Number(gib(quota.total)) }} GiB</strong>
      </div>
      <div class="track">
        <i
          :class="{ low: quota.estimate / quota.total < 0.15 }"
          :style="{ width: (100 * quota.estimate) / quota.total + '%' }"
        ></i>
      </div>
    </div>
    <div v-if="expanded && open" class="details">
      <p v-if="online === false">请检查 Clash Verge Rev 是否运行。每 3 秒自动重试。</p>
      <template v-if="stats">
        <template v-if="quota">
          <div class="line">
            缓存剩余 <b>{{ gib(quota.remaining) }} GiB</b>
          </div>
          <div class="line">
            订阅更新 <span>{{ stamp(quota.updated) }}</span>
          </div>
          <div v-if="quota.expire" class="line">
            套餐到期 <span>{{ date(quota.expire) }}</span>
          </div>
        </template>
        <p v-else>当前订阅未提供可用的套餐信息。</p>
        <div class="line">
          本次监控 <strong>{{ volume(stats.sent + stats.received) }}</strong>
        </div>
        <div class="line">
          <span>↓ {{ volume(stats.received) }}</span
          ><span>↑ {{ volume(stats.sent) }}</span>
        </div>
        <div class="line">
          代理原始流量 <b>{{ volume(stats.proxy) }}</b>
        </div>
        <div class="line">
          本次估算扣量 <strong>{{ volume(stats.billed) }}</strong>
        </div>
        <div v-for="rate in stats.rates" :key="rate.label" class="line rate">
          <span>{{ rate.label }}</span
          ><span>{{ volume(rate.cost) }}</span>
        </div>
        <div class="line">
          内核累计（含直连）<span>{{ volume(stats.core) }}</span>
        </div>
        <div class="line heading">
          进程用量 · 前五
          <button :aria-pressed="proxyOnly" @click="proxyOnly = !proxyOnly">
            {{ proxyOnly ? '按扣量' : '含直连' }} ⇄
          </button>
        </div>
        <div
          v-for="r in rows"
          :key="r.name"
          class="rank"
          :title="
            r.name +
            ' · 估算扣量 ' +
            volume(r.billed) +
            ' · 代理 ' +
            volume(r.proxy) +
            ' · 总上传 ' +
            volume(r.up) +
            ' · 总下载 ' +
            volume(r.down)
          "
        >
          <div class="line">
            <span>{{ r.name }}</span
            ><b>{{ volume(amount(r)) }}</b>
          </div>
          <div class="track">
            <i :style="{ width: (100 * amount(r)) / amount(rows[0]!) + '%' }"></i>
          </div>
        </div>
        <p v-if="!rows.length">等待新的连接流量…</p>
        <p>
          预计剩余按订阅缓存减去更新后监控到的代理扣量。上下行均计倍率，未标按
          1×，直连不计。短连接、离线和其他设备可能漏计。关闭监控或退出后本次统计清零，以服务商为准。
        </p>
      </template>
    </div>
  </section>
</template>
<style scoped>
.traffic {
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color: inherit;
  margin: 2px 0 5px;
}
.traffic .speeds,
.line {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 4px;
}
.traffic .speeds {
  min-height: 24px;
  color: inherit;
  font: inherit;
  opacity: 1;
  white-space: nowrap;
}
.speeds span:last-child:nth-child(3),
.heading button {
  font-size: 11px;
  color: inherit;
}
.balance {
  font-size: 11px;
  padding: 0 2px;
}
.rate {
  padding-left: 8px;
  font-size: 11px;
  opacity: 0.85;
}
.track i.low {
  background: #e88737;
}
.details {
  padding: 8px 6px;
  border-block: 1px solid var(--shine);
  line-height: 1.7;
}
.heading {
  margin-top: 9px;
  font-weight: 600;
}
.heading button {
  text-decoration: underline;
  text-underline-offset: 3px;
}
.line span:first-child {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.line b {
  flex: none;
  font-weight: 500;
}
.track {
  height: 3px;
  background: var(--fill);
  border-radius: 4px;
  margin: 2px 0 5px;
  overflow: hidden;
}
.track i {
  display: block;
  height: 100%;
  background: var(--accent);
  border-radius: inherit;
}
p {
  font-size: 11px;
  margin: 6px 0 0;
  line-height: 1.5;
  opacity: 0.82;
}
</style>
