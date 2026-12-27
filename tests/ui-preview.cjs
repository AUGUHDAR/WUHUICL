/* 新 UI 浏览器自查：用 Tauri IPC mock 驱动真实构建产物，逐页截图并收集控制台错误。
   用法：node tests/ui-preview.cjs [baseUrl] */
const path = require('node:path');
const fs = require('node:fs');
let chromium;
try { ({ chromium } = require('playwright-core')); } catch { ({ chromium } = require('D:/Cache/wuhuicl-v7-test/node_modules/playwright-core')); }

const BASE = process.argv[2] || 'http://127.0.0.1:5199';
const OUT = path.resolve(__dirname, '..', 'docs-ui-shots');
fs.mkdirSync(OUT, { recursive: true });

const FOLDER = 'D:\\Games\\MC';
const SETTINGS = {
  gameDir: FOLDER, folders: [{ path: FOLDER, name: '默认文件夹', isDefault: true }], activeFolder: FOLDER,
  javaPath: '', javaAuto: true, javaCustom: [], javaHidden: [], memoryMB: 4096, memoryAuto: true,
  jvmArgs: '', resolution: { width: 1280, height: 720, mode: 'windowed', fullscreen: false },
  mirror: 'bmclapi', downloadThreads: 16, downloadSpeedKBps: 0, defaultIsolation: true, reduceMotion: false,
  memTrimOnMinimize: true, keepGlassWhenUnfocused: false, msClientId: '00000000-0000-0000-0000-000000000000',
  theme: 'transparent', custom: { colors: {}, layout: {} }, disabledFeatures: [], favoriteVersions: ['1.21.4-fabric'],
  homeLayout: { main: [], side: [] }, splashAnimation: 'tiles', splashFaceSource: 'default', splashFacePath: '',
  logoFaceSource: 'default', logoFacePath: '', topbarMotto: '',
  background: { mode: 'none', color: '#1b2437', image: '', opacity: 0.5, blur: 0, fit: 'crop' },
  launchThumbnail: { image: '', fit: 'crop', mode: 'animation', animation: { speed: 1, dwellSeconds: 9.5 } },
  skinEditorPalette: { custom: [], recent: [], color: '#000000', alpha: 1 },
  ui: { dock: ['home', 'game', 'mods', 'friends', 'skins'], scene: 2, palette: true },
  closeAfterLaunch: false, configVersion: 1
};
const ACCOUNT = { id: 'acc-offline', type: 'offline', username: 'wuhui', uuid: '00000000000000000000000000000001' };
const VERSIONS = [
  { id: '1.21.4-fabric', mcVersion: '1.21.4', loader: 'fabric', loaderVersion: '0.16.10', isolated: true, folder: FOLDER },
  { id: '1.20.1-forge-47.3.0', mcVersion: '1.20.1', loader: 'forge', loaderVersion: '47.3.0', isolated: true, folder: FOLDER },
  { id: '1.21.4', mcVersion: '1.21.4', isolated: false, folder: FOLDER }
];
const CATALOG = [
  { id: '1.21.4', type: 'release', url: '' }, { id: '1.21.3', type: 'release', url: '' }, { id: '1.20.1', type: 'release', url: '' }
];
const SERVERS = [
  { id: 's1', name: 'VoxCraft 生存服', address: 'play.voxcraft.example', favorite: true, versionId: '1.21.4-fabric', folder: FOLDER },
  { id: 's2', name: 'Hypixel', address: 'mc.hypixel.net' }
];
const MODS = [
  { fileName: 'fabric-api-0.114.0.jar', name: 'Fabric API', version: '0.114.0', sha1: 'a', locked: false },
  { fileName: 'sodium-fabric-0.6.5.jar', name: 'Sodium', version: '0.6.5', sha1: 'b', locked: false },
  { fileName: 'lithium-fabric-0.14.0.jar.disabled', name: 'Lithium', version: '0.14.0', sha1: 'c', locked: false }
];
const SKIN = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==';

