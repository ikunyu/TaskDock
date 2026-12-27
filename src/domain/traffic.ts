export interface TrafficView {
  online: boolean | null;
  up: number | null;
  down: number | null;
  sent: number;
  received: number;
  billed: number;
  quota: { updated: number; expire: number | null; used: number; total: number } | null;
  estimated: number;
  expired: boolean;
  saved: boolean;
  core: number;
  appsSince: number | null;
  page: number;
  pages: number;
  rows: {
    name: string;
    up: number;
    down: number;
    proxy: number;
    proxyUp: number;
    billed: number;
  }[];
  rates: Record<string, number>;
}

export function volume(bytes: number) {
  let i = 0;
  while (bytes >= 1024 && i < 4) {
    bytes /= 1024;
    i++;
  }
  return bytes.toFixed(i && bytes < 100 ? 1 : 0) + ' ' + ['B', 'KiB', 'MiB', 'GiB', 'TiB'][i];
}

// Keep sub-GiB changes visible on larger plans, even above 100 GiB.
export function usage(bytes: number) {
  return bytes < 2 ** 30 ? volume(bytes) : (bytes / 2 ** 30).toFixed(2) + ' GiB';
}

export function allowance(stats: TrafficView) {
  if (!stats.quota?.total || stats.expired) return null;
  const total = stats.quota.total;
  const left = Math.max(0, total - stats.estimated);
  const usedPercent = Math.min(100, Math.max(0, (stats.estimated / total) * 100));
  return { total, left, usedPercent };
}
