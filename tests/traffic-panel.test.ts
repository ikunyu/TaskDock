// @vitest-environment jsdom
import { mount, flushPromises } from '@vue/test-utils';
import { defineComponent } from 'vue';
import { afterEach, beforeEach, it, expect, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import TrafficPanel from '../src/components/TrafficPanel.vue';
import type { TrafficView } from '../src/domain/traffic';
import { useWidgetTraffic } from '../src/services/widget-traffic';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('../src/services/bridge', () => ({ nativeMode: true }));
const read = vi.mocked(invoke);
const stats: TrafficView = {
  online: true,
  up: 512,
  down: 1024,
  sent: 1024,
  received: 2048,
  billed: 6144,
  estimated: 75 * 2 ** 30,
  expired: false,
  saved: true,
  core: 303 * 2 ** 30,
  appsSince: 1798353671,
  page: 0,
  pages: 1,
  quota: {
    total: 300 * 2 ** 30,
    used: 75 * 2 ** 30 - 6144,
    updated: 1798353671,
    expire: 1893456000,
  },
  rows: [],
  rates: {},
};

beforeEach(() => {
  vi.useFakeTimers();
  read.mockReset().mockResolvedValue(stats);
  localStorage.clear();
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
  localStorage.clear();
});

it('renders proxy speeds and cycle totals, only requesting per-process statistics on demand', async () => {
  const wrapper = mount(TrafficPanel, { props: { expanded: true } });
  try {
    await flushPromises();
    expect(read).toHaveBeenCalledWith('clash_traffic', { action: 'summary' });
    expect(wrapper.text()).toContain('1.0 KiB/s');
    expect(wrapper.get('.cycle-used').text()).toContain('本期已用');
    expect(wrapper.get('.cycle-used strong').text()).toBe('约 75.00 GiB / 300.00 GiB');
    expect(wrapper.get('[role="progressbar"]').attributes('aria-valuenow')).toBe('25');
    expect(wrapper.get('.balance').text()).not.toMatch(/剩余|到期/);
    read.mockResolvedValueOnce({
      ...stats,
      rates: { '2×': 6144 },
      rows: [{ name: 'proxy.exe', up: 1024, down: 4096, proxy: 3072, proxyUp: 1024, billed: 6144 }],
    });
    await wrapper.get('.speeds').trigger('click');
    await flushPromises();
    expect(read).toHaveBeenLastCalledWith('clash_traffic', { action: 'proxy' });
    expect(wrapper.get('.details').text()).toContain('到期时间');
    expect(wrapper.text()).toContain('proxy.exe');
    expect(wrapper.get('.app-usage').text()).toContain('本期软件用量');
    expect(wrapper.get('.since').text()).toContain('起累计');
    expect(wrapper.get('.app-row strong').text()).toBe('3.0 KiB');
    expect(wrapper.get('.app-row').text()).toContain('6.0 KiB');
    await wrapper.get('.app-row').trigger('click');
    expect(wrapper.get('.app-breakdown').text()).toContain('下载 2.0 KiB');
    expect(wrapper.get('.app-breakdown').text()).toContain('上传 1.0 KiB');
    expect(wrapper.get('.details').text()).toContain('3.0 KiB');
    expect(wrapper.get('.details').text()).toContain('+ 6.0 KiB');
    expect(wrapper.text()).toContain('2×');
    expect(wrapper.text()).not.toContain('303 GiB');
    read.mockResolvedValueOnce({
      ...stats,
      rows: [{ name: 'direct.exe', up: 42, down: 0, billed: 0, proxy: 0, proxyUp: 0 }],
    });
    await wrapper.get('.heading button').trigger('click');
    await flushPromises();
    expect(read).toHaveBeenLastCalledWith('clash_traffic', { action: 'all' });
    expect(wrapper.text()).toContain('direct.exe');
    expect(wrapper.text()).toContain('303 GiB');
    await wrapper.setProps({ expanded: false });
    await flushPromises();
    expect(read).toHaveBeenLastCalledWith('clash_traffic', { action: 'summary' });
    expect(wrapper.find('.details').exists()).toBe(false);
    expect(wrapper.get('.cycle-used strong').text()).toBe('约 75.00 GiB / 300.00 GiB');
    expect(wrapper.get('.balance').text()).not.toMatch(/剩余|到期/);
  } finally {
    wrapper.unmount();
  }
});

it('pages through the complete app totals, including closed apps, and resets on a new period', async () => {
  const row = { name: 'sixth.exe', up: 10, down: 11, proxyUp: 1, billed: 24, proxy: 12 };
  read
    .mockResolvedValueOnce(stats)
    .mockResolvedValueOnce({ ...stats, pages: 2, rows: [{ ...row, name: 'first.exe' }] })
    .mockResolvedValueOnce({ ...stats, pages: 2, page: 1, rows: [row] })
    .mockResolvedValue({ ...stats, appsSince: 1893456050, pages: 1, page: 0, rows: [] });
  const wrapper = mount(TrafficPanel, { props: { expanded: true } });
  try {
    await flushPromises();
    await wrapper.get('.speeds').trigger('click');
    await flushPromises();
    expect(wrapper.get('.pager').text()).toContain('1 / 2');
    await wrapper.get('.pager button:last-child').trigger('click');
    await flushPromises();
    expect(read).toHaveBeenLastCalledWith('clash_traffic', { action: 'proxy', page: 1 });
    expect(wrapper.get('.app-row').text()).toContain('sixth.exe');
    expect(wrapper.get('.app-row strong').text()).toBe('12 B');
    await vi.advanceTimersByTimeAsync(1000);
    await flushPromises();
    expect(read).toHaveBeenLastCalledWith('clash_traffic', { action: 'proxy' });
    expect(wrapper.find('.pager').exists()).toBe(false);
    expect(wrapper.text()).not.toContain('sixth.exe');
  } finally {
    wrapper.unmount();
  }
});

it('stops UI reads while hidden or unmounted and requests fresh totals on return', async () => {
  let hidden = false;
  vi.spyOn(document, 'hidden', 'get').mockImplementation(() => hidden);
  const wrapper = mount(TrafficPanel, { props: { expanded: true } });
  try {
    await flushPromises();
    hidden = true;
    document.dispatchEvent(new Event('visibilitychange'));
    await vi.advanceTimersByTimeAsync(60000);
    expect(read).toHaveBeenCalledTimes(1);
    read.mockResolvedValueOnce({ ...stats, estimated: 76 * 2 ** 30 });
    hidden = false;
    document.dispatchEvent(new Event('visibilitychange'));
    await flushPromises();
    expect(wrapper.text()).toContain('76.00 GiB');
  } finally {
    wrapper.unmount();
  }
  await vi.advanceTimersByTimeAsync(60000);
  expect(read).toHaveBeenCalledTimes(2);
});

it('keeps the last cycle visible offline and waits for the next period after expiration', async () => {
  read
    .mockResolvedValueOnce({ ...stats, online: false })
    .mockResolvedValueOnce({ ...stats, expired: true });
  const wrapper = mount(TrafficPanel, { props: { expanded: true } });
  try {
    await flushPromises();
    expect(wrapper.text()).toContain('Clash 未连接');
    expect(wrapper.get('.cycle-used strong').text()).toBe('约 75.00 GiB / 300.00 GiB');
    expect(wrapper.get('.balance').text()).not.toMatch(/剩余|到期/);
    await vi.advanceTimersByTimeAsync(2999);
    expect(read).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1);
    expect(wrapper.text()).toContain('订阅已到期');
    expect(wrapper.get('.balance').text()).not.toMatch(/剩余|到期/);
    expect(wrapper.get('.cycle-used strong').text()).toBe('约 75.00 GiB');
  } finally {
    wrapper.unmount();
  }
});

