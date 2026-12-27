import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, existsSync, readdirSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const SRC = join(ROOT, 'src');
const read = (rel: string) => readFileSync(join(ROOT, rel), 'utf8');

function walk(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}

test('全项目不再使用浏览器原生 select，全部走自绘 SelectMenu', () => {
  const files = walk(SRC).filter((f) => /\.(vue|ts)$/.test(f));
  const offenders: string[] = [];
  for (const f of files) {
    if (f.endsWith('SelectMenu.vue')) continue;
    const text = readFileSync(f, 'utf8');
    const match = text.match(/<select(\s|>)/);
    if (match) offenders.push(relative(ROOT, f));
  }
  assert.deepEqual(offenders, [], `仍有原生 <select>：${offenders.join(', ')}`);
  for (const rel of [
    'src/pages/CommunityPage.vue',
    'src/pages/DownloadPage.vue',
    'src/pages/SettingsPage.vue',
    'src/pages/ResourcesPage.vue',
    'src/pages/FeedbackPage.vue',
    'src/pages/AccountsPage.vue',
    'src/pages/ServersPage.vue',
    'src/pages/ScreenshotsPage.vue',
    'src/pages/ProjectionsPage.vue',
    'src/pages/RecordingsPage.vue'
  ]) {
    assert.match(read(rel), /SelectMenu/, `${rel} 应使用 SelectMenu`);
  }
});

