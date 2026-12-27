import { describe, it, expect } from 'vitest';
import { TrafficMeter, volume, type Sample } from '../src/domain/traffic';
function sample(n: number): Sample {
  return {
    uploadTotal: n,
    downloadTotal: n * 2,
    connections: [
      { id: 'a', upload: n, download: 0, route: 'proxy', metadata: { process: 'Chrome.exe' } },
      { id: 'b', upload: 0, download: n, route: 'direct', metadata: { process: 'chrome.exe' } },
    ],
  };
}
describe('Clash traffic', () => {
  it('weights simultaneous proxy routes, ignores direct and rebases after a subscription refresh', () => {
    const meter = new TrafficMeter();
    const q = { uid: 'a', updated: 1, total: 1000, used: 100 };
    const frame = (n: number): Sample => ({
      ...sample(n),
      quota: { ...q },
      connections: [
        ...sample(n).connections!.map((c) => ({ ...c, multiplier: 3 })),
        {
          id: 'c',
          route: 'proxy',
          multiplier: 0.1,
          upload: 0,
          download: n,
          metadata: { process: 'other.exe' },
        },
      ],
    });
    meter.record(frame(100), 0);
    expect(meter.record(frame(110), 1000)).toMatchObject({
      billed: 31,
      quota: { remaining: 900, estimate: 869 },
    });
    q.updated = 2;
    q.used = 131;
    expect(meter.record(frame(120), 2000)).toMatchObject({ billed: 62, quota: { estimate: 869 } });
    expect(meter.record(frame(130), 3000).quota?.estimate).toBe(838);
    q.uid = 'b';
    expect(meter.record(frame(140), 4000)).toMatchObject({
      billed: 0,
      rows: [],
      quota: { estimate: 869 },
    });
  });
  it('falls back to 1x without inferring quota and clamps depleted plans', () => {
    const meter = new TrafficMeter();
    const quota = { uid: 'x', updated: 1, total: 10, used: 9 };
    expect(meter.record({ ...sample(0), quota }, 0).quota?.estimate).toBe(1);
    expect(meter.record({ ...sample(5), quota }, 1000)).toMatchObject({
      billed: 5,
      quota: { estimate: 0 },
    });
    expect(meter.record(sample(10), 2000).quota).toBeNull();
  });
  it('baselines existing transfers and uses elapsed seconds', () => {
    const meter = new TrafficMeter();
    expect(meter.record(sample(100), 0)).toMatchObject({ up: null, rows: [], sent: 0 });
    expect(meter.record(sample(200), 2000)).toMatchObject({
      up: 50,
      down: 100,
      core: 600,
      sent: 100,
      received: 200,
      proxy: 100,
      rows: [{ name: 'Chrome.exe', up: 100, down: 100, proxy: 100 }],
    });
  });
  it('keeps closed transfers, counts new connections and excludes unknown routes from proxy', () => {
    const meter = new TrafficMeter();
    meter.record(sample(1), 0);
    meter.record(sample(2), 1000);
    const next = sample(5);
    next.connections = [
      { id: 'new', upload: 3, download: 2, route: 'unknown', metadata: { process: null } },
    ];
    expect(meter.record(next, 2000)).toMatchObject({
      proxy: 1,
      rows: [
        { name: '未知进程', up: 3, down: 2 },
        { name: 'Chrome.exe', up: 1, down: 1 },
      ],
    });
    expect(meter.record({ ...sample(10), connections: null }, 3000)).toMatchObject({
      sent: 9,
      received: 18,
      proxy: 1,
    });
  });
  it('skips gaps and counter resets', () => {
    const meter = new TrafficMeter();
    meter.record(sample(100), 0);
    meter.record(sample(110), 1000);
    expect(meter.record(sample(1), 2000).up).toBeNull();
    meter.disconnect();
    expect(meter.record(sample(10), 3000).down).toBeNull();
    expect(meter.record(sample(500), 60000)).toMatchObject({ sent: 10, received: 20, proxy: 10 });
  });
  it('uses binary units', () => expect(volume(1048576)).toBe('1.0 MiB'));
});
