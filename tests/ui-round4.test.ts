import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { activeGameLaunchStates, trackLaunchState } from '../shared/launchTracking.ts';

const root = fileURLToPath(new URL('..', import.meta.url));
const read = (rel: string) => readFileSync(join(root, rel), 'utf8');

function walk(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) walk(full, out);
    else out.push(full);
  }
  return out;
}

test('强制结束在启动准备阶段就出现，并能取消 launching 状态', () => {
  const state = { launchState: null, launchStates: {}, launchingVersionId: '', launchingFolder: '' } as any;
  trackLaunchState(state, { status: 'launching', text: '正在准备启动…', versionId: 'a', folder: 'D:/mc', launchId: 'l1' });
  assert.equal(activeGameLaunchStates(state.launchStates).length, 1);
  trackLaunchState(state, { status: 'waiting-window', text: '等窗口', versionId: 'a', folder: 'D:/mc', launchId: 'l1' });
  assert.equal(activeGameLaunchStates(state.launchStates).length, 1);
  trackLaunchState(state, { status: 'exited', text: '已取消启动', versionId: 'a', folder: 'D:/mc', launchId: 'l1', intentionalStop: true, cancelledLaunch: true });
  assert.equal(activeGameLaunchStates(state.launchStates).length, 0);

  const dock = read('src/components/ModernDock.vue');
  assert.match(dock, /const cancelled = result\.cancelled \?\? 0/);
  assert.match(dock, /取消 \$\{cancelled\} 个启动/);
  const app = read('src/App.vue');
  assert.match(app, /if \(!s\.cancelledLaunch\)/);
  assert.match(app, /s\.cancelledLaunch \|\| s\.intentionalStop/);
});

