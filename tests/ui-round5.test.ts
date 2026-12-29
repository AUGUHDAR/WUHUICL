import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';

const root = fileURLToPath(new URL('..', import.meta.url));
const read = (rel: string) => readFileSync(join(root, rel), 'utf8');

test('反馈详情复用居中弹窗（不再引用已删除的侧栏 cm-mask/cm-drawer）', () => {
  const page = read('src/pages/FeedbackPage.vue');
  assert.match(page, /class="cm-detail-mask"/);
  assert.match(page, /class="cm-detail fb-detail"/);
  assert.match(page, /role="dialog"/);
  assert.match(page, /aria-modal="true"/);
  assert.match(page, /function closeDetail\(\)/);
  assert.match(page, /function onDetailKey\(/);
  assert.match(page, /@mousedown\.self="closeDetail"/);
  assert.match(page, /@click="openDetail\(it\.num\)"/);
  assert.doesNotMatch(page, /cm-drawer|class="cm-mask"/);
});

test('投影工坊竖向 Y 轴滑块不再被 motionEnhance 套上横向 ui-range 样式', () => {
  const motion = read('src/motionEnhance.ts');
  assert.match(motion, /input\[type="range"\]:not\(\.schematic-layer-slider\):not\(\[data-range-custom\]\)/);
  const workshop = read('src/features/SchematicWorkshopWorkspace.vue');
  assert.match(workshop, /const layerFillPct = computed/);
  assert.match(workshop, /'--layer-fill': `\$\{layerFillPct\}%`/);
  assert.match(workshop, /linear-gradient\(\s*0deg,\s*var\(--m-accent-press/);
  assert.match(workshop, /\.schematic-layer-slider::-webkit-slider-thumb/);
  assert.match(workshop, /appearance: textfield/);
});

test('记录上次关闭游戏时的窗口分辨率（后端观察 + 全局/版本设置套用）', () => {
  const types = read('shared/types.ts');
  assert.match(types, /lastGameWindow\?: \{ width: number; height: number; at\?: string \}/);
  const rs = read('src-tauri/src/launch.rs');
  assert.match(rs, /let latest_any_size: Arc<Mutex<Option<\(i64, i64\)>>>/);
  assert.match(rs, /fn commit_last_game_window_size/);
  assert.match(rs, /"lastGameWindow":/);
  assert.match(rs, /fn read_owned_game_window_any/);
  assert.match(rs, /fn read_owned_game_window_any_win/);
  assert.match(rs, /fn valid_game_window_size/);
  assert.match(rs, /sampled_any\.or\(sampled_windowed\)/);
  assert.match(rs, /fn last_game_window_size_validation_accepts_windowed_and_fullscreen_bounds/);
  // 观察线程不能只在自动记忆开关打开时才启动
  assert.doesNotMatch(rs, /if remember_window \{\s*let stop = watcher_stop/);

  const settings = read('src/pages/SettingsPage.vue');
  assert.match(settings, /const lastGameWindow = computed/);
  assert.match(settings, /function applyLastGameWindow\(\)/);
  assert.match(settings, /上次关闭游戏时的分辨率/);
  assert.match(settings, /自动使用上次关闭时的窗口大小/);
  assert.match(settings, /setKey\('rememberGameWindowSize'/);
  assert.match(settings, /getSettings\(\)\.then\(\(s\) => \{ if \(s\) store\.settings = s; \}\)/);

  const modal = read('src/components/VersionSettingsModal.vue');
  assert.match(modal, /const lastGameWindow = computed/);
  assert.match(modal, /function applyLastGameWindow\(\)/);
  assert.match(modal, /套用为窗口尺寸/);
  assert.match(modal, /上次关闭游戏时：/);
});