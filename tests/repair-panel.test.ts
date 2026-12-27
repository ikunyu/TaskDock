// @vitest-environment jsdom
import { mount, flushPromises } from '@vue/test-utils';
import { expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import RepairGroup from '../src/components/RepairGroup.vue';
import type { Source } from '../src/domain/repair';
import { task, snapshot } from './fixtures';
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

it('requires explicit removal, resets on changing the keeper and confirms the exact preview', async () => {
  const tasks = [task({ id: 'a' }), task({ id: 'b' })];
  const group = tasks.map<Source>((t) => ({
    key: 's:' + t.id,
    title: t.title,
    start: t.plannedDate!,
    active: true,
    continues: true,
    missingDate: false,
    current: t.id,
    pending: [t.id],
    template: null,
    rule: { frequency: 'daily', interval: 1, monthDay: null, weekdays: [], until: null },
  }));
  const view = { snapshot: snapshot(7, tasks), epoch: 2, today: '2026-10-28', groups: [group] };
  const panel = mount(RepairGroup, {
    props: { view, group, tasks: new Map(tasks.map((t) => [t.id, t])), disabled: false },
    attachTo: document.body,
  });
  try {
    await panel.get('summary').trigger('click');
    expect(panel.find('button').exists()).toBe(false);
    await panel.get('input[type=checkbox]').setValue(true);
    expect(panel.text()).toContain('移除 1 条待办');
    await panel.findAll('input[type=radio]')[1]!.setValue(true);
    expect(panel.find('button').exists()).toBe(false);
    await panel.get('input[type=checkbox]').setValue(true);
    await panel.get('button').trigger('click');
    expect(invoke).not.toHaveBeenCalled();
    vi.mocked(invoke).mockResolvedValueOnce('safety.db');
    document.querySelector<HTMLButtonElement>('.button-danger')!.click();
    await flushPromises();
    expect(invoke).toHaveBeenCalledExactlyOnceWith('repair_recurrences', {
      request: {
        epoch: 2,
        today: view.today,
        revision: 7,
        tidy: false,
        confirmed: true,
        keep: 's:b',
        remove: ['s:a'],
        expectedRules: ['s:a'],
        expectedTasks: ['a'],
      },
    });
    expect(panel.emitted('done')).toEqual([['safety.db']]);
  } finally {
    panel.unmount();
  }
});
