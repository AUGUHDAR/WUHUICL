import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';

const root = fileURLToPath(new URL('..', import.meta.url));
const read = (rel: string) => readFileSync(join(root, rel), 'utf8');

test('社区详情版本与加载器筛选同一行，窄屏才折行', () => {
  const css = read('src/ui-modern.css');
  assert.match(css, /\.cm-detail-filters \{ display: flex; align-items: center; gap: 10px; flex-wrap: nowrap; flex: none; \}/);
  assert.match(css, /html\.ui-modern \.cm-detail-filters \.version-combo \{ width: 196px; flex: 0 1 196px; min-width: 148px; \}/);
  assert.match(css, /\.cm-detail-filters \.select-menu-btn \{ min-width: 112px; \}/);
  assert.match(css, /@media \(max-width: 720px\)[\s\S]*?\.cm-detail-filters \{ flex-wrap: wrap; width: 100%; \}/);
});

test('全站现代控件焦点改为圆角柔光环，禁用系统直角 outline', () => {
  const css = read('src/ui-modern.css');
  assert.match(css, /html\.ui-modern :is\(input, textarea, select, button, a, summary, \[role="button"\], \[tabindex\]\):focus-visible \{\s*outline: none !important;/);
  assert.match(css, /html\.ui-modern :is\(button, \[role="button"\], \.select-menu-btn, \.vc-clear, \.vc-chevron\):focus-visible \{\s*box-shadow: 0 0 0 3px rgba\(var\(--m-accent-rgb/);
  assert.match(css, /html\.ui-modern :is\(input, textarea\):not\(\.pg-input\):not\(\.vc-input\):not\(\.pg-search input\)/);
  assert.match(css, /\.res-row:focus-visible \{ outline: none !important; box-shadow: inset 0 0 0 2px var\(--m-accent\); \}/);
  assert.doesNotMatch(css, /\.pg-select:focus, \.pg-input:focus \{[^}]*outline: 2px/);
});

test('设置页 / 版本设置 / 详情弹窗间距统一放大', () => {
  const css = read('src/ui-modern.css');
  assert.match(css, /\.pg \{ display: flex; flex-direction: column; gap: 18px;/);
  assert.match(css, /\.pg-field \{ display: flex; flex-direction: column; gap: 7px; margin-bottom: 14px; \}/);
  assert.match(css, /\.st-layout \{ display: grid; grid-template-columns: 164px minmax\(0, 1fr\); gap: 20px;/);
  assert.match(css, /\.st-content \{ display: flex; flex-direction: column; gap: 16px; min-width: 0; \}/);
  assert.match(css, /\.st-card \{ padding: 20px 22px 18px; \}/);
  assert.match(css, /\.st-switch-row \{ display: flex; align-items: center; justify-content: space-between; gap: 18px; padding: 14px 0 15px;/);
  assert.match(css, /\.st-switch-row \+ \.pg-field,\s*\.st-switch-row \+ \.st-row,\s*\.st-switch-row \+ \.st-mem \{ margin-top: 14px; \}/);
  assert.match(css, /\.cm-detail-scroll \{ flex: 1; min-height: 0; overflow-y: auto; padding: 18px 24px 24px; display: flex; flex-direction: column; gap: 16px; \}/);
  const mem = read('src/components/MemoryControl.vue');
  assert.match(mem, /\.mem-control \{ display: flex; flex-direction: column; gap: 10px; \}/);
  const vs = read('src/components/VersionSettingsModal.vue');
  assert.match(vs, /\.vs-pane \{ display: flex; flex-direction: column; gap: 16px; \}/);
  assert.match(vs, /\.vs-section \{ display: flex; flex-direction: column; gap: 12px; padding: 18px 20px;/);
});

test('SelectMenu 在可滚动弹窗中展开不会被连带滚动立刻收起', () => {
  const menu = read('src/components/SelectMenu.vue');
  assert.match(menu, /只滚动浮层自身/);
  assert.match(menu, /openedAt = performance\.now\(\)/);
  assert.match(menu, /performance\.now\(\) - openedAt < 180/);
  assert.doesNotMatch(menu, /item\?\.scrollIntoView\(\{ block: 'nearest' \}\)/);
});