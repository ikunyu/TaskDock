import { describe, it, expect } from 'vitest';
import { allowance, usage, volume, type TrafficView } from '../src/domain/traffic';

// Sampling and billing now run in Rust, covered in traffic/meter/tests.rs.
const stats: TrafficView = {
  online: true,
  up: 0,
  down: 0,
  sent: 34,
  received: 100,
  billed: 200,
  estimated: 400,
  quota: { used: 250, total: 1000, updated: 54, expire: 120 },
  expired: false,
  saved: true,
  core: 6000,
  appsSince: 100,
  page: 0,
  pages: 0,
  rows: [],
  rates: {},
};

describe('Clash traffic display', () => {
  it('uses the estimate once, never adding raw transfers or core traffic to the quota', () => {
    expect(allowance(stats)).toEqual({ left: 600, usedPercent: 40, total: 1000 });
    expect(allowance({ ...stats, estimated: 0 })?.usedPercent).toBe(0);
  });
  it('clamps depleted plans', () => {
    expect(allowance({ ...stats, estimated: 1200 })).toEqual({
      left: 0,
      usedPercent: 100,
      total: 1000,
    });
  });
  it('does not infer a balance when offline data is unavailable or expired', () => {
    expect(allowance({ ...stats, quota: null })).toBeNull();
    expect(allowance({ ...stats, quota: { ...stats.quota!, total: 0 } })).toBeNull();
    expect(allowance({ ...stats, expired: true })).toBeNull();
    expect(allowance({ ...stats, online: false })?.left).toBe(600);
  });
  it('uses binary units', () => {
    expect(volume(1048576)).toBe('1.0 MiB');
    expect(volume(0)).toBe('0 B');
    expect(usage(364.875 * 2 ** 30)).toBe('364.88 GiB');
  });
});