test('后端 killAll：取消令牌、进程树强杀、恢复的孤儿进程都覆盖', () => {
  const rs = read('src-tauri/src/launch.rs');
  assert.match(rs, /launch_cancels: Mutex<HashMap<String, Arc<AtomicBool>>>/);
  assert.match(rs, /fn deadline\.check|fn is_cancelled/);
  assert.match(rs, /if e == "已取消启动"/);
  assert.match(rs, /cancelledLaunch": true/);
  assert.match(rs, /orphan_pid: Mutex<Option<u32>>/);
  assert.match(rs, /fn ensure_orphan_session/);
  assert.match(rs, /let _ = crate::platform::kill_tree\(proc\.pid\)/);
  assert.match(rs, /let _ = crate::platform::kill_tree\(pid\)/);
  assert.match(rs, /"cancelled": cancelled/);
  assert.match(rs, /deadline\.check\(\)\?;\s*\n\s*\/\/ g\) 启动进程/);
  assert.match(rs, /if deadline\.is_cancelled\(\) \{\s*\n\s*let _ = hard_stop\(&proc, FORCE_STOP_MS\);/);
});

test('版本筛选改成可输入 + 下拉复合控件，接入社区搜索与详情', () => {
  const combo = read('src/components/VersionCombo.vue');
  for (const token of ['role="combobox"', 'aria-autocomplete="list"', 'role="listbox"', 'ArrowDown', 'ArrowUp', 'Escape', 'Enter', 'vc-clear', '没有匹配的版本', 'type="text"']) {
    assert.ok(combo.includes(token), `VersionCombo 缺少 ${token}`);
  }
  assert.match(combo, /keyboardMoved/);
  const page = read('src/pages/CommunityPage.vue');
  assert.match(page, /import VersionCombo/);
  assert.match(page, /<VersionCombo[\s\S]*?v-model="mcVersion"/);
  assert.match(page, /<VersionCombo[\s\S]*?v-model="detailVersion"/);
  assert.match(page, /badge: '当前实例'|'当前实例', 'current'/);
  assert.match(page, /'正式版', 'release'/);
  assert.match(page, /'快照', 'snapshot'/);
  // 全仓静态守卫：除注释外不得出现浏览器原生 <select>/<option>/datalist
  const files = walk(join(root, 'src')).filter((f) => /\.(vue|ts|js|html)$/.test(f) && !f.endsWith('SelectMenu.vue'));
  const offenders: string[] = [];
  for (const file of files) {
    const text = readFileSync(file, 'utf8');
    if (/<select[\s>]|<\/select>|<option[\s>]|<datalist[\s>]|createElement\(['"]select/.test(text)) offenders.push(file);
  }
  assert.deepEqual(offenders, [], `仍有原生下拉：${offenders.join(', ')}`);
});

test('实例世界/路径修复：传 GameInstance（含 folder）、真实图标、存档图标 data URL、世界地图按 folder 定位', () => {
  const modal = read('src/components/lab/seed-map/SeedMapWorldImportModal.vue');
  assert.match(modal, /get_instance_worlds\(instance\)/);
  assert.doesNotMatch(modal, /get_instance_worlds\(instance\.id\)/);
  assert.match(modal, /get_full_path\(instance\)/);
  assert.match(modal, /:icon-url="instance\.icon_url"/);
  assert.match(modal, /:icon-url="selectedInstance\.icon_url"/);
  assert.match(modal, /seed-import-back/);
  assert.doesNotMatch(modal, /<Button type="quiet" size="2xs" @click="backToInstances"/);

  const shim = read('src/lab/instance.ts');
  assert.match(shim, /versionIconUrl\(version\) \|\| '\/loaders\/grass\.png'/);
  assert.match(shim, /icon_url: versionIconUrl/);
  assert.match(shim, /folder: version\.folder/);
  assert.match(shim, /startsWith\('data:'\)/);
  assert.match(shim, /instanceId: id,\s*\n\s*\.\.\.\(folder \? \{ folder \} : \{\}\)/);
  const icon = read('src/lab/ui/InstanceIcon.vue');
  assert.match(icon, /':icon-url'|iconUrl\?: string/);
  assert.match(icon, /\/loaders\/grass\.png/);
  assert.doesNotMatch(icon, /initial/);

  const sp = read('src-tauri/src/schematic_preview.rs');
  assert.match(sp, /fn instance_full_path_in/);
  assert.match(sp, /data:image\/png;base64/);
  assert.match(sp, /fn arg_folder/);
  const wm = read('src-tauri/src/world_map.rs');
  assert.match(wm, /folder: Option<String>/);
  assert.match(wm, /instance_full_path_in\(app, instance_id, folder\)/);
  const world = read('src/features/WorldMapWorkspace.vue');
  assert.match(world, /folder: currentInstance\.value\?\.folder|const folder = currentInstance\.value\?\.folder/);
  assert.doesNotMatch(world, /实例中心/);
  assert.match(world, /去版本页/);
});

test('投影 / 录像 / 截图：实例选项完整、全部实例跨文件夹、投影页 PCL 式点行多选无复选框', () => {
  const page = read('src/pages/ProjectionsPage.vue');
  assert.match(page, /useSweepSelect/);
  assert.match(page, /import ProjectionThumb/);
  assert.match(page, /<ProjectionThumb :id="e\.id" :source="thumbSource\(e\)"/);
  assert.match(page, /const thumbSource = \(e: ProjectionEntry\): SchematicPreviewSource \| null =>/);
  assert.match(page, /class="res-row"/);
  assert.match(page, /res-batch/);
  assert.doesNotMatch(page, /type="checkbox"/);
  assert.doesNotMatch(page, /分发到实例/);
  assert.match(page, /定位文件/);
  assert.match(page, /结构工坊/);
  assert.match(page, /当前实例/);
  assert.match(page, /全部实例/);
  assert.match(page, /ResourcePathChip/);

  const proj = read('src-tauri/src/projections.rs');
  assert.match(proj, /仅「当前实例」视图限制在选定实例所在文件夹/);
  assert.match(proj, /if scope == "instance" \{\s*\n\s*let active = target_folder/);
  assert.match(proj, /if scope != "instance" \{\s*\n\s*sources\.push\(Source/);
  assert.match(proj, /实例选择器选项必须始终完整/);

  const rec = read('src-tauri/src/recordings.rs');
  assert.match(rec, /实例选择器需要完整列表/);
  assert.match(rec, /scope == "folder" \|\| scope == "all"/);
  const shot = read('src-tauri/src/screenshots.rs');
  assert.match(shot, /先登记实例，保证「当前实例」视图下实例选择器也有完整选项/);
  assert.match(shot, /仅「当前实例」视图限定在选定实例所在文件夹/);
});