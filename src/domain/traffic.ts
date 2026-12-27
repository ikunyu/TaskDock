export interface Connection {
  id: string;
  upload: number;
  download: number;
  metadata: { process: string | null };
  multiplier?: number | null;
  route: 'proxy' | 'direct' | 'unknown';
}
export interface Quota {
  uid: string;
  updated: number;
  expire?: number | null;
  used: number;
  total: number;
}
export interface Sample {
  quota?: Quota | null;
  uploadTotal: number;
  downloadTotal: number;
  connections: Connection[] | null;
}
export function volume(bytes: number) {
  let i = 0;
  while (bytes >= 1024 && i < 4) {
    bytes /= 1024;
    i++;
  }
  return bytes.toFixed(i && bytes < 100 ? 1 : 0) + ' ' + ['B', 'KiB', 'MiB', 'GiB', 'TiB'][i];
}
type Row = { name: string; up: number; down: number; proxy: number; billed: number };
export class TrafficMeter {
  private previous?: { sample: Sample; at: number };
  private rows = new Map<string, Row>();
  private up = 0;
  private down = 0;
  private proxy = 0;
  private billed = 0;
  private baseline = '';
  private sinceUpdate = 0;
  private profile?: string;
  private rates = new Map<string, number>();
  disconnect() {
    this.previous = undefined;
  }
  record(sample: Sample, at: number) {
    const q = sample.quota;
    const switched = !!q && !!this.profile && q.uid !== this.profile;
    if (switched) {
      this.up = this.down = this.proxy = this.billed = 0;
      this.rows.clear();
      this.rates.clear();
      this.disconnect();
    }
    const key = q ? [q.uid, q.updated, q.used, q.total].join(':') : '';
    const changed = !!q && key !== this.baseline;
    if (q) {
      this.profile = q.uid;
      if (changed) {
        this.sinceUpdate = 0;
        this.baseline = key;
      }
    }
    const prev = this.previous;
    this.previous = { sample, at };
    const seconds = prev ? (at - prev.at) / 1000 : 0;
    const up = prev ? sample.uploadTotal - prev.sample.uploadTotal : 0;
    const down = prev ? sample.downloadTotal - prev.sample.downloadTotal : 0;
    // Rebaseline after a core reset, sleep, or an unavailable controller.
    const valid = !!prev && seconds > 0 && seconds < 10 && up >= 0 && down >= 0;
    if (valid) {
      this.up += up;
      this.down += down;
      const old = new Map(prev.sample.connections?.map((c) => [c.id, c]));
      for (const c of sample.connections ?? []) {
        const last = old.get(c.id);
        const sent = Math.max(0, c.upload - (last?.upload ?? 0));
        const received = Math.max(0, c.download - (last?.download ?? 0));
        if (!sent && !received) continue;
        const name = c.metadata.process?.split(/[\\/]/).pop() || '未知进程';
        const key = name.toLowerCase();
        const row = this.rows.get(key) ?? { name, up: 0, down: 0, proxy: 0, billed: 0 };
        row.up += sent;
        row.down += received;
        if (c.route === 'proxy') {
          const rate = c.multiplier ?? 1;
          const label = c.multiplier == null ? '未标 · 1×' : rate + '×';
          const cost = (sent + received) * rate;
          this.rates.set(label, (this.rates.get(label) ?? 0) + cost);
          this.billed += cost;
          row.billed += cost;
          if (q && !changed) this.sinceUpdate += cost;
          this.proxy += sent + received;
          row.proxy += sent + received;
        }
        this.rows.set(key, row);
      }
    }
    return {
      up: valid ? up / seconds : null,
      down: valid ? down / seconds : null,
      sent: this.up,
      received: this.down,
      proxy: this.proxy,
      billed: this.billed,
      rates: Array.from(this.rates, ([label, cost]) => ({ label, cost })).sort(
        (a, b) => b.cost - a.cost,
      ),
      quota: q
        ? {
            ...q,
            remaining: Math.max(0, q.total - q.used),
            estimate: Math.max(0, q.total - q.used - this.sinceUpdate),
          }
        : null,
      core: sample.uploadTotal + sample.downloadTotal,
      rows: Array.from(this.rows.values(), (r) => ({ ...r })).sort(
        (a, b) => b.down + b.up - a.down - a.up,
      ),
    };
  }
}
