import { computed } from 'vue';
import { saveSettings } from './api';
import { store, toast } from './store';
import { DEFAULT_DOCK_KEYS, normalizeDockKeys } from './uiRoutes';
import type { UiPreferences } from '@shared/types';

export const uiPrefs = computed<Required<UiPreferences>>(() => {
  const raw = store.settings?.ui;
  const scene = typeof raw?.scene === 'number' && Number.isFinite(raw.scene) ? Math.max(0, Math.floor(raw.scene)) : 2;
  return {
    dock: normalizeDockKeys(raw?.dock),
    scene,
    palette: raw?.palette !== false
  };
});

export async function saveUiPrefs(patch: Partial<UiPreferences>): Promise<void> {
  const next: UiPreferences = { ...uiPrefs.value, ...patch };
  if (patch.dock !== undefined) next.dock = normalizeDockKeys(patch.dock);
  if (next.scene !== undefined) next.scene = Math.max(0, Math.floor(Number(next.scene) || 0));
  try {
    store.settings = await saveSettings({ ui: next });
  } catch (e) {
    toast('保存界面偏好失败：' + (e instanceof Error ? e.message : String(e)), 'error');
    throw e;
  }
}

export function resetDockPrefs(): Promise<void> {
  return saveUiPrefs({ dock: [...DEFAULT_DOCK_KEYS] });
}