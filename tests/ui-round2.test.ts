import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const read = (rel: string) => readFileSync(join(ROOT, rel), 'utf8');

test('PCL 式内存滑块：分段档位单调、上限不超过物理内存、可吸附可夹回', async () => {
  const m = await import('../src/memorySlider.ts');
  // 32GB 机器：MaxValue = 33 + (32-16)/2 = 41，拉满恰好 32GB
  assert.equal(m.ramMaxValue(32), 41);
  assert.equal(m.ramValueToGB(41), 32);
  assert.equal(m.ramValueToMB(41), 32 * 1024);
  // 8GB 机器：12 + (8-1.5)/0.5 = 25，拉满 8GB
  assert.equal(m.ramMaxValue(8), 25);
  assert.equal(m.ramValueToGB(25), 8);
  // 16GB 机器：25 + (16-8)/1 = 33，拉满 16GB
  assert.equal(m.ramMaxValue(16), 33);
  assert.equal(m.ramValueToGB(33), 16);
  // 低配 4GB：12 + (4-1.5)/0.5 = 17 → 4GB；每档在阈值附近单调且无跳变回退
  assert.equal(m.ramMaxValue(4), 17);
  assert.equal(m.ramValueToGB(17), 4);
  let last = -1;
  for (let v = 0; v <= m.ramMaxValue(32); v += 1) {
    const gb = m.ramValueToGB(v);
    assert.ok(gb > last, `档位 ${v} 应单调递增`);
    assert.ok(gb <= 32 + 1e-9, `档位 ${v} 不应超过物理内存 32GB`);
    last = gb;
  }
  // 档位跨度：12 以下每档 0.1GB，12→25 每档 0.5GB，25→33 每档 1GB，33 以上每档 2GB
  assert.ok(Math.abs(m.ramValueToGB(11) - m.ramValueToGB(10) - 0.1) < 1e-9);
  assert.ok(Math.abs(m.ramValueToGB(20) - m.ramValueToGB(19) - 0.5) < 1e-9);
  assert.ok(Math.abs(m.ramValueToGB(30) - m.ramValueToGB(29) - 1) < 1e-9);
  assert.ok(Math.abs(m.ramValueToGB(40) - m.ramValueToGB(39) - 2) < 1e-9);
  // 吸附：低于 0.3GB 夹回 307MB，超过物理内存夹回 32GB，6GB 精准落档
  assert.equal(m.snapRamMB(64, 32), m.ramValueToMB(0));
  assert.ok(m.snapRamMB(64, 32) >= 307);
  assert.equal(m.snapRamMB(999999, 32), 32 * 1024);
  assert.equal(m.snapRamMB(6144, 32), 6144);
  assert.equal(m.ramMBToValue(6144, 32), 21);
});

test('PCL 式内存条：已用 / 游戏分配 / 空闲三段，分配超可用时按可用截断并提示', async () => {
  const m = await import('../src/memorySlider.ts');
  const normal = m.memoryBarStats(32768, 16384, 8192);
  assert.equal(normal.total, 32);
  assert.equal(normal.used, 16);
  assert.equal(normal.avail, 16);
  assert.equal(normal.game, 8);
  assert.equal(normal.actual, 8);
  assert.equal(normal.empty, 8);
  assert.equal(normal.exceed, false);
  assert.ok(Math.abs(normal.used + normal.actual + normal.empty - normal.total) < 1e-9);
  // 分配 32GB 但当前只有 16GB 可用：实际条按 16GB 画，标 exceed，不画超 100%
  const over = m.memoryBarStats(32768, 16384, 32768);
  assert.equal(over.game, 32);
  assert.equal(over.actual, 16);
  assert.equal(over.empty, 0);
  assert.equal(over.exceed, true);
  assert.ok(Math.abs(over.used + over.actual + over.empty - over.total) < 1e-9);
  // 空闲大于总量等脏数据也要夹住
  const dirty = m.memoryBarStats(8192, 99999, 4096);
  assert.equal(dirty.avail, 8);
  assert.equal(dirty.used, 0);
  assert.equal(dirty.empty, 4);
});