it('shows the subscription history at startup and does not count synchronized charges twice', async () => {
  const gib = 2 ** 30;
  const quota = { ...stats.quota!, used: 100 * gib };
  read
    .mockResolvedValueOnce({
      ...stats,
      sent: 0,
      received: 0,
      billed: 0,
      quota,
      estimated: quota.used,
    })
    .mockResolvedValueOnce({ ...stats, quota, billed: 2 * gib, estimated: 102 * gib })
    .mockResolvedValueOnce({
      ...stats,
      quota: { ...quota, used: 102 * gib },
      billed: 2 * gib,
      estimated: 102 * gib,
    });
  const wrapper = mount(TrafficPanel, { props: { expanded: false } });
  try {
    await flushPromises();
    const text = () => wrapper.get('.cycle-used strong').text();
    expect(text()).toBe('100.00 GiB / 300.00 GiB');
    await vi.advanceTimersByTimeAsync(1000);
    expect(text()).toBe('约 102.00 GiB / 300.00 GiB');
    await vi.advanceTimersByTimeAsync(1000);
    expect(text()).toBe('102.00 GiB / 300.00 GiB');
  } finally {
    wrapper.unmount();
  }
});

it('keeps known usage without a plan limit and labels local-only fallback explicitly', async () => {
  read
    .mockResolvedValueOnce({ ...stats, quota: { ...stats.quota!, total: 0 } })
    .mockResolvedValueOnce({ ...stats, quota: null, estimated: stats.billed });
  const wrapper = mount(TrafficPanel, { props: { expanded: true } });
  try {
    await flushPromises();
    expect(wrapper.get('.cycle-used strong').text()).toBe('约 75.00 GiB');
    expect(wrapper.find('[role="progressbar"]').exists()).toBe(false);
    await vi.advanceTimersByTimeAsync(1000);
    expect(wrapper.find('.cycle-used').exists()).toBe(false);
    expect(wrapper.text()).toContain('本机代理');
    expect(wrapper.text()).toContain('仅显示本机统计');
  } finally {
    wrapper.unmount();
  }
});

const host = defineComponent({
  setup() {
    return useWidgetTraffic(vi.fn());
  },
  template: '<div />',
});
it('requires opt-in, separates display from collection and restores hidden monitoring on startup', async () => {
  const wrapper = mount(host);
  expect(read).not.toHaveBeenCalled();
  await wrapper.vm.setMode('on');
  await wrapper.vm.setMode('hidden');
  expect(wrapper.vm.visible).toBe(false);
  expect(wrapper.vm.enabled).toBe(true);
  expect(read.mock.calls).toEqual([['clash_traffic', { action: 'start' }]]);
  wrapper.unmount();
  const restarted = mount(host);
  await flushPromises();
  expect(restarted.vm.enabled).toBe(true);
  expect(restarted.vm.visible).toBe(false);
  expect(read).toHaveBeenCalledTimes(2);
  await restarted.vm.setMode('on');
  expect(read).toHaveBeenCalledTimes(2);
  await restarted.vm.setMode('off');
  expect(read).toHaveBeenLastCalledWith('clash_traffic', { action: 'stop' });
  expect(localStorage.getItem('widget.clash')).toBe('off');
  restarted.unmount();
});
