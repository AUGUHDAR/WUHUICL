import test from 'node:test';
import assert from 'node:assert/strict';
import {
  ALL_ROUTE_KEYS, DEFAULT_DOCK_KEYS, ROUTES, ROUTE_ICONS, ROUTE_MAP,
  dockDisplayMode, matchRouteQuery, matchSettingsActions, normalizeDockKeys, routesByGroup
} from '../src/uiRoutes.ts';

test('每个路由都有图标与元信息，key 不重复', () => {
  assert.equal(new Set(ALL_ROUTE_KEYS).size, ALL_ROUTE_KEYS.length);
  for (const r of ROUTES) {
    assert.ok(ROUTE_ICONS[r.key], `missing icon: ${r.key}`);
    assert.ok(r.label && r.desc);
  }
  assert.deepEqual(DEFAULT_DOCK_KEYS, ['home', 'game', 'mods', 'friends', 'skins']);
  for (const k of DEFAULT_DOCK_KEYS) assert.ok(ROUTE_MAP[k]);
});

test('normalizeDockKeys 过滤非法项、去重保序、空回退默认', () => {
  assert.deepEqual(normalizeDockKeys(undefined), DEFAULT_DOCK_KEYS);
  assert.deepEqual(normalizeDockKeys([]), DEFAULT_DOCK_KEYS);
  assert.deepEqual(normalizeDockKeys(['mods', 'bogus', 'mods', 7, 'worldmap']), ['mods', 'worldmap']);
  const many = normalizeDockKeys([...ALL_ROUTE_KEYS, ...ALL_ROUTE_KEYS]);
  assert.ok(many.length <= 14);
  assert.deepEqual(many, ALL_ROUTE_KEYS.slice(0, 14));
  const huge = normalizeDockKeys([...ALL_ROUTE_KEYS, ...ALL_ROUTE_KEYS]);
  assert.ok(huge.length <= 14);
});

test('底部栏默认 5 项显示文字，超过 5 项自动收成图标', () => {
  assert.equal(dockDisplayMode(5), 'full');
  assert.equal(dockDisplayMode(6), 'icon');
  assert.equal(dockDisplayMode(12), 'icon');
});

test('更多面板按组列出且能排除已在底部栏的页面', () => {
  const groups = routesByGroup(DEFAULT_DOCK_KEYS);
  const keys = groups.flatMap((g) => g.items.map((i) => i.key));
  for (const k of DEFAULT_DOCK_KEYS) assert.ok(!keys.includes(k));
  assert.ok(keys.includes('settings') && keys.includes('community') && keys.includes('servers'));
  assert.deepEqual(groups.map((g) => g.title), ['核心', '内容', '社区', '联机', '系统']);
});

test('命令面板搜索能匹配中文名、描述与路由 key', () => {
  assert.ok(matchRouteQuery('内存').some((r) => r.key === 'settings'));
  assert.ok(matchRouteQuery('服务器').some((r) => r.key === 'servers'));
  assert.ok(matchRouteQuery('skins').some((r) => r.key === 'skins'));
  assert.equal(matchRouteQuery('不存在的页面xyz').length, 0);
});

test('命令面板能直接把口语搜索落到设置页签', () => {
  assert.equal(matchSettingsActions('').length, 0);
  const mem = matchSettingsActions('内存');
  assert.ok(mem.some((a) => a.tab === 'game'));
  const java = matchSettingsActions('java');
  assert.ok(java.some((a) => a.tab === 'java'));
  const dock = matchSettingsActions('底部栏');
  assert.ok(dock.some((a) => a.tab === 'dock'));
  assert.equal(matchSettingsActions('不存在的东西xyz').length, 0);
  assert.ok(matchSettingsActions('设置', 3).length <= 3);
});