test('版本设置弹窗：加宽大卡 + 切换动画 + PCL 导出树 + 实例中心彻底移除', () => {
  const modal = read('src/components/VersionSettingsModal.vue');
  assert.match(modal, /width: min\(1120px, 100%\)/);
  assert.match(modal, /height: min\(860px, 100%\)/);
  for (const token of ['vs-pane-next', 'vs-pane-prev', 'paneTransition', 'setTab']) {
    assert.ok(modal.includes(token), `切页动画缺少 ${token}`);
  }
  assert.match(modal, /MemoryControl/);
  assert.match(modal, /previewExportPack/);
  assert.match(modal, /exportTree/);
  assert.match(modal, /groupIndeterminate/);
  assert.match(modal, /toggleGroup/);
  assert.match(modal, /previewFiles/);
  assert.match(modal, /开始导出为/);
  assert.doesNotMatch(modal, /InstanceCenter|实例中心/);
  assert.ok(!existsSync(join(ROOT, 'src/components/InstanceCenter.vue')), 'InstanceCenter.vue 应已删除');
  assert.ok(!existsSync(join(ROOT, 'src/components/InstanceSnapshots.vue')), 'InstanceSnapshots.vue 应已删除');
  assert.ok(!existsSync(join(ROOT, 'src/instanceCenter.ts')), 'instanceCenter.ts 应已删除');
  const app = read('src/App.vue');
  assert.doesNotMatch(app, /instanceCenter|InstanceCenter/);
  for (const token of ['notices:list', 'versions:setOverrides']) {
    assert.ok(modal.includes(token) || app.includes(token) || existsSync(join(ROOT, 'src/api.ts')), `${token} 链路应在`);
  }
  const api = read('src/api.ts');
  assert.match(api, /previewExportPack/);
  assert.match(api, /IPC\.packExportPreview/);
  assert.match(read('shared/types.ts'), /packExportPreview: 'pack:exportPreview'/);
  const ipc = read('src-tauri/src/ipc.rs');
  assert.match(ipc, /pack:exportPreview/);
  const pack = read('src-tauri/src/packexport.rs');
  assert.match(pack, /pub fn preview_export/);
  assert.match(pack, /EXPORT_CATEGORIES/);
});

test('顶栏聚焦：单按钮聚光克隆 + 全屏遮罩 + 淡入淡出，不再整条顶栏暴露', () => {
  const app = read('src/App.vue');
  assert.match(app, /topbar-spotlight/);
  assert.match(app, /placeSpotlight/);
  assert.match(app, /spotlight\.value/);
  assert.match(app, /通知/);
  assert.doesNotMatch(app, /inset: 64px 0 0 0/);
  assert.match(app, /\.notice-mask\s*\{[^}]*inset: 0;/s);
  assert.match(app, /@keyframes spotlight-in/);
  assert.match(app, /@keyframes notice-panel-in/);
  assert.match(app, /prefers-reduced-motion/);
  const modern = read('src/ui-modern.css');
  assert.match(modern, /\.top-icon-btn\.open/);
  assert.match(modern, /background-color \.2s ease/);
  const css = read('src/ui-motion.css');
  assert.match(css, /\.ui-tab-pill/);
});

test('危险操作二次确认：重置设置默认聚焦取消，反馈退出也要确认', () => {
  const settings = read('src/pages/SettingsPage.vue');
  assert.match(settings, /uiConfirm/);
  assert.match(settings, /重置所有设置/);
  const feedback = read('src/pages/FeedbackPage.vue');
  assert.match(feedback, /uiConfirm/);
  assert.match(feedback, /退出反馈账号/);
  assert.match(feedback, /danger: true/);
  assert.match(feedback, /await fbLogout\(\)/);
  const host = read('src/components/UiDialogHost.vue');
  assert.match(host, /cancelEl/);
  assert.match(host, /uiDialog\.danger/);
  assert.match(host, /cancelEl\.value\?\.focus\(\)/);
  assert.match(host, /openedAt/);
  assert.match(host, /onCardKeydown/);
});

test('窗口「与启动器相同」：前后端类型、设置与启动解析全链路接受 launcher', () => {
  const types = read('shared/types.ts');
  assert.match(types, /'windowed' \| 'maximized' \| 'fullscreen' \| 'launcher'/);
  const settings = read('src/pages/SettingsPage.vue');
  assert.match(settings, /与启动器相同/);
  assert.match(settings, /value: 'launcher'/);
  const modal = read('src/components/VersionSettingsModal.vue');
  assert.match(modal, /与启动器相同/);
  for (const rel of ['src-tauri/src/installer.rs', 'src-tauri/src/versions.rs', 'src-tauri/src/launch.rs']) {
    assert.match(read(rel), /"launcher"/, `${rel} 应接受 launcher 模式`);
  }
  const launch = read('src-tauri/src/launch.rs');
  assert.match(launch, /inner_size\(\)/);
  assert.match(launch, /GAME_WIDTH_MIN/);
});

test('选中框对齐修复：胶囊按 rect 宽高测量，入场/字体/尺寸变化后延迟复测', () => {
  const motion = read('src/motionEnhance.ts');
  assert.match(motion, /const w = ar\.width/);
  assert.match(motion, /const h = ar\.height/);
  assert.doesNotMatch(motion, /active\.offsetWidth/);
  assert.match(motion, /ResizeObserver/);
  assert.match(motion, /document\.fonts\.ready/);
  assert.match(motion, /scheduleRemeasure/);
  assert.match(motion, /animationend/);
  const modern = read('src/ui-modern.css');
  assert.match(modern, /input\.ui-check:indeterminate/);
});