const mockSource = `(() => {
  const SETTINGS = ${JSON.stringify(SETTINGS)};
  const ACCOUNT = ${JSON.stringify(ACCOUNT)};
  const VERSIONS = ${JSON.stringify(VERSIONS)};
  const CATALOG = ${JSON.stringify(CATALOG)};
  const SERVERS = ${JSON.stringify(SERVERS)};
  const MODS = ${JSON.stringify(MODS)};
  const SKIN = ${JSON.stringify(SKIN)};
  const listeners = new Map();
  let cbId = 1;
  const calls = [];
  window.__mockCalls = calls;
  const ok = (v) => Promise.resolve(v);
  const settingsNow = () => JSON.parse(JSON.stringify(SETTINGS));
  function mockSearch(q) {
    return { hits: [], total: 0, page: 1, pageSize: 20, source: (q && q.source) || 'modrinth', kind: (q && q.kind) || 'mod' };
  }
  function dispatch(channel, args) {
    calls.push([channel, args]);
    switch (channel) {
      case 'settings:get': return settingsNow();
      case 'settings:set': {
        const patch = args[0] || {};
        for (const k of Object.keys(patch)) SETTINGS[k] = patch[k];
        return settingsNow();
      }
      case 'app:systemInfo': return { platform: 'win32', arch: 'x86_64', osName: 'Windows 11', osVersion: '10.0.26100', cpuName: 'Mock CPU', memoryTotalMB: 32768, memoryFreeMB: 16384, totalMemoryMB: 32768, freeMemoryMB: 16384, launcherVersion: '1.0.0' };
      case 'accounts:list': return [ACCOUNT];
      case 'accounts:selected': return ACCOUNT;
      case 'accounts:addOffline': { const a = { ...ACCOUNT, id: 'acc-' + Date.now(), username: args[0] || 'Steve' }; return a; }
      case 'versions:installed': return VERSIONS;
      case 'game:checkMinecraft2Shell': return { versionKey: '1.21.4', state: 'protected', requiresConfirmation: false, acknowledged: true, title: '', message: '' };
      case 'game:killAll': return { stopped: 1, errors: [] };
      case 'versions:catalog': return { versions: CATALOG, checkedAt: Date.now(), stale: false };
      case 'versions:manifest': return CATALOG;
      case 'folders:list': return { folders: SETTINGS.folders, active: SETTINGS.activeFolder };
      case 'launchStats:heatmap': return {};
      case 'exitHistory:list': return [];
      case 'java:list': case 'java:refresh': return [{ path: 'C:\\\\Program Files\\\\Java\\\\jdk-21\\\\bin\\\\javaw.exe', version: '21.0.4', major: 21, arch: 'x64', source: 'auto', vendor: 'Eclipse Adoptium', hidden: false }];
      case 'java:cancelScan': return true;
      case 'servers:list': return SERVERS;
      case 'servers:ping': return { online: true, players: '12/64', motd: 'VoxCraft', version: '1.21.4', favicon: '/skins/steve.png', latencyMs: 42 };
      case 'servers:syncFromDat': return { list: SERVERS, targets: VERSIONS, added: 0, updated: 0, errors: [] };
      case 'skin:profile': return { username: ACCOUNT.username, skins: [], capes: [] };
      case 'skin:history': return [];
      case 'skin:avatar': return SKIN;
      case 'mods:catalogAt': return MODS;
      case 'mods:supplementalList': case 'seedmap:profiles': case 'seedmap:findFeatures': case 'seedmap:renderTile': case 'schempreview:listWorlds': case 'voxlink:tickets:poll': return [];
      case 'mods:iconsAt': case 'mods:icons': {
        const names = args[0] || [];
        return Array.isArray(names) ? names.map(() => null) : {};
      }
      case 'fs:list': {
        const rel = args[0] || '';
        if (rel.split('/').pop() === 'mods' || rel === 'mods') return [
          { name: 'fabric-api-0.114.0.jar', size: 2100000, isDir: false, mtime: Date.now() - 3600000 * 5 },
          { name: 'sodium-fabric-0.6.5.jar', size: 1180000, isDir: false, mtime: Date.now() - 3600000 * 26 },
          { name: 'lithium-fabric-0.14.0.jar.disabled', size: 790000, isDir: false, mtime: Date.now() - 86400000 }
        ];
        if (rel.split('/').pop() === 'resourcepacks') return [
          { name: 'vanilla-tweaks.zip', size: 5400000, isDir: false, mtime: Date.now() - 7200000 }
        ];
        if (rel.split('/').pop() === 'shaderpacks') return [
          { name: 'ComplementaryReimagined.zip', size: 8800000, isDir: false, mtime: Date.now() - 7200000 }
        ];
        return [
          { name: 'saves', size: 0, isDir: true, mtime: 0 },
          { name: 'mods', size: 0, isDir: true, mtime: 0 },
          { name: 'options.txt', size: 1200, isDir: false, mtime: 0 }
        ];
      }
      case 'fs:remove': case 'fs:toggleDisable': return [
        { name: 'fabric-api-0.114.0.jar', size: 100, isDir: false, mtime: 0 },
        { name: 'sodium-fabric-0.6.5.jar', size: 100, isDir: false, mtime: 0 }
      ];
      case 'fs:path': return 'C:\\\\Games\\\\MC\\\\' + (args[0] || '');
      case 'mods:setLockedAt': return true;
      case 'community:search': return mockSearch(args[0]);
      case 'community:project': return { source: 'modrinth', projectId: args[1], slug: 'sodium', title: 'Sodium', author: 'CaffeineMC', description: '现代渲染优化', iconUrl: '', downloads: 12000000, updatedAt: '2026-12-01', categories: ['优化'] };
      case 'community:files': return [];
      case 'feedback:meta': return { kinds: [{ key: 'bug', name: '问题反馈', color: '#e05555', logMode: 'optional' }, { key: 'idea', name: '功能建议', color: '#4a7dfc', logMode: 'none' }], statuses: [{ key: 'open', name: '处理中', color: '#4a7dfc' }, { key: 'done', name: '已完成', color: '#2f9e6b' }], loggedIn: false, identity: null, tickets: 0 };
      case 'feedback:issues:list': return { issues: [], total: 0 };
      case 'screenshots:list': return { entries: [], warnings: [], library: '', instances: [], total: 0, page: 1, pageSize: 40 };
      case 'recordings:list': return { entries: [], warnings: [], library: '', instances: [] };
      case 'projections:list': return { entries: [], warnings: [], library: '', instances: [] };
      case 'update:check': return { ok: true, hasUpdate: false };
      case 'update:listReleases': return [];
      case 'update:getState': return null;
      case 'update:listPending': return null;
      case 'voxlink:status': return { state: 'idle', running: false };
      case 'tc:status': return { state: 'idle', running: false };
      case 'frp:status': return { state: 'idle', running: false };
      case 'frp:nodes': return { nodes: [], tunnels: [] };
      case 'plugins:list': return [];
      default: return null;
    }
  }
  window.__TAURI_INTERNALS__ = {
    invoke: (cmd, args) => {
      if (cmd === 'app_platform') return ok('win32');
      if (cmd === 'ipc_invoke') {
        try { return ok(dispatch(args.channel, args.args || [])); } catch (e) { return Promise.reject(String(e)); }
      }
      if (cmd === 'ipc_send') { try { dispatch(args.channel, args.args || []); } catch {} return ok(null); }
      if (cmd === 'plugin:event|listen') return ok(cbId++);
      if (cmd === 'plugin:event|unlisten') return ok(null);
      if (cmd === 'plugin:window|is_maximized') return ok(false);
      if (cmd === 'plugin:window|is_focused') return ok(true);
      return ok(null);
    },
    transformCallback: (cb) => { const id = cbId++; listeners.set(id, cb); return id; },
    unregisterCallback: (id) => { listeners.delete(id); },
    convertFileSrc: (p) => p
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
})();`;

