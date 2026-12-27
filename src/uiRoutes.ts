/** 新 UI 页面注册表：底部栏、更多面板、命令面板与设置页共用同一份，避免各写一套。 */
export const ROUTE_ICONS: Record<string, string> = {
  home: '<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V21h14V9.5"/><path d="M9 21v-6h6v6"/>',
  game: '<rect x="2" y="7" width="20" height="11" rx="5.5"/><path d="M7.5 10.8v3.4M5.8 12.5h3.4"/><circle cx="15.6" cy="11.9" r=".7" fill="currentColor" stroke="none"/><circle cx="18" cy="13.6" r=".7" fill="currentColor" stroke="none"/>',
  'game-download': '<path d="M12 4v12M7 11l5 5 5-5"/><path d="M4 20h16"/>',
  mods: '<path d="M4 7a2 2 0 0 1 2-2h4l2 2h6a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2Z"/><path d="M4 11h16"/>',
  packs: '<path d="m12 3 8 4.5v9L12 21l-8-4.5v-9Z"/><path d="m4 7.5 8 4.5 8-4.5M12 12v9"/>',
  shaders: '<rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="m4 17 5-4 4 3 3-2 4 3"/>',
  projections: '<path d="M4 5h16v14H4Z"/><path d="M4 10h16M10 10v9"/>',
  seedmap: '<circle cx="12" cy="12" r="9"/><path d="m15.5 8.5-2 5-5 2 2-5Z"/>',
  worldmap: '<path d="M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2Z"/><path d="M9 4v14M15 6v14"/>',
  recordings: '<rect x="3" y="6" width="13" height="12" rx="2.5"/><path d="m16 10 5-3v10l-5-3Z"/>',
  screenshots: '<rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="m4 17 5-4 4 3 3-2 4 3"/>',
  community: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a13.5 13.5 0 0 1 0 18"/><path d="M12 3a13.5 13.5 0 0 0 0 18"/>',
  skins: '<path d="m9 4-6 3 2 5 3-1v9h8v-9l3 1 2-5-6-3a3 3 0 0 1-6 0Z"/>',
  accounts: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
  friends: '<circle cx="8" cy="8" r="3"/><path d="M2 21v-3a6 6 0 0 1 12 0v3M16 5a3 3 0 0 1 0 6M18 15a5 5 0 0 1 4 5"/>',
  servers: '<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5h.01M7 16.5h.01"/>',
  feedback: '<path d="M21 11.5a8.4 8.4 0 0 1-9 8.4 8.9 8.9 0 0 1-3.8-.8L3 20l1-4.5a8.2 8.2 0 0 1-1-4 8.4 8.4 0 0 1 8.5-8.5A8.4 8.4 0 0 1 21 11.5Z"/><path d="M9 10.5h6M9 14h4"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06-.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/>',
  more: '<rect x="4" y="4" width="6" height="6" rx="1.6"/><rect x="14" y="4" width="6" height="6" rx="1.6"/><rect x="4" y="14" width="6" height="6" rx="1.6"/><rect x="14" y="14" width="6" height="6" rx="1.6"/>'
};

export type RouteGroup = '核心' | '内容' | '社区' | '联机' | '系统';

export interface RouteMeta {
  key: string;
  label: string;
  group: RouteGroup;
  desc: string;
}

