// @vitest-environment jsdom
import { mount, type VueWrapper } from '@vue/test-utils';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { nextTick } from 'vue';
import { useWidgetPresentation } from '../src/services/widget-presentation';

const api = vi.hoisted(() => ({ invoke: vi.fn(), listen: vi.fn(), off: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: api.invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: api.listen }));
vi.mock('../src/services/bridge', () => ({ nativeMode: true, windowLabel: () => 'widget' }));

let wrapper: VueWrapper | undefined;
let presentation: ReturnType<typeof useWidgetPresentation>;
let refresh: () => void;

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(document, 'hidden', 'get').mockReturnValue(false);
  localStorage.setItem('taskdock.widget.presentation', 'text');
  api.invoke.mockResolvedValue([18, 245, 28]);
  api.listen.mockImplementation(async (event: string, callback: () => void) => {
    if (event === 'taskdock://background-changed') refresh = callback;
    return api.off;
  });
});

afterEach(() => {
  wrapper?.unmount();
  wrapper = undefined;
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.resetAllMocks();
  localStorage.clear();
});

async function start() {
  wrapper = mount({
    setup() {
      presentation = useWidgetPresentation();
      return () => null;
    },
  });
  await vi.advanceTimersByTimeAsync(1);
}

function colors() {
  return [
    presentation.dateLightInk.value,
    presentation.controlsLightInk.value,
    presentation.lightInk.value,
  ];
}

it('reads three zones together and changes only the zone with a sustained change', async () => {
  await start();
  expect(api.invoke).toHaveBeenCalledTimes(1);
  expect(api.invoke.mock.calls[0]![0]).toBe('widget_background_brightness');
  expect(colors()).toEqual([true, false, true]);

  api.invoke.mockResolvedValue([18, 245, 240]);
  refresh();
  await vi.advanceTimersByTimeAsync(20);
  expect(colors()).toEqual([true, false, true]);
  await vi.advanceTimersByTimeAsync(400);
  expect(colors()).toEqual([true, false, false]);

  api.invoke.mockResolvedValue([18, 35, 240]);
  refresh();
  await vi.advanceTimersByTimeAsync(400);
  expect(colors()).toEqual([true, true, false]);
});

it('skips sampling in card mode and when a fixed ink color is selected', async () => {
  localStorage.setItem('taskdock.widget.presentation', 'card');
  await start();
  await vi.advanceTimersByTimeAsync(4000);
  presentation.inkMode.value = 'light';
  presentation.toggleMode();
  await nextTick();
  expect(colors()).toEqual([true, true, true]);
  presentation.inkMode.value = 'dark';
  await vi.advanceTimersByTimeAsync(4000);
  expect(colors()).toEqual([false, false, false]);
  expect(api.invoke).not.toHaveBeenCalled();
});

it('backs off when idle, wakes for window events and stops entirely on unmount', async () => {
  await start();
  await vi.advanceTimersByTimeAsync(5000);
  api.invoke.mockClear();
  await vi.advanceTimersByTimeAsync(4000);
  expect(api.invoke.mock.calls.length).toBeLessThanOrEqual(3);
  api.invoke.mockClear();
  refresh();
  await vi.advanceTimersByTimeAsync(200);
  expect(api.invoke).toHaveBeenCalled();
  wrapper!.unmount();
  wrapper = undefined;
  expect(api.off).toHaveBeenCalledOnce();
  api.invoke.mockClear();
  refresh();
  document.dispatchEvent(new Event('visibilitychange'));
  await vi.advanceTimersByTimeAsync(8000);
  expect(api.invoke).not.toHaveBeenCalled();
});
