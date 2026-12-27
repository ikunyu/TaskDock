<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { allowance, usage, volume, type TrafficView } from '../domain/traffic';

const props = defineProps<{ expanded: boolean }>();
const emit = defineEmits<{ layout: [] }>();
const open = ref(false);
const proxyOnly = ref(true);
const page = ref(0);
const selectedApp = ref('');
const stats = shallowRef<TrafficView>();
const online = computed(() => stats.value?.online);
const quota = computed(() => stats.value?.quota);
const balance = computed(() => stats.value && allowance(stats.value));
// The native estimate already includes the provider's pre-monitoring usage.
const pending = computed(() =>
  stats.value?.quota ? Math.max(0, stats.value.estimated - stats.value.quota.used) : 0,
);
const rows = computed(() => stats.value?.rows ?? []);
const rates = computed(() => Object.entries(stats.value?.rates ?? {}).sort((a, b) => b[1] - a[1]));
type AppRow = TrafficView['rows'][number];
const amount = (r: AppRow) => (proxyOnly.value ? r.proxy : r.up + r.down);
const upload = (r: AppRow) => (proxyOnly.value ? r.proxyUp : r.up);
const download = (r: AppRow) => (proxyOnly.value ? r.proxy - r.proxyUp : r.down);
const date = (s: number) => new Date(s * 1000).toLocaleDateString('zh-CN');
const stamp = (s: number) =>
  date(s) +
  ' ' +
  new Date(s * 1000).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' });
const action = computed(() =>
  !props.expanded || !open.value ? 'summary' : proxyOnly.value ? 'proxy' : 'all',
);
watch(
  [
    open,
    online,
    proxyOnly,
    selectedApp,
    () => stats.value?.pages,
    () => stats.value?.appsSince,
    () => rows.value.length,
    () => rates.value.length,
    () => quota.value?.updated,
    () => stats.value?.expired,
    () => stats.value?.saved,
  ],
  () => emit('layout'),
  { flush: 'post' },
);