export const ROUTES: RouteMeta[] = [
  { key: 'home', label: '首页', group: '核心', desc: '当前版本、继续玩与 3D 皮肤' },
  { key: 'game', label: '版本', group: '核心', desc: '已安装版本与启动' },
  { key: 'game-download', label: '下载新版本', group: '核心', desc: '下载原版与加载器版本、导入整合包' },
  { key: 'mods', label: '模组管理', group: '内容', desc: '启停、删除、导入模组' },
  { key: 'packs', label: '资源包', group: '内容', desc: '管理资源包与启停' },
  { key: 'shaders', label: '光影', group: '内容', desc: '管理光影包' },
  { key: 'community', label: '社区资源', group: '社区', desc: '搜索 Modrinth / CurseForge 并下载' },
  { key: 'projections', label: '投影', group: '内容', desc: '管理投影文件与转换' },
  { key: 'seedmap', label: '种子地图', group: '内容', desc: '查看种子结构与生物群系' },
  { key: 'worldmap', label: '世界地图', group: '内容', desc: '渲染存档地图' },
  { key: 'recordings', label: '录像', group: '内容', desc: '收集与整理回放录像' },
  { key: 'screenshots', label: '截图', group: '内容', desc: '浏览和导出游戏截图' },
  { key: 'skins', label: '皮肤', group: '社区', desc: '换肤、披风与 3D 预览' },
  { key: 'accounts', label: '账号', group: '社区', desc: '正版、离线与外置登录' },
  { key: 'friends', label: '联机房间', group: '联机', desc: 'VoxLink、陶瓦与樱花穿透' },
  { key: 'servers', label: '服务器', group: '联机', desc: '收藏与一键进入服务器' },
  { key: 'feedback', label: '反馈与建议', group: '系统', desc: '提交问题与查看进度' },
  { key: 'settings', label: '设置', group: '系统', desc: '外观、底部栏、内存、Java、下载' }
];

export const ROUTE_MAP: Record<string, RouteMeta> = Object.fromEntries(ROUTES.map((r) => [r.key, r]));
export const ALL_ROUTE_KEYS = ROUTES.map((r) => r.key);
export const DEFAULT_DOCK_KEYS = ['home', 'game', 'mods', 'friends', 'skins'];

/** 归一化底部栏配置：只保留有效页面、去重、保序；空或非法时回退默认五项。 */
export function normalizeDockKeys(input: unknown): string[] {
  if (!Array.isArray(input)) return [...DEFAULT_DOCK_KEYS];
  const out: string[] = [];
  for (const raw of input) {
    if (typeof raw !== 'string') continue;
    if (!ROUTE_MAP[raw] || out.includes(raw)) continue;
    out.push(raw);
    if (out.length >= 14) break;
  }
  return out.length ? out : [...DEFAULT_DOCK_KEYS];
}

export function routeLabel(key: string): string {
  return ROUTE_MAP[key]?.label || key;
}

export function dockDisplayMode(count: number): 'icon' | 'full' {
  return count > 5 ? 'icon' : 'full';
}

export function routesByGroup(exclude: string[] = []): Array<{ title: RouteGroup; items: RouteMeta[] }> {
  const groups: RouteGroup[] = ['核心', '内容', '社区', '联机', '系统'];
  return groups
    .map((title) => ({ title, items: ROUTES.filter((r) => r.group === title && !exclude.includes(r.key)) }))
    .filter((g) => g.items.length > 0);
}

export function matchRouteQuery(query: string): RouteMeta[] {
  const q = query.trim().toLowerCase();
  if (!q) return ROUTES;
  return ROUTES.filter((r) => `${r.label} ${r.desc} ${r.key}`.toLowerCase().includes(q));
}

export interface SettingsActionMeta {
  key: string;
  label: string;
  desc: string;
  tab: string;
}

/** 命令面板里的设置直达项：把「设置里改内存」这类口语直接落到对应页签。 */
export const SETTINGS_ACTIONS: SettingsActionMeta[] = [
  { key: 'appearance', label: '设置 · 外观', desc: '背景、主视觉与动效', tab: 'appearance' },
  { key: 'dock', label: '设置 · 底部栏', desc: '底部栏页面与顺序', tab: 'dock' },
  { key: 'game', label: '设置 · 游戏与内存', desc: '内存滑块、窗口与启动', tab: 'game' },
  { key: 'java', label: '设置 · Java', desc: 'Java 运行时管理', tab: 'java' },
  { key: 'folder', label: '设置 · 文件夹', desc: '游戏文件夹', tab: 'folder' },
  { key: 'download', label: '设置 · 下载', desc: '下载源、并发与限速', tab: 'download' },
  { key: 'update', label: '设置 · 更新', desc: '检查更新与历史版本', tab: 'update' },
  { key: 'about', label: '设置 · 关于', desc: '版本信息与重置', tab: 'about' }
];

export function matchSettingsActions(query: string, limit = 6): SettingsActionMeta[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  return SETTINGS_ACTIONS.filter((a) => `${a.label} ${a.desc}`.toLowerCase().includes(q)).slice(0, limit);
}