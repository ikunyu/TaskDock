import { it, expect } from 'vitest';
import { InkFilter } from '../src/domain/widget-ink';

it('holds both ink colors on similar or evenly split backgrounds', () => {
  for (const initial of [0, 255]) {
    const f = new InkFilter();
    const light = f.update(false, initial, 0);
    expect(light).toBe(initial === 0);
    for (let i = 1; i < 80; i++) {
      expect(f.update(light, i % 2 === 0 ? 109 : 145, i * 250)).toBe(light);
    }
  }
});

it('confirms a switch on a sustained background, not a burst, gap or single bad frame', () => {
  const f = new InkFilter();
  expect(f.update(false, 240, 0)).toBe(false);
  for (const [time, b] of [
    [50, 0],
    [51, 0],
    [52, 0],
    [120, null],
    [200, 0],
    [270, 127],
    [420, 0],
  ] as const)
    expect(f.update(false, b, time)).toBe(false);
  expect(f.update(false, 0, 495)).toBe(true);
  expect(f.update(true, 255, 510)).toBe(true);
  expect(f.update(true, 255, 585)).toBe(true);
  expect(f.update(true, 255, 660)).toBe(false);
});

it('uses a longer confirmation on moderate changes, resetting when background returns to neutral', () => {
  const f = new InkFilter();
  let light = f.update(false, 20, 0);
  for (const time of [100, 175]) light = f.update(light, 155, time);
  expect(light).toBe(true);
  light = f.update(light, 155, 250);
  expect(light).toBe(false);
  for (const [time, b] of [
    [275, 99],
    [425, 99],
    [500, 119],
    [775, 100],
  ] as const)
    expect(f.update(light, b, time)).toBe(false);
  expect(f.update(light, 100, 925)).toBe(true);
});