test('资源页改为 PCL 式点行多选 + 按住拖动连选，不靠复选框', () => {
  const page = read('src/pages/ResourcesPage.vue');
  assert.match(page, /useSweepSelect/);
  assert.match(page, /data-sweep-key/);
  assert.match(page, /aria-multiselectable/);
  assert.match(page, /toggleSelectAll/);
  assert.match(page, /batchSetEnabled/);
  assert.match(page, /batchRemove/);
  assert.doesNotMatch(page, /type="checkbox"/);
  const sweep = read('src/composables/sweepSelect.ts');
  assert.match(sweep, /closest\?*\.?\('button, a, input/);
});

test('社区页：切分类清空旧结果 + 骨架屏 + 自动翻页 + 网络缓存', () => {
  const page = read('src/pages/CommunityPage.vue');
  assert.match(page, /IntersectionObserver/);
  assert.match(page, /rootMargin/);
  assert.match(page, /cm-skeleton/);
  assert.match(page, /cacheGet<CommunitySearchPage>/);
  assert.match(page, /cacheSet\(key, r, true\)/);
  assert.match(page, /cachedFetch\(projectKey/);
  assert.match(page, /cachedFetch\(filesKey/);
  assert.match(page, /items\.value = \[\]/);
  assert.match(page, /pickKind/);
  assert.doesNotMatch(page, />\s*加载更多\s*</);
  const css = read('src/ui-modern.css');
  assert.match(css, /\.cm-sk-block/);
  assert.match(css, /\.cm-skeleton/);
});

test('前端缓存层：fresh 命中、过期仍可读、并发请求去重、失败回退旧值', async () => {
  const store = new Map<string, string>();
  (globalThis as unknown as { localStorage: Storage }).localStorage = {
    get length() { return store.size; },
    key: (i: number) => [...store.keys()][i] ?? null,
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => { store.set(k, v); },
    removeItem: (k: string) => { store.delete(k); },
    clear: () => store.clear()
  } as Storage;
  const { cacheGet, cacheSet, cachedFetch } = await import('../src/netCache.ts');
  cacheSet('unit:a', { n: 1 }, true);
  assert.deepEqual(cacheGet<{ n: number }>('unit:a', 60_000)?.value, { n: 1 });
  assert.equal(cacheGet('unit:a', 60_000)?.fresh, true);
  assert.equal(cacheGet('unit:a', -1)?.fresh, false);
  // 并发去重：同 key 同一时刻只触发一次 fetcher
  let calls = 0;
  let resolveFetch!: (v: { n: number }) => void;
  const slow = () => { calls += 1; return new Promise<{ n: number }>((res) => { resolveFetch = res; }); };
  const p1 = cachedFetch('unit:dedupe', 60_000, slow, { persist: false, force: true });
  const p2 = cachedFetch('unit:dedupe', 60_000, slow, { persist: false, force: true });
  resolveFetch({ n: 2 });
  const [r1, r2] = await Promise.all([p1, p2]);
  assert.equal(calls, 1);
  assert.equal(r1.value.n, 2);
  assert.equal(r2.value.n, 2);
  // 过期后强制刷新失败：回退到旧缓存而不是抛错
  cacheSet('unit:stale', { ok: true }, false);
  const fallback = await cachedFetch('unit:stale', -1, async () => { throw new Error('offline'); }, { persist: false, force: true });
  assert.deepEqual(fallback.value, { ok: true });
  assert.equal(fallback.stale, true);
});

test('主题：瓷白之外新增雾蓝/暖沙/樱粉/靛青，变量化改造且设置页可选', () => {
  const types = read('shared/types.ts');
  for (const key of ['mist', 'sand', 'sakura', 'indigo']) {
    assert.match(types, new RegExp(`['"]?${key}['"]?: \\{`), `THEME_PRESETS 缺少 ${key}`);
  }
  assert.match(types, /MODERN_THEME_KEYS/);
  const themes = read('src/ui-themes.css');
  for (const key of ['mist', 'sand', 'sakura', 'indigo']) {
    assert.match(themes, new RegExp(`html\\.ui-modern\\[data-theme="${key}"\\]`));
  }
  const main = read('src/main.ts');
  assert.ok(main.indexOf("ui-modern.css") < main.indexOf("ui-themes.css"), '主题包必须在 ui-modern.css 之后加载');
  const settings = read('src/pages/SettingsPage.vue');
  assert.match(settings, /st-theme-card/);
  assert.match(settings, /pickTheme/);
  const modern = read('src/ui-modern.css');
  assert.match(modern, /--m-accent-rgb: 43, 138, 87/);
  // 组件里不再散落旧的绿色硬编码（组件的强调色都由变量提供；var(..., #hex) 兜底与主题色板预览不算）
  const palette = /#(?:2b8a57|246b4b|171b19|5c6660|424c46)/i;
  const leaks = walk(SRC)
    .filter((f) => /\.(vue|css)$/.test(f) && !f.endsWith('ui-modern.css') && !f.endsWith('ui-themes.css') && !f.endsWith('SettingsPage.vue'))
    .filter((f) => palette.test(readFileSync(f, 'utf8').replace(/var\(--[a-z0-9-]+,\s*#[0-9a-f]{3,8}\)/gi, '')))
    .map((f) => relative(ROOT, f));
  assert.deepEqual(leaks, [], `仍有硬编码旧色：${leaks.join(', ')}`);
});

test('更新日志：居中双栏弹窗（左版本列表 / 右版本详情），触发按钮带聚焦与激活态', () => {
  const modal = read('src/components/UpdateNotesModal.vue');
  assert.match(modal, /role="dialog"/);
  assert.match(modal, /aria-modal="true"/);
  assert.match(modal, /upd-ver-list/);
  assert.match(modal, /upd-detail/);
  assert.match(modal, /data-modal-dismiss/);
  assert.match(modal, /selectedVersion/);
  const app = read('src/App.vue');
  assert.match(app, /<UpdateNotesModal v-if="notesOpen"/);
  assert.match(app, /aria-controls="update-notes-dialog"/);
  assert.match(app, /:class="\{ open: notesOpen \}"/);
  assert.match(app, /:class="\{ open: noticeOpen \}"/);
  assert.match(app, /:class="\{ open: dlOpen \}"/);
  assert.match(app, /noticeBtn\.value\?\.focus/);
  assert.match(app, /@click="closeNotices\(\)"/);
  assert.doesNotMatch(app, /latestUpdateNote/);
});

test('每版本独立管理：后端 overrides + 启动应用 + 版本页设置入口 + 弹窗', () => {
  const installer = read('src-tauri/src/installer.rs');
  assert.match(installer, /fn versions_set_overrides/);
  assert.match(installer, /"versions:setOverrides" => Some\(versions_set_overrides/);
  assert.match(installer, /_memoryMB/);
  assert.match(installer, /_jvmArgs/);
  assert.match(installer, /_windowTitle/);
  assert.match(installer, /_customInfo/);
  assert.match(installer, /_extraGameArgs/);
  const versionsRs = read('src-tauri/src/versions.rs');
  for (const key of ['jvmArgs', 'windowTitle', 'customInfo', 'extraGameArgs', 'memoryMB']) {
    assert.ok(versionsRs.includes(`"${key}"`), `versions.rs 缺少读取 ${key}`);
  }
  const launch = read('src-tauri/src/launch.rs');
  assert.match(launch, /set_owned_game_window_title/);
  assert.match(launch, /"version_type": custom_info/);
  assert.match(launch, /_extraGameArgs/);
  assert.match(launch, /_windowTitle/);
  const page = read('src/pages/VersionsPage.vue');
  assert.match(page, /openVersionSettings\(v\)/);
  assert.match(page, /mv-settings-btn/);
  assert.match(page, />\s*设置\s*</);
  const modal = read('src/components/VersionSettingsModal.vue');
  for (const token of ['memoryMB', 'jvmArgs', 'windowTitle', 'customInfo', 'extraGameArgs', 'setVersionJava', 'setVersionResolution', 'setVersionIsolation', 'exportPack', 'exportPackFormats']) {
    assert.ok(modal.includes(token), `版本设置弹窗缺少 ${token}`);
  }
  const types = read('shared/types.ts');
  assert.match(types, /VersionOverridesPatch/);
  assert.match(types, /versionsSetOverrides: 'versions:setOverrides'/);
});

test('每版本管理相关新文件存在', () => {
  for (const rel of ['src/netCache.ts', 'src/ui-themes.css', 'src/components/UpdateNotesModal.vue', 'src/versionSettings.ts', 'src/components/VersionSettingsModal.vue']) {
    assert.ok(existsSync(join(ROOT, rel)), `缺少 ${rel}`);
  }
});