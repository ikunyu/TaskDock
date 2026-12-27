import { expect, it } from 'vitest';
import { aligned, preview, compare, type Source, type Inspection } from '../src/domain/repair';
const keep: Source = {
  key: 's:a',
  title: 'fixture',
  start: '2024-01-31',
  active: true,
  continues: true,
  missingDate: false,
  rule: { frequency: 'monthly', interval: 1, monthDay: 31, weekdays: [], until: '2024-03-31' },
  pending: ['old', 'now', 'future'],
  current: 'now',
  template: null,
};
it('matches months with short ends and checks stop dates', () => {
  expect(aligned(keep, '2024-02-29')).toBe(true);
  expect(aligned(keep, '2024-04-30')).toBe(false);
});
it('checks Monday based week intervals across ids', () => {
  const a: Source = {
    ...keep,
    rule: { ...keep.rule!, frequency: 'weekly', weekdays: [0], interval: 2 },
  };
  expect(aligned(a, '2024-02-05')).toBe(false);
  expect(compare(a, { ...keep, key: 't:b', start: '2024-02-12', rule: null }, new Map())).toContain(
    '日期符合周期',
  );
});
it('only selects explicitly checked sources and protects the current cycle', () => {
  const view = { snapshot: { revision: 1 }, today: '2024-02-29', epoch: 1 } as Inspection;
  expect(preview(view, keep, [], false).expectedTasks).toEqual([]);
  const p = preview(
    view,
    keep,
    [
      { ...keep, key: 's:b', pending: [] },
      { ...keep, key: 't:c', active: false, pending: ['c'] },
    ],
    true,
  );
  expect(p.expectedRules).toEqual(['s:b']);
  expect(p.expectedTasks).toEqual(['c', 'old', 'future']);
});