(async () => {
  const browser = await chromium.launch({
    executablePath: 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
    headless: true,
    args: ['--use-gl=swiftshader', '--enable-webgl', '--ignore-gpu-blocklist', '--disable-gpu-sandbox']
  });
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
  const errors = [];
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  page.on('pageerror', (e) => errors.push('PAGEERROR: ' + e.message));
  await page.addInitScript(mockSource);
  await page.goto(BASE, { waitUntil: 'networkidle' });
  await page.waitForTimeout(1200);
  await page.addStyleTag({ content: '.toasts,.toast{display:none!important}' });
  // 关闭可能弹出的更新提示
  const shots = [];
  const snap = async (name) => {
    await page.waitForTimeout(450);
    const file = path.join(OUT, name + '.png');
    await page.screenshot({ path: file });
    shots.push(name);
  };
  await snap('home');

  // 点开更多面板，收集可点路由
  await page.locator('.md-dock .md-item', { hasText: '更多' }).first().click().catch(() => {});
  await page.waitForTimeout(500);
  await snap('more');
  const moreTexts = await page.evaluate(() => Array.from(document.querySelectorAll('.md-more-item')).map((el) => el.textContent.trim()).filter(Boolean));
  console.log('more items:', moreTexts.join(','));

  const routeKeys = ['home', 'game', 'game-download', 'mods', 'packs', 'shaders', 'community', 'projections', 'seedmap', 'worldmap', 'recordings', 'screenshots', 'skins', 'accounts', 'friends', 'servers', 'feedback', 'settings'];
  const LABELS = { home: '首页', game: '版本', 'game-download': '下载新版本', mods: '模组管理', packs: '资源包', shaders: '光影', community: '社区资源', projections: '投影', seedmap: '种子地图', worldmap: '世界地图', recordings: '录像', screenshots: '截图', skins: '皮肤', accounts: '账号', friends: '联机房间', servers: '服务器', feedback: '反馈与建议', settings: '设置' };
  for (const key of routeKeys) {
    if (key === 'home') continue;
    const label = LABELS[key];
    await page.keyboard.press('Escape');
    const dockItem = page.locator('.md-dock .md-item', { hasText: label }).first();
    if (await dockItem.count()) {
      await dockItem.click().catch(() => {});
    } else {
      if (!(await page.locator('.md-more-wrap').count())) {
        const more = page.locator('.md-dock .md-item', { hasText: '更多' }).first();
        if (await more.count()) await more.click().catch(() => {});
        await page.waitForTimeout(250);
      }
      const item = page.locator('.md-more-item', { hasText: label }).first();
      if (await item.count()) await item.click().catch(() => {});
      else console.log('MISSING more item:', key);
    }
    await snap(key);
    const text = await page.evaluate(() => document.querySelector('.modern-content')?.innerText?.slice(0, 90)?.replace(/\\n/g, ' ') || '');
    console.log(key, '=>', text);
  }
  // 投影页 3D 工坊弹层
  await page.keyboard.press('Escape');
  if (!(await page.locator('.md-more-wrap').count())) {
    await page.locator('.md-dock .md-item', { hasText: '更多' }).first().click().catch(() => {});
    await page.waitForTimeout(250);
  }
  await page.locator('.md-more-item', { hasText: '投影' }).first().click().catch(() => {});
  await page.waitForTimeout(500);
  await page.locator('.pg-actions .pg-btn', { hasText: '3D 工坊' }).first().click().catch(() => {});
  await page.waitForTimeout(1800);
  await snap('workshop');
  console.log('WORKSHOP:', await page.evaluate(() => document.querySelector('.workshop-modal')?.innerText?.slice(0, 120)?.replace(/\\n/g, ' ') || 'MISSING'));

  // 动效验收：关闭工坊 → 首页共享元素 → 点版本 → 等 Dock 高亮胶囊滑到位 → 打开 Ctrl K
  await page.locator('.workshop-bar .pg-btn').click().catch(() => {});
  await page.waitForTimeout(420);
  await page.locator('.md-dock .md-item[data-dock-key="home"]').click().catch(() => {});
  await page.waitForTimeout(520);
  await page.locator('.mh-hero-actions .mh-btn', { hasText: '版本设置' }).click().catch(() => {});
  await page.waitForTimeout(240);
  const sharedVersion = await page.evaluate(() => ({
    ghost: !!document.querySelector('.ui-shared-ghost'),
    target: !!document.querySelector('[data-shared-target="version-icon"]'),
    targetOpacity: document.querySelector('[data-shared-target="version-icon"]')?.style?.opacity ?? ''
  }));
  await page.screenshot({ path: path.join(OUT, 'shared-version.png') });
  console.log('MOTION_SHARED_VERSION:', JSON.stringify(sharedVersion));
  await page.waitForTimeout(650);
  const sharedVersionEnd = await page.evaluate(() => ({
    ghost: !!document.querySelector('.ui-shared-ghost'),
    targetOpacity: document.querySelector('[data-shared-target="version-icon"]')?.style?.opacity ?? ''
  }));
  console.log('MOTION_SHARED_VERSION_END:', JSON.stringify(sharedVersionEnd));

  await page.locator('.md-dock .md-item[data-dock-key="home"]').click().catch(() => {});
  await page.waitForTimeout(520);
  await page.locator('.mh-skin-pills button', { hasText: '换肤' }).click().catch(() => {});
  await page.waitForTimeout(240);
  const sharedSkin = await page.evaluate(() => ({
    ghost: !!document.querySelector('.ui-shared-ghost'),
    target: !!document.querySelector('[data-shared-target="skin-stage"]'),
    targetOpacity: document.querySelector('[data-shared-target="skin-stage"]')?.style?.opacity ?? ''
  }));
  await page.screenshot({ path: path.join(OUT, 'shared-skin.png') });
  console.log('MOTION_SHARED_SKIN:', JSON.stringify(sharedSkin));
  await page.waitForTimeout(650);
  const sharedSkinEnd = await page.evaluate(() => ({
    ghost: !!document.querySelector('.ui-shared-ghost'),
    targetOpacity: document.querySelector('[data-shared-target="skin-stage"]')?.style?.opacity ?? ''
  }));
  console.log('MOTION_SHARED_SKIN_END:', JSON.stringify(sharedSkinEnd));

  // 分段标签滑动胶囊：进设置页切换 st-tabs 并量位置
  await page.locator('.md-dock .md-item', { hasText: '更多' }).first().click().catch(() => {});
  await page.waitForTimeout(260);
  await page.locator('.md-more-item', { hasText: '设置' }).first().click().catch(() => {});
  await page.waitForTimeout(520);
  const tabBefore = await page.evaluate(() => {
    const host = document.querySelector('.st-tabs');
    const pill = host?.querySelector('.ui-tab-pill');
    const on = host?.querySelector('button.on');
    if (!host || !pill || !on) return { ok: false };
    const p = pill.getBoundingClientRect(); const b = on.getBoundingClientRect();
    return { ok: true, dx: Math.abs((p.left + p.width / 2) - (b.left + b.width / 2)), dy: Math.abs((p.top + p.height / 2) - (b.top + b.height / 2)) };
  });
  await page.locator('.st-tabs button', { hasText: '游戏' }).first().click().catch(() => {});
  await page.waitForTimeout(620);
  const tabAfter = await page.evaluate(() => {
    const host = document.querySelector('.st-tabs');
    const pill = host?.querySelector('.ui-tab-pill');
    const on = host?.querySelector('button.on');
    if (!host || !pill || !on) return { ok: false };
    const p = pill.getBoundingClientRect(); const b = on.getBoundingClientRect();
    return { ok: true, dx: Math.abs((p.left + p.width / 2) - (b.left + b.width / 2)), dy: Math.abs((p.top + p.height / 2) - (b.top + b.height / 2)) };
  });
  console.log('MOTION_TAB_PILL:', JSON.stringify({ before: tabBefore, after: tabAfter }));

  await page.locator('.md-dock .md-item[data-dock-key="game"]').click().catch(() => {});
  await page.waitForTimeout(520);
  const dockDelta = await page.evaluate(() => {
    const a = document.querySelector('.md-indicator')?.getBoundingClientRect();
    const b = document.querySelector('.md-dock .md-item[data-dock-key="game"]')?.getBoundingClientRect();
    if (!a || !b || a.width < 10) return 999;
    return Math.abs((a.left + a.width / 2) - (b.left + b.width / 2));
  });
  console.log('MOTION_DOCK_DELTA:', dockDelta.toFixed(2));

  // 按压手感：按下迅速缩到 ~0.945，松手用弹簧回弹
  const favBtn = page.locator('.mv-row .mv-ico-btn').first();
  if (await favBtn.count()) {
    const box = await favBtn.boundingBox();
    if (box) {
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await page.mouse.down();
      await page.waitForTimeout(90);
      const downScale = await favBtn.evaluate((el) => getComputedStyle(el).scale);
      await page.mouse.up();
      const release = [];
      for (const wait of [35, 35, 35, 45, 70, 100]) {
        await page.waitForTimeout(wait);
        release.push(await favBtn.evaluate((el) => getComputedStyle(el).scale));
      }
      console.log('MOTION_PRESS:', JSON.stringify({ downScale, release }));
    }
  }
  await page.keyboard.press('Control+k');
  await page.waitForTimeout(420);
  const palette = await page.evaluate(() => {
    const p = document.querySelector('.mp-panel');
    if (!p) return { ok: false };
    const cs = getComputedStyle(p);
    return { ok: true, opacity: Number(cs.opacity), rows: document.querySelectorAll('.mp-row').length };
  });
  console.log('MOTION_PALETTE:', JSON.stringify(palette));
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.waitForTimeout(80);
  const reduced = await page.evaluate(() => {
    const ind = document.querySelector('.md-indicator');
    return ind ? getComputedStyle(ind).transitionDuration : 'none';
  });
  console.log('MOTION_REDUCED:', reduced);
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await page.keyboard.press('Escape');
  console.log('CALLS:', await page.evaluate(() => Array.from(new Set(window.__mockCalls.map((c) => c[0]))).join(',')));
  console.log('ERRORS:', errors.slice(0, 20).join(' | '));
  await browser.close();
})();