// Reads a small native snapshot only. Unmounting the panel never stops collection.
let generation = 0;
let timer: number | undefined;
function refresh() {
  const id = ++generation;
  window.clearTimeout(timer);
  if (document.hidden) return;
  async function read() {
    const result = await invoke<TrafficView | null>('clash_traffic', {
      action: action.value,
      ...(page.value ? { page: page.value } : {}),
    }).catch(() => null);
    if (generation !== id || document.hidden) return;
    if (result) {
      if (stats.value?.appsSince !== result.appsSince) {
        selectedApp.value = '';
        page.value = 0;
      } else {
        page.value = result.page;
      }
      stats.value = result;
    } else if (stats.value) stats.value = { ...stats.value, online: false };
    timer = window.setTimeout(
      read,
      !result || result.online === false ? 3000 : result.online === null ? 250 : 1000,
    );
  }
  void read();
}
watch(
  action,
  () => {
    page.value = 0;
    selectedApp.value = '';
  },
  { flush: 'sync' },
);
watch([action, page], refresh);
function turnPage(next: number) {
  selectedApp.value = '';
  page.value = next;
}
onMounted(() => {
  document.addEventListener('visibilitychange', refresh);
  refresh();
});
onBeforeUnmount(() => {
  generation++;
  window.clearTimeout(timer);
  document.removeEventListener('visibilitychange', refresh);
});
</script>
<template>
  <section class="traffic" aria-label="Clash 代理流量">
    <button
      class="speeds"
      :aria-expanded="expanded && open"
      :disabled="!expanded"
      @click="open = !open"
      title="代理网速与流量详情，不含直连"
    >
      <template v-if="stats?.expired">
        <span>订阅已到期</span>
      </template>
      <template v-else-if="online && stats">
        <span>↓ {{ stats.down == null ? '—' : volume(stats.down) + '/s' }}</span>
        <span>↑ {{ stats.up == null ? '—' : volume(stats.up) + '/s' }}</span>
      </template>
      <span v-else>{{ online === false ? 'Clash 未连接' : '正在连接 Clash…' }}</span>
      <span v-if="expanded" class="toggle">{{ open ? '收起' : '详情' }}</span>
    </button>
    <div v-if="stats && stats.online !== null" class="balance">
      <template v-if="quota">
        <div
          class="line cycle-used"
          :title="'包含服务商已记录的用量和本机新增估算。订阅上次更新于 ' + stamp(quota.updated)"
        >
          <span>本期已用</span>
          <strong
            >{{ pending > 0 ? '约 ' : '' }}{{ usage(stats.estimated)
            }}<template v-if="balance"> / {{ usage(balance.total) }}</template></strong
          >
        </div>
        <div
          v-if="balance"
          class="track"
          role="progressbar"
          aria-label="本期已用比例"
          :aria-valuenow="Math.round(balance.usedPercent)"
        >
          <i
            :class="{ low: balance.usedPercent > 85 }"
            :style="{ width: balance.usedPercent + '%' }"
          ></i>
        </div>
      </template>
      <template v-else>
        <div class="line">
          <span
            >本机代理 <strong>{{ usage(stats.sent + stats.received) }}</strong></span
          >
          <span>扣量 {{ usage(stats.billed) }}</span>
        </div>
        <div>未获取订阅用量，仅显示本机统计</div>
      </template>
    </div>
    <div v-if="expanded && open" class="details">
      <p v-if="online === false">请检查 Clash Verge Rev 是否运行。每 3 秒自动重试。</p>
      <template v-if="stats">
        <section class="app-usage" aria-label="本期软件用量">
          <div class="line heading">
            本期软件用量
            <button
              :aria-pressed="proxyOnly"
              @click="proxyOnly = !proxyOnly"
              title="切换是否包含直连"
            >
              {{ proxyOnly ? '仅代理' : '含直连' }} ⇄
            </button>
          </div>
          <div v-if="stats.appsSince" class="since">自 {{ stamp(stats.appsSince) }} 起累计</div>
          <div v-if="rows.length" class="app-grid columns">
            <span>软件</span>
            <span>{{ proxyOnly ? '代理总量' : '总流量' }}</span>
            <span>估算扣量</span>
          </div>
          <div v-for="r in rows" :key="r.name" class="rank">
            <button
              class="app-grid app-row"
              :aria-expanded="selectedApp === r.name"
              :title="r.name + ' · 下载 ' + usage(download(r)) + ' · 上传 ' + usage(upload(r))"
              @click="selectedApp = selectedApp === r.name ? '' : r.name"
            >
              <span>{{ r.name }}</span>
              <strong>{{ usage(amount(r)) }}</strong>
              <span>{{ usage(r.billed) }}</span>
            </button>
            <div v-if="selectedApp === r.name" class="app-breakdown">
              <div>{{ r.name }}</div>
              <div class="line">
                <span>下载 {{ usage(download(r)) }}</span>
                <span>上传 {{ usage(upload(r)) }}</span>
              </div>
            </div>
          </div>
          <div v-if="stats.pages > 1" class="line pager">
            <button :disabled="stats.page === 0" @click="turnPage(stats.page - 1)">上一页</button>
            <span>{{ stats.page + 1 }} / {{ stats.pages }}</span>
            <button :disabled="stats.page + 1 >= stats.pages" @click="turnPage(stats.page + 1)">
              下一页
            </button>
          </div>
          <p v-if="!rows.length">尚无{{ proxyOnly ? '代理' : '' }}流量记录</p>
          <p>仅含起算后本机监测到的用量。点击软件查看上传和下载。</p>
        </section>
        <div v-if="!proxyOnly" class="line">
          内核累计（含直连）<span>{{ volume(stats.core) }}</span>
        </div>
        <template v-if="quota">
          <div class="line">
            服务商已记录 <b>{{ usage(quota.used) }}</b>
          </div>
          <div class="line" title="这部分已计入本期已用，服务商更新用量后会重新校准">
            本机新增（估算） <b>+ {{ usage(pending) }}</b>
          </div>
          <div class="line">
            订阅更新 <span>{{ stamp(quota.updated) }}</span>
          </div>
          <div class="line">
            到期时间 <span>{{ quota.expire ? stamp(quota.expire) : '未提供' }}</span>
          </div>
        </template>
        <p v-else>可在 Clash Verge Rev 更新订阅，获取本期已用量。</p>
        <p v-if="stats.expired">本期累计已保留，读取新有效期后开始下一期。</p>
        <p v-else-if="!stats.saved">无法识别订阅或保存累计，数据暂存于内存。</p>
        <p v-else-if="quota && !quota.expire">订阅未提供到期日，持续累计。</p>
        <div class="line heading" title="仅含本机开启监测以来的代理流量，未乘节点倍率">
          本机代理流量 <strong>{{ usage(stats.sent + stats.received) }}</strong>
        </div>
        <div class="line">
          <span>代理下载 {{ usage(stats.received) }}</span>
          <span>上传 {{ usage(stats.sent) }}</span>
        </div>
        <div class="line">
          本机估算扣量 <strong>{{ usage(stats.billed) }}</strong>
        </div>
        <div v-for="[label, cost] in rates" :key="label" class="line rate">
          <span>{{ label }}</span
          ><span>{{ usage(cost) }}</span>
        </div>
        <p>
          隐藏面板后继续统计。上下行按节点倍率估算，未标按
          1×。短连接和离线期间可能漏计，套餐用量以服务商为准。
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
.speeds .toggle,
.heading button {
  font-size: 11px;
  color: inherit;
}
.balance {
  font-size: 11px;
  padding: 0 2px;
  line-height: 1.65;
  white-space: nowrap;
}
.cycle-used {
  font-weight: 500;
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
.app-usage {
  border-bottom: 1px solid var(--shine);
  margin-bottom: 6px;
}
.app-usage .heading {
  margin-top: 0;
}
.since,
.columns {
  font-size: 11px;
  opacity: 0.82;
}
.app-usage .app-grid {
  display: grid;
  width: 100%;
  grid-template-columns: minmax(0, 1fr) 6.5em 6.5em;
  gap: 4px;
  font-size: 11px;
  text-align: right;
  white-space: nowrap;
}
.app-grid > :first-child {
  text-align: left;
  text-overflow: ellipsis;
  overflow: hidden;
}
.app-usage .app-row,
.pager button {
  min-height: 24px;
  font-family: inherit;
  font-variant-numeric: tabular-nums;
  color: inherit;
  border-radius: 5px;
}
.app-row:hover,
.app-row[aria-expanded='true'] {
  background: var(--fill);
}
.app-breakdown {
  font-size: 11px;
  padding: 2px 4px 6px;
  overflow-wrap: anywhere;
}
.pager,
.pager button {
  font-size: 11px;
}
.pager button:disabled {
  opacity: 0.45;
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
