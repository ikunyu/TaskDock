import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import './styles/capsule.css';

interface Notice {
  key: string;
  title: string;
  single: boolean;
  theme: string;
}
const task = document.querySelector<HTMLButtonElement>('#task')!;
const surface = document.querySelector('main')!;
let key = '';
let busy = false;
let collapse: number | undefined;
async function act(action: string) {
  if (!key || busy) return;
  const resize = action === 'expand' || action === 'fold';
  const current = key;
  if (!resize) busy = true;
  try {
    await invoke('capsule_action', { key: current, action });
    if (current === key && resize) surface.classList.toggle('open', action === 'expand');
  } catch {
    if (current === key) task.textContent = '操作未完成，点击查看提醒中心';
  } finally {
    if (!resize) busy = false;
  }
}
surface.addEventListener('mouseenter', () => {
  clearTimeout(collapse);
  void act('expand');
});
surface.addEventListener('mouseleave', () => {
  collapse = window.setTimeout(() => void act('fold'), 240);
});
for (const button of document.querySelectorAll<HTMLButtonElement>('[data-action]')) {
  button.onclick = () => void act(button.dataset.action!);
}
void listen<Notice>('capsule-notice', ({ payload }) => {
  if (busy) return;
  if (key !== payload.key) {
    clearTimeout(collapse);
    surface.classList.remove('open');
    key = payload.key;
    task.textContent = payload.title;
    task.title = payload.title;
    surface.dataset.theme = payload.theme;
    surface.classList.toggle('batch', !payload.single);
  }
  void act('show');
});
