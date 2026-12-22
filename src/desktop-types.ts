export const frostedOpacityLimit = 55;

export interface DesktopSettings {
  textOpacity: number;
  snapEdges: boolean;
  snapGap: number;
  frosted: boolean;
  alwaysAbove: boolean;
  alertMode: number;
  alertSeconds: number;
  widgetOpacity: number;
  widgetFontSize: number;
  widgetCompactFontSize: number;
  widgetDateFontSize: number;
  widgetWeekFontSize: number;
  widgetWeekDateFontSize: number;
  widgetTopmost: boolean;
  widgetLocked: boolean;
  widgetVisible: boolean;
  shortcut: string;
  autostart: boolean;
  closeBehavior: 'hide' | 'exit';
}
export interface DesktopRuntimeStatus {
  ready: boolean;
  effectiveShortcut: string | null;
  autostartEnabled: boolean | null;
  warnings: string[];
}
export const defaultDesktopSettings = (): DesktopSettings => ({
  textOpacity: 100,
  snapEdges: true,
  snapGap: 8,
  frosted: false,
  alwaysAbove: false,
  alertMode: 0,
  alertSeconds: 12,
  widgetOpacity: 100,
  widgetFontSize: 13,
  widgetCompactFontSize: 14,
  widgetDateFontSize: 10,
  widgetWeekFontSize: 15,
  widgetWeekDateFontSize: 10,
  widgetTopmost: false,
  widgetLocked: false,
  widgetVisible: false,
  shortcut: 'Ctrl+Alt+T',
  autostart: false,
  closeBehavior: 'hide',
});

export const widgetFontOptions = [
  { key: 'widgetFontSize', label: '展开任务', min: 10, max: 20, defaultValue: 13 },
  { key: 'widgetCompactFontSize', label: '收起任务', min: 10, max: 24, defaultValue: 14 },
  { key: 'widgetDateFontSize', label: '任务日期 / 时间', min: 8, max: 18, defaultValue: 10 },
  {
    key: 'widgetWeekFontSize',
    label: '分组标题（今日 / 未来）',
    min: 10,
    max: 26,
    defaultValue: 15,
  },
] as const;
