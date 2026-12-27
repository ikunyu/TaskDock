// @vitest-environment jsdom
import { mount, flushPromises } from '@vue/test-utils';
import { it, expect, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import TrafficPanel from '../src/components/TrafficPanel.vue';
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
it('shows rates, filters direct processes, retries offline and cancels polling', async () => {
  vi.useFakeTimers();
  const read = vi.mocked(invoke);
  read
    .mockResolvedValueOnce({ uploadTotal: 0, downloadTotal: 0, connections: [] })
    .mockResolvedValueOnce({
      uploadTotal: 0,
      downloadTotal: 1024,
      quota: { uid: 'x', total: 322122547200, used: 0, updated: 1798353671 },
      connections: [
        { id: 'a', upload: 0, download: 1024, route: 'direct', metadata: { process: 'test.exe' } },
      ],
    })
    .mockResolvedValue(null);
  const wrapper = mount(TrafficPanel, { props: { expanded: true } });
  try {
    await flushPromises();
    await vi.advanceTimersByTimeAsync(1000);
    expect(wrapper.text()).toContain('1.0 KiB/s');
    expect(wrapper.text()).toContain('300.00 / 300 GiB');
    await wrapper.get('.speeds').trigger('click');
    expect(wrapper.text()).toContain('test.exe');
    await wrapper.get('.heading button').trigger('click');
    expect(wrapper.text()).not.toContain('test.exe');
    await vi.advanceTimersByTimeAsync(1000);
    expect(wrapper.text()).toContain('Clash 未连接');
    await vi.advanceTimersByTimeAsync(3000);
    expect(read).toHaveBeenCalledTimes(4);
  } finally {
    wrapper.unmount();
    vi.useRealTimers();
  }
});
