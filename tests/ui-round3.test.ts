import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const read = (rel: string) => readFileSync(join(ROOT, rel), 'utf8');

test('首页「编辑」不再触发皮肤卡共享元素幽灵层，幽灵层也永远低于弹窗', () => {
  const home = read('src/pages/HomePage.vue');
  assert.match(home, /function openSkins\(edit = false\)/);
  assert.match(home, /if \(edit\) \{[\s\S]*?cancelSharedTransition\(\)[\s\S]*?sessionStorage\.setItem\('wuhuicl\.skins\.edit', '1'\)/);
  assert.match(home, /else \{\s*beginSharedTransition\(document\.querySelector\('\.mh-skin'\)/);
  const motion = read('src/sharedMotion.ts');
  assert.match(motion, /skin-editor-mask, \.modal-mask, \.ud-mask, \.cm-detail-mask/);
  const css = read('src/ui-motion.css');
  assert.match(css, /\.ui-shared-ghost \{[\s\S]*?z-index: 1250;/);
  assert.doesNotMatch(css, /\.ui-shared-ghost \{[^}]*z-index: 9000/);
  const editor = read('src/components/SkinEditor.vue');
  assert.match(editor, /@keyframes editor-pop/);
  assert.match(editor, /prefers-reduced-motion/);
});

test('皮肤编辑器 7 个视角各有专属图标，不再复用立方体图标', () => {
  const icon = read('src/components/SkinViewIcon.vue');
  for (const name of ['front', 'back', 'left', 'right', 'top', 'bottom', 'reset']) {
    assert.ok(icon.includes(`name === '${name}'`) || (name === 'left' || name === 'right') && /name === 'left' \|\| name === 'right'/.test(icon) || name === 'reset' && /v-else class="skin-view-icon"/.test(icon), `缺少视角图标 ${name}`);
  }
  assert.ok((icon.match(/<svg/g) || []).length >= 6, '每个方向应单独绘制 SVG');
  assert.match(icon, /viewBox="0 0 24 24"/);
  assert.match(icon, /translate\(24 0\) scale\(-1 1\)/, '左侧应为右侧镜像，且鼻尖朝向对应方向');
  assert.doesNotMatch(icon, /name="cube"|UiGlyph/);
  const editor = read('src/components/SkinEditor.vue');
  assert.match(editor, /import SkinViewIcon from '\.\/SkinViewIcon\.vue'/);
  assert.match(editor, /<SkinViewIcon :name="view\.key" \/>/);
  assert.match(editor, /<SkinViewIcon name="reset" \/>/);
  assert.doesNotMatch(editor, /<UiGlyph name="cube" \/><span>\{\{ view\.name \}\}<\/span>/);
  assert.match(editor, /key: 'front' as const/);
  assert.match(editor, /key: 'bottom' as const/);
});

test('社区搜索改为 PCL 式版本 / 加载器 / 来源 / 排序筛选，可重置条件', () => {
  const page = read('src/pages/CommunityPage.vue');
  assert.doesNotMatch(page, /只筛当前版本|filterVersion/);
  for (const token of ['名称', '来源', '版本', '加载器', '排序', '重置条件', 'VERSION_OPTIONS', 'LOADER_OPTIONS', 'resetFilters', 'loadCatalog', 'getVersionCatalog']) {
    assert.ok(page.includes(token), `社区筛选缺少 ${token}`);
  }
  assert.match(page, /const VERSION_OPTIONS = computed/);
  assert.match(page, /push\(cur\.mcVersion, '当前实例', 'current'\)/);
  assert.match(page, /push\(v\.id, '正式版', 'release'\)/);
  assert.match(page, /<VersionCombo/);
  assert.match(page, /const usesLoader = computed\(\(\) => kind\.value === 'mod' \|\| kind\.value === 'modpack'\)/);
  assert.match(page, /v-if="usesLoader" class="cm-field"/);
  assert.match(page, /mcVersion: mcVersion\.value \|\| undefined/);
  assert.match(page, /loader: usesLoader\.value && loader\.value \? loader\.value : undefined/);
  assert.match(page, /cacheGet<RemoteVersion\[\]>\('versions:catalog', 30 \* 60_000\)/);
  assert.match(page, /cacheSet\('versions:catalog', list, true\)/);
  assert.match(page, /function resetFilters\(\)[\s\S]*?mcVersion\.value = instanceVersion\(\)[\s\S]*?loader\.value = usesLoader\.value \? instanceLoader\(\) : ''/);
  const css = read('src/ui-modern.css');
  assert.match(css, /\.cm-filter-grid \{/);
  assert.match(css, /\.cm-field > span \{/);
  assert.match(css, /html\.ui-modern \.cm-field \.select-menu-btn\.pg-select \{ width: 100%; \}/);
});

test('社区资源详情改为居中弹窗（PCL 风格项目信息 + 文件列表），不再用右侧栏', () => {
  const page = read('src/pages/CommunityPage.vue');
  assert.doesNotMatch(page, /cm-drawer|class="drawer"|name="drawer"/);
  for (const token of ['cm-detail-mask', 'cm-detail', 'role="dialog"', 'aria-modal="true"', 'cm-detail-close', 'cm-detail-scroll', 'cm-detail-info', 'cm-detail-actions', 'cm-detail-filters', 'cm-file-tags', 'cm-file-sk', 'cm-detail-empty', 'showFileVersion', 'clearDetailFilters', 'openExternal', 'openMcmod', 'copyName', 'onDetailKeydown']) {
    assert.ok(page.includes(token), `详情弹窗缺少 ${token}`);
  }
  assert.match(page, /class="cm-detail-mask"[^>]*@mousedown\.self="closeDetail"/);
  assert.match(page, /function showFileVersion[\s\S]*?a !== b/);
  assert.match(page, /打开项目页/);
  assert.match(page, /转到 MC 百科/);
  assert.match(page, /复制名称/);
  assert.match(page, /没有匹配的文件/);
  assert.match(page, /清除筛选/);
  assert.match(page, /function closeDetail\(\)[\s\S]*?target\?\.focus\?\.\(\{ preventScroll: true \}\)/);
  const css = read('src/ui-modern.css');
  assert.match(css, /\.cm-detail-mask \{[\s\S]*?z-index: var\(--z-modal, 1300\)[\s\S]*?align-items: center; justify-content: center/);
  assert.match(css, /\.cm-detail \{[\s\S]*?width: min\(920px, 100%\); height: min\(760px, 100%\)/);
  assert.match(css, /\.cm-detail-scroll \{[^}]*overflow-y: auto/);
  assert.match(css, /\.cm-modal-enter-from \.cm-detail/);
  assert.doesNotMatch(css, /\.cm-drawer\s*\{/);
  assert.match(css, /@media \(max-width: 720px\)[\s\S]*?\.cm-detail/);
});