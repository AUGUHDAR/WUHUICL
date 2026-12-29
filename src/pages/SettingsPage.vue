<script setup lang="ts">
import { uiConfirm, uiPrompt } from '../uiDialog';
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue';
import {
  addCustomJava, cancelJavaScan, checkUpdate, errText, getSettings, getSystemInfo, hideJava, importBackground,
  importBackgroundMulti, listFolders, listJava, listUpdateReleases, openGameFolder, pickAddJava,
  refreshJava, removeFolder, renameFolder, resetBackground, resetSettingsToDefaults, saveSettings,
  scanFolder, selectDir, setActiveFolder, setDefaultFolder, setDownloadFolder
} from '../api';
import { managedImageUrl } from '../managedAssets';
import { builtInLaunchImages } from '../launchImages';
import { refreshInstalled, store, toast } from '../store';
import SelectMenu from '../components/SelectMenu.vue';
import MemoryControl from '../components/MemoryControl.vue';
import { snapRamMB } from '../memorySlider';
import { resetDockPrefs, saveUiPrefs, uiPrefs } from '../uiPrefs';
import { ALL_ROUTE_KEYS, DEFAULT_DOCK_KEYS, ROUTE_ICONS, ROUTE_MAP, routeLabel } from '../uiRoutes';
import type { GameFolder, JavaInfo, Settings, SystemInfo, ThemeName } from '@shared/types';

type Tab = 'appearance' | 'dock' | 'game' | 'java' | 'folder' | 'download' | 'update' | 'about';
const appVersion = __APP_VERSION__;
const TABS: Array<{ key: Tab; label: string }> = [
  { key: 'appearance', label: '外观' },
  { key: 'dock', label: '底部栏' },
  { key: 'game', label: '游戏' },
  { key: 'java', label: 'Java' },
  { key: 'folder', label: '文件夹' },
  { key: 'download', label: '下载' },
  { key: 'update', label: '更新' },
  { key: 'about', label: '关于' }
];
const storedTab = (sessionStorage.getItem('wuhuicl.settings.tab') || localStorage.getItem('wuhuicl.settings.tab') || '') as Tab;
const initialTab: Tab = TABS.some((t) => t.key === storedTab) ? storedTab : store.settingsSection === 'memory' ? 'game' : store.settingsSection === 'java' ? 'java' : store.settingsSection === 'downloads' ? 'download' : 'appearance';
const tab = ref<Tab>(initialTab);
watch(tab, (v) => {
  try { sessionStorage.setItem('wuhuicl.settings.tab', v); localStorage.setItem('wuhuicl.settings.tab', v); } catch { /* ignore */ }
});

const settings = computed(() => store.settings);
const bg = computed(() => settings.value?.background);
const sys = ref<SystemInfo | null>(null);
const javas = ref<JavaInfo[]>([]);
const BG_FIT_OPTIONS = [
  { value: 'crop', label: '等比裁切' },
  { value: 'fill', label: '拉伸填充' },
  { value: 'fit', label: '完整适应' }
];
const BG_SWITCH_OPTIONS = [
  { value: 'off', label: '固定第一张' },
  { value: 'order', label: '按顺序' },
  { value: 'random', label: '随机' }
];
const WINDOW_MODE_OPTIONS = [
  { value: 'windowed', label: '窗口' },
  { value: 'launcher', label: '与启动器相同' },
  { value: 'maximized', label: '最大化' },
  { value: 'fullscreen', label: '全屏' }
];
const UPDATE_SOURCE_OPTIONS = [
  { value: 'auto', label: '自动竞速' },
  { value: 'github', label: 'GitHub' },
  { value: 'gitee', label: 'Gitee' }
];
const THEME_OPTIONS: Array<{ key: ThemeName; label: string; desc: string; bg: string; card: string; accent: string; mid: string }> = [
  { key: 'transparent', label: '瓷白', desc: '暖白底 · 绿色强调', bg: '#eef0ec', card: '#ffffff', accent: '#2b8a57', mid: '#f6f7f4' },
  { key: 'mist', label: '雾蓝', desc: '冷蓝底 · 海蓝强调', bg: '#e9eff5', card: '#ffffff', accent: '#2f6fb0', mid: '#f4f8fc' },
  { key: 'sand', label: '暖沙', desc: '米色底 · 琥珀强调', bg: '#f2ede4', card: '#fffdf9', accent: '#b06a2c', mid: '#faf6ef' },
  { key: 'sakura', label: '樱粉', desc: '浅粉底 · 玫红强调', bg: '#f6ecef', card: '#fffdfd', accent: '#c25c7c', mid: '#fcf5f7' },
  { key: 'indigo', label: '靛青', desc: '灰蓝底 · 靛蓝强调', bg: '#eceef6', card: '#ffffff', accent: '#4a5fb5', mid: '#f5f6fb' }
];
const activeTheme = computed<ThemeName>(() => {
  const t = settings.value?.theme;
  if (t === 'mist' || t === 'sand' || t === 'sakura' || t === 'indigo') return t;
  if (t === 'blue-white') return 'mist';
  if (t === 'white-pink' || t === 'black-pink') return 'sakura';
  if (t === 'black-orange') return 'sand';
  return 'transparent';
});
function pickTheme(key: ThemeName) {
  if (settings.value?.theme === key) return;
  void save({ theme: key } as Partial<Settings>);
}

const javaOptions = computed(() => [
  { value: '', label: '自动选择' },
  ...javas.value.map((j) => ({ value: j.path, label: `Java ${j.major} · ${j.path}` }))
]);
const javaLoading = ref(false);
const folders = ref<GameFolder[]>([]);
const folderActive = ref('');
const scanBusy = ref('');
const checkingUpdate = ref(false);
const releases = ref<Array<{ version: string; publishedAt: string }>>([]);

// ---- 通用保存 ----
async function save(patch: Partial<Settings>, okText?: string) {
  try {
    store.settings = await saveSettings(patch);
    if (okText) toast(okText, 'success');
  } catch (e) { toast('保存失败：' + errText(e), 'error'); }
}
function setKey<K extends keyof Settings>(key: K, value: Settings[K], okText?: string) {
  return save({ [key]: value } as Partial<Settings>, okText);
}

// ---- 外观 ----
async function doImportBackground(multi = false) {
  try {
    const next = multi ? await importBackgroundMulti() : await importBackground();
    if (next) { store.settings = next; toast('背景已更新', 'success'); }
  } catch (e) { toast('导入背景失败：' + errText(e), 'error'); }
}
async function doResetBackground() {
  try { store.settings = await resetBackground(); toast('已恢复默认背景', 'success'); }
  catch (e) { toast(errText(e), 'error'); }
}
function saveBg(patch: Record<string, unknown>) {
  if (!settings.value) return;
  return save({ background: { ...settings.value.background, ...patch } as Settings['background'] });
}
const bgImageUrl = computed(() => bg.value?.mode === 'image' && bg.value.image ? managedImageUrl(bg.value.image) : '');
const sceneIndex = computed(() => uiPrefs.value.scene);

// ---- 底部栏 ----
const dock = computed(() => uiPrefs.value.dock);
const availableRoutes = computed(() => ALL_ROUTE_KEYS.filter((k) => !dock.value.includes(k)));
async function moveDock(index: number, dir: -1 | 1) {
  const next = [...dock.value];
  const j = index + dir;
  if (j < 0 || j >= next.length) return;
  [next[index], next[j]] = [next[j], next[index]];
  await saveUiPrefs({ dock: next }).catch(() => undefined);
}
async function removeDock(key: string) {
  await saveUiPrefs({ dock: dock.value.filter((k) => k !== key) }).catch(() => undefined);
}
async function addDock(key: string) {
  await saveUiPrefs({ dock: [...dock.value, key] }).catch(() => undefined);
}
async function resetDock() { await resetDockPrefs().catch(() => undefined); }

// ---- 游戏 / 内存 ----
const totalMem = computed(() => sys.value?.totalMemMB || 16384);
const freeMem = computed(() => sys.value?.freeMemMB || Math.round(totalMem.value * 0.45));
const totalMemGB = computed(() => totalMem.value / 1024);
const memoryAuto = computed(() => settings.value?.memoryAuto !== false);
const autoMemory = computed(() => {
  const quarter = totalMem.value * 0.25;
  const rounded = Math.round(quarter / 512) * 512;
  return snapRamMB(Math.min(8192, Math.max(2048, rounded)), totalMemGB.value);
});
const memoryMB = computed(() => {
  if (memoryAuto.value) return autoMemory.value;
  return snapRamMB(settings.value?.memoryMB || autoMemory.value, totalMemGB.value);
});
async function setMemory(mb: number) {
  await save({ memoryAuto: false, memoryMB: snapRamMB(mb, totalMemGB.value) });
}
async function toggleMemoryAuto(v: boolean) {
  await save({ memoryAuto: v });
}

// ---- Java ----
async function loadJava(refresh = false) {
  javaLoading.value = true;
  try { javas.value = (refresh ? await refreshJava(true) : await listJava()) || []; }
  catch (e) { toast('读取 Java 失败：' + errText(e), 'error'); }
  finally { javaLoading.value = false; }
}
async function addJava() {
  try { const list = await pickAddJava(); if (list) { javas.value = list; toast('已添加 Java', 'success'); } }
  catch (e) { toast(errText(e), 'error'); }
}
async function hideOne(path: string) {
  try { await hideJava(path); javas.value = javas.value.filter((j) => j.path !== path); }
  catch (e) { toast(errText(e), 'error'); }
}

// ---- 文件夹 ----
async function loadFolders() {
  try { const r = await listFolders(); folders.value = r.folders || []; folderActive.value = r.active || ''; }
  catch { folders.value = settings.value?.folders || []; folderActive.value = settings.value?.activeFolder || ''; }
}
async function addFolder() {
  try {
    const path = await selectDir();
    if (!path) return;
    const list = [...(settings.value?.folders || [])];
    if (list.some((f) => f.path === path)) { toast('这个文件夹已经添加过', 'info'); return; }
    list.push({ path, name: path.split(/[\\/]/).filter(Boolean).pop() || path, isDefault: false });
    await save({ folders: list }, '文件夹已添加');
    await loadFolders();
  } catch (e) { toast('添加文件夹失败：' + errText(e), 'error'); }
}
async function activateFolder(path: string) {
  try { await setActiveFolder(path); store.settings = await saveSettings({}); await loadFolders(); await refreshInstalled(); toast('已切换到该文件夹', 'success'); }
  catch (e) { toast('切换失败：' + errText(e), 'error'); }
}
async function makeDefault(path: string) {
  try { folders.value = await setDefaultFolder(path); store.settings = await saveSettings({}); toast('已设为默认文件夹', 'success'); }
  catch (e) { toast(errText(e), 'error'); }
}
async function makeDownload(path: string) {
  try { folders.value = await setDownloadFolder(path); store.settings = await saveSettings({}); toast('已设为下载文件夹', 'success'); }
  catch (e) { toast(errText(e), 'error'); }
}
async function renameOne(f: GameFolder) {
  const next = await uiPrompt({ title: '重命名文件夹', label: '文件夹名称', value: f.name, confirmText: '保存' });
  if (!next || !next.trim() || next.trim() === f.name) return;
  try { folders.value = await renameFolder(f.path, next.trim()); store.settings = await saveSettings({}); }
  catch (e) { toast(errText(e), 'error'); }
}
async function removeOne(f: GameFolder) {
  if (f.isDefault) { toast('默认文件夹不能移除', 'info'); return; }
  if (!(await uiConfirm({ title: `移除文件夹「${f.name}」？`, message: '不会删除磁盘上的文件，只从启动器列表中移除。', confirmText: '移除', danger: true }))) return;
  try { folders.value = await removeFolder(f.path); store.settings = await saveSettings({}); await refreshInstalled(); }
  catch (e) { toast(errText(e), 'error'); }
}
async function scanOne(path: string) {
  scanBusy.value = path;
  try {
    const r = await scanFolder(path);
    toast(`${r.folder.name}：${r.versions.length} 个版本${r.errors.length ? `，${r.errors.length} 个问题` : ''}`, r.status === 'error' ? 'error' : 'success');
  } catch (e) { toast(errText(e), 'error'); }
  finally { scanBusy.value = ''; }
}

// ---- 更新 / 关于 ----
async function doCheckUpdate() {
  checkingUpdate.value = true;
  try {
    const r = await checkUpdate(true);
    if (r.hasUpdate && r.release) { store.updatePrompt = { release: r.release, rollback: false }; }
    else toast(r.ok ? '已经是最新版本' : '检查更新失败：' + (r.reason || '网络不可用'), r.ok ? 'success' : 'error');
  } catch (e) { toast('检查更新失败：' + errText(e), 'error'); }
  finally { checkingUpdate.value = false; }
}
async function loadReleases() {
  try { releases.value = (await listUpdateReleases()) || []; } catch { releases.value = []; }
}
async function resetAll() {
  if (!(await uiConfirm({ title: '重置为默认设置？', message: '当前配置会自动备份，已安装的游戏和账号不受影响。', confirmText: '重置设置', danger: true }))) return;
  try { await resetSettingsToDefaults(); store.settings = await saveSettings({}); toast('已恢复默认设置', 'success'); }
  catch (e) { toast('重置失败：' + errText(e), 'error'); }
}

const lastGameWindow = computed(() => settings.value?.lastGameWindow || null);
const rememberGameWindowSize = computed(() => settings.value?.rememberGameWindowSize === true);
function applyLastGameWindow() {
  const s = settings.value;
  const last = lastGameWindow.value;
  if (!s || !last) return;
  void save({ resolution: { ...s.resolution, width: last.width, height: last.height, mode: 'windowed', fullscreen: false } });
  toast(`已套用上次窗口分辨率 ${last.width} × ${last.height}`, 'success');
}

function refreshSysInfo() {
  void getSystemInfo().then((s) => { sys.value = s; }).catch(() => undefined);
}
let sysTimer: number | undefined;
onMounted(() => {
  refreshSysInfo();
  void getSettings().then((s) => { if (s) store.settings = s; }).catch(() => undefined);
  sysTimer = window.setInterval(refreshSysInfo, 4000);
  void loadJava();
  void loadFolders();
  void loadReleases();
});
onUnmounted(() => {
  if (sysTimer) window.clearInterval(sysTimer);
});
</script>

<template>
  <section class="pg pg--form st-page" v-if="settings">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">设置</h1>
      </div>
    </header>

    <div class="st-layout">
      <nav class="st-tabs" aria-label="设置分类">
        <button v-for="t in TABS" :key="t.key" type="button" :class="{ on: tab === t.key }" @click="tab = t.key">{{ t.label }}</button>
      </nav>

      <div class="st-content">
        <!-- 外观 -->
        <template v-if="tab === 'appearance'">
          <div class="pg-card st-card">
            <h2>主题</h2>
            <div class="st-themes" role="radiogroup" aria-label="界面主题">
              <button
                v-for="t in THEME_OPTIONS"
                :key="t.key"
                type="button"
                class="st-theme-card"
                :class="{ on: activeTheme === t.key }"
                role="radio"
                :aria-checked="activeTheme === t.key"
                @click="pickTheme(t.key)"
              >
                <span class="st-theme-swatch" :style="{ background: `linear-gradient(140deg, ${t.bg} 0 54%, ${t.mid} 54% 78%, ${t.card} 78% 100%)` }">
                  <i :style="{ background: t.accent }"></i>
                  <b :style="{ background: t.card }"></b>
                  <em :style="{ background: t.accent }"></em>
                </span>
                <span class="st-theme-name">
                  <b>{{ t.label }}</b>
                  <small>{{ t.desc }}</small>
                </span>
                <svg v-if="activeTheme === t.key" class="st-theme-check" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 12 4.5 4.5L19 7" /></svg>
              </button>
            </div>
          </div>

          <div class="pg-card st-card">
            <h2>背景</h2>
            <div class="st-bg-preview" :class="bg?.mode">
              <img v-if="bgImageUrl" :src="bgImageUrl" alt="" :style="{ opacity: bg?.opacity, filter: `blur(${bg?.blur || 0}px)` }" />
              <span v-else>{{ bg?.mode === 'color' ? '纯色背景' : '默认主题背景' }}</span>
            </div>
            <div class="pg-field">
              <label>背景类型</label>
              <div class="pg-tabs">
                <button type="button" :class="{ on: bg?.mode === 'none' }" @click="saveBg({ mode: 'none' })">默认</button>
                <button type="button" :class="{ on: bg?.mode === 'color' }" @click="saveBg({ mode: 'color' })">纯色</button>
                <button type="button" :class="{ on: bg?.mode === 'image' }" @click="saveBg({ mode: 'image' })">图片</button>
              </div>
            </div>
            <div v-if="bg?.mode === 'color'" class="pg-field">
              <label>背景颜色</label>
              <div class="st-row">
                <input type="color" :value="bg.color" @change="saveBg({ color: ($event.target as HTMLInputElement).value })" />
                <input class="pg-input" :value="bg.color" @change="saveBg({ color: ($event.target as HTMLInputElement).value })" />
              </div>
            </div>
            <template v-if="bg?.mode === 'image'">
              <div class="st-row st-wrap">
                <button class="pg-btn primary" @click="doImportBackground(false)">选择背景图</button>
                <button class="pg-btn" @click="doImportBackground(true)">批量添加背景图</button>
                <button class="pg-btn danger" @click="doResetBackground">恢复默认</button>
                <span class="pg-chip">{{ (bg.images?.length || (bg.image ? 1 : 0)) }} 张背景</span>
              </div>
              <div class="pg-field"><label>不透明度 · {{ Math.round((bg.opacity ?? 0.5) * 100) }}%</label><input type="range" min="0" max="1" step="0.05" :value="bg.opacity ?? 0.5" @change="saveBg({ opacity: Number(($event.target as HTMLInputElement).value) })" /></div>
              <div class="pg-field"><label>模糊 · {{ bg.blur ?? 0 }}px</label><input type="range" min="0" max="40" step="1" :value="bg.blur ?? 0" @change="saveBg({ blur: Number(($event.target as HTMLInputElement).value) })" /></div>
              <div class="pg-field">
                <label>填充方式</label>
                <SelectMenu class="pg-select" aria-label="背景填充方式" :model-value="bg.fit" :options="BG_FIT_OPTIONS" @update:model-value="saveBg({ fit: $event })" />
              </div>
              <div class="pg-field">
                <label>每次启动自动切换</label>
                <div class="st-row">
                  <SelectMenu class="pg-select" aria-label="自动切换方式" :model-value="bg.switchMode || 'off'" :options="BG_SWITCH_OPTIONS" @update:model-value="saveBg({ switchMode: $event })" />
                  <label class="st-inline">间隔 <input class="pg-input sm" type="number" min="30" max="86400" :value="bg.switchIntervalSec || 300" @change="saveBg({ switchIntervalSec: Math.max(30, Math.min(86400, Number(($event.target as HTMLInputElement).value) || 300)) })" /> 秒</label>
                </div>
              </div>
            </template>
          </div>

          <div class="pg-card st-card">
            <h2>首页主视觉</h2>
                        <div class="st-scenes">
              <button v-for="(s, i) in builtInLaunchImages" :key="i" type="button" class="st-scene" :class="{ on: sceneIndex === i }" @click="saveUiPrefs({ scene: i })">
                <img :src="s.src" alt="" /><span>{{ i + 1 }}</span>
              </button>
            </div>
          </div>

          <div class="pg-card st-card">
            <h2>快捷与动效</h2>
            <label class="st-switch-row"><span><b>Ctrl + K 命令面板</b><small>在任意页面搜页面、设置分类和版本</small></span><button type="button" class="res-switch" :class="{ on: uiPrefs.palette }" role="switch" :aria-checked="uiPrefs.palette" @click="saveUiPrefs({ palette: !uiPrefs.palette })"><i></i></button></label>
            <label class="st-switch-row"><span><b>减少动态效果</b><small>关闭弹性位移与循环装饰，保留必要的操作反馈</small></span><button type="button" class="res-switch" :class="{ on: !!settings.reduceMotion }" role="switch" :aria-checked="!!settings.reduceMotion" @click="setKey('reduceMotion', !settings.reduceMotion)"><i></i></button></label>
          </div>
        </template>

        <!-- 底部栏 -->
        <template v-else-if="tab === 'dock'">
          <div class="pg-card st-card">
            <div class="st-card-head"><h2>底部栏页面</h2><button class="pg-btn sm" @click="resetDock">恢复默认五项</button></div>
            <p class="st-hint">最多 14 项；加到第 6 项起底部栏只显示图标，其余页面都在「更多」里。</p>
            <div class="st-dock-preview">
              <div class="md-dock static" :class="{ many: dock.length > 5 }">
                <div class="md-nav">
                  <span v-for="k in dock" :key="k" class="md-item" :class="{ active: k === 'home' }">
                    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" v-html="ROUTE_ICONS[k]"></svg><span>{{ routeLabel(k) }}</span>
                  </span>
                  <span class="md-item"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" v-html="ROUTE_ICONS.more"></svg><span>更多</span></span>
                </div>
                <div class="md-launch-wrap"><span class="md-launch"><span>启动</span></span></div>
              </div>
            </div>
            <div class="st-dock-list">
              <div v-for="(k, i) in dock" :key="k" class="st-dock-row">
                <span class="st-dock-num">{{ i + 1 }}</span>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" v-html="ROUTE_ICONS[k]"></svg>
                <span class="st-dock-name">{{ routeLabel(k) }}</span>
                <div class="st-dock-acts">
                  <button type="button" :disabled="i === 0" title="上移" @click="moveDock(i, -1)">↑</button>
                  <button type="button" :disabled="i === dock.length - 1" title="下移" @click="moveDock(i, 1)">↓</button>
                  <button type="button" class="danger" @click="removeDock(k)">移除</button>
                </div>
              </div>
            </div>
          </div>
          <div class="pg-card st-card">
            <h2>可以加到底部栏的页面</h2>
            <div class="st-add-grid">
              <button v-for="k in availableRoutes" :key="k" type="button" class="st-add-item" @click="addDock(k)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" v-html="ROUTE_ICONS[k]"></svg>
                <span><b>{{ routeLabel(k) }}</b><small>{{ ROUTE_MAP[k]?.group }}</small></span>
                <em>+ 加入</em>
              </button>
            </div>
            <div v-if="!availableRoutes.length" class="st-hint">所有页面都在底部栏了。</div>
          </div>
        </template>

        <!-- 游戏 -->
        <template v-else-if="tab === 'game'">
          <div class="pg-card st-card">
            <div class="st-card-head"><h2>内存分配</h2><span class="pg-chip">本机物理内存 {{ (totalMem / 1024).toFixed(1) }} GB</span></div>
            <label class="st-switch-row"><span><b>自动分配</b><small>按物理内存 25% 计算，推荐 {{ (autoMemory / 1024).toFixed(1) }} GB（2–8 GB）</small></span><button type="button" class="res-switch" :class="{ on: memoryAuto }" role="switch" :aria-checked="memoryAuto" @click="toggleMemoryAuto(!memoryAuto)"><i></i></button></label>
            <MemoryControl :model-value="memoryMB" :total-mb="totalMem" :free-mb="freeMem" :disabled="memoryAuto" @update:model-value="setMemory" />
          </div>
          <div class="pg-card st-card">
            <h2>窗口与启动</h2>
            <div class="pg-field">
              <label>窗口模式</label>
              <SelectMenu class="pg-select" aria-label="窗口模式" :model-value="settings.resolution.mode || 'windowed'" :options="WINDOW_MODE_OPTIONS" @update:model-value="save({ resolution: { ...settings.resolution, mode: $event as any, fullscreen: $event === 'fullscreen' } })" />
            </div>
            <div class="st-row" v-if="(settings.resolution.mode || 'windowed') === 'windowed'">
              <div class="pg-field grow"><label>宽</label><input class="pg-input" type="number" :value="settings.resolution.width" @change="save({ resolution: { ...settings.resolution, width: Number(($event.target as HTMLInputElement).value) || 854 } })" /></div>
              <div class="pg-field grow"><label>高</label><input class="pg-input" type="number" :value="settings.resolution.height" @change="save({ resolution: { ...settings.resolution, height: Number(($event.target as HTMLInputElement).value) || 480 } })" /></div>
            </div>
            <p v-if="settings.resolution.mode === 'launcher'" class="st-hint">游戏窗口将使用启动器当前窗口大小；调整启动器窗口后再启动即可同步。</p>
            <div class="pg-field">
              <label>上次关闭游戏时的分辨率</label>
              <div class="st-last-res">
                <span class="st-last-res-value" :class="{ empty: !lastGameWindow }">
                  {{ lastGameWindow ? `${lastGameWindow.width} × ${lastGameWindow.height}` : '还没有记录，启动并关闭一次游戏后自动记下' }}
                </span>
                <button type="button" class="pg-btn sm" :disabled="!lastGameWindow" @click="applyLastGameWindow">套用到窗口分辨率</button>
              </div>
            </div>
            <label class="st-switch-row">
              <span>
                <b>自动使用上次关闭时的窗口大小</b>
                <small>游戏正常退出后，下次启动按关闭前的窗口化尺寸打开；全屏 / 最大化不受影响</small>
              </span>
              <button
                type="button" class="res-switch" role="switch"
                :class="{ on: rememberGameWindowSize }" :aria-checked="rememberGameWindowSize"
                @click="setKey('rememberGameWindowSize', !rememberGameWindowSize)"
              ><i></i></button>
            </label>
            <div class="pg-field"><label>JVM 参数</label><input class="pg-input" :value="settings.jvmArgs" placeholder="例如 -XX:+UseG1GC" @change="setKey('jvmArgs', ($event.target as HTMLInputElement).value.trim())" /></div>
            <label class="st-switch-row"><span><b>启动后关闭启动器</b><small>游戏启动成功就退出启动器</small></span><button type="button" class="res-switch" :class="{ on: settings.closeAfterLaunch }" @click="setKey('closeAfterLaunch', !settings.closeAfterLaunch)"><i></i></button></label>
            <label class="st-switch-row"><span><b>默认开启版本隔离</b><small>新安装版本各用独立的 mods、存档和配置</small></span><button type="button" class="res-switch" :class="{ on: settings.defaultIsolation }" @click="setKey('defaultIsolation', !settings.defaultIsolation)"><i></i></button></label>
            <label class="st-switch-row"><span><b>默认按键同步</b><small>启动时把默认键位写进实例 options.txt</small></span><button type="button" class="res-switch" :class="{ on: !!settings.keySync }" @click="setKey('keySync', !settings.keySync)"><i></i></button></label>
            <label class="st-switch-row"><span><b>资源包同步</b><small>启动时同步启动器资源包配置</small></span><button type="button" class="res-switch" :class="{ on: !!settings.resourcePackSync }" @click="setKey('resourcePackSync', !settings.resourcePackSync)"><i></i></button></label>
            <label class="st-switch-row"><span><b>启动前整理内存</b><small>Windows 下每次启动前释放一次启动器工作集</small></span><button type="button" class="res-switch" :class="{ on: settings.memoryOrganizeBeforeLaunch !== false }" @click="setKey('memoryOrganizeBeforeLaunch', settings.memoryOrganizeBeforeLaunch === false)"><i></i></button></label>
          </div>
        </template>

        <!-- Java -->
        <template v-else-if="tab === 'java'">
          <div class="pg-card st-card">
            <h2>Java 运行时</h2>
            <label class="st-switch-row"><span><b>自动管理 Java</b><small>自动匹配版本需要的 Java，缺失时下载</small></span><button type="button" class="res-switch" :class="{ on: settings.javaAuto !== false }" @click="setKey('javaAuto', settings.javaAuto === false)"><i></i></button></label>
            <div class="pg-field">
              <label>全局指定 Java（留空自动）</label>
              <SelectMenu class="pg-select" aria-label="全局 Java" :model-value="settings.javaPath" :options="javaOptions" @update:model-value="setKey('javaPath', $event)" />
            </div>
            <div class="st-row st-wrap">
              <button class="pg-btn primary" @click="addJava">手动添加 Java</button>
              <button class="pg-btn" :disabled="javaLoading" @click="loadJava(true)">{{ javaLoading ? '扫描中…' : '重新扫描' }}</button>
            </div>
          </div>
          <div class="pg-card st-card">
            <div class="st-card-head"><h2>已发现的 Java</h2><em class="pg-chip">{{ javas.length }}</em></div>
            <div v-if="!javas.length" class="pg-empty sm">{{ javaLoading ? '正在扫描…' : '没有检测到 Java，点上面「手动添加」或「重新扫描」' }}</div>
            <div v-else class="st-java-list">
              <div v-for="j in javas" :key="j.path" class="st-java-row" :class="{ on: settings.javaPath === j.path }">
                <span class="st-java-badge">Java {{ j.major }}</span>
                <div class="st-java-main"><b>{{ j.version }}</b><small>{{ j.path }}</small></div>
                <button v-if="settings.javaPath !== j.path" class="pg-btn sm" @click="setKey('javaPath', j.path)">使用</button>
                <button v-else class="pg-btn sm" @click="setKey('javaPath', '')">取消指定</button>
                <button class="pg-btn sm danger" @click="hideOne(j.path)">隐藏</button>
              </div>
            </div>
          </div>
        </template>

        <!-- 文件夹 -->
        <template v-else-if="tab === 'folder'">
          <div class="pg-card st-card">
            <div class="st-card-head"><h2>游戏文件夹</h2><button class="pg-btn sm primary" @click="addFolder">+ 添加文件夹</button></div>
            <p class="st-hint">版本列表来自当前活动文件夹；libraries 与 assets 共用默认文件夹。</p>
            <div class="st-folder-list">
              <div v-for="f in folders" :key="f.path" class="st-folder-row" :class="{ on: folderActive === f.path }">
                <span class="st-folder-ico"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/></svg></span>
                <div class="st-folder-main">
                  <div class="st-folder-name"><b>{{ f.name }}</b><em v-if="f.isDefault">默认</em><em v-if="folderActive === f.path" class="cur">当前</em></div>
                  <small>{{ f.path }}</small>
                </div>
                <div class="st-folder-acts">
                  <button v-if="folderActive !== f.path" class="pg-btn sm primary" @click="activateFolder(f.path)">切换到这里</button>
                  <button class="pg-btn sm" :disabled="scanBusy === f.path" @click="scanOne(f.path)">{{ scanBusy === f.path ? '扫描中' : '扫描' }}</button>
                  <button class="pg-btn sm" @click="openGameFolder(f.path)">打开</button>
                  <button class="pg-btn sm" @click="renameOne(f)">改名</button>
                  <button v-if="!f.isDefault" class="pg-btn sm" @click="makeDefault(f.path)">设为默认</button>
                  <button class="pg-btn sm" @click="makeDownload(f.path)">设为下载目录</button>
                  <button v-if="!f.isDefault" class="pg-btn sm danger" @click="removeOne(f)">移除</button>
                </div>
              </div>
            </div>
          </div>
        </template>

        <!-- 下载 -->
        <template v-else-if="tab === 'download'">
          <div class="pg-card st-card">
            <h2>下载</h2>
            <div class="pg-field">
              <label>下载源</label>
              <div class="pg-tabs">
                <button type="button" :class="{ on: settings.mirror === 'bmclapi' }" @click="setKey('mirror', 'bmclapi')">BMCLAPI 镜像</button>
                <button type="button" :class="{ on: settings.mirror === 'official' }" @click="setKey('mirror', 'official')">官方源</button>
              </div>
            </div>
            <div class="pg-field"><label>并发下载数 · {{ settings.downloadThreads }}</label><input type="range" min="1" max="256" step="1" :value="settings.downloadThreads" @change="setKey('downloadThreads', Math.max(1, Math.min(256, Number(($event.target as HTMLInputElement).value) || 64)))" /></div>
            <div class="pg-field"><label>限速（KiB/s，0 表示不限速）</label><input class="pg-input" type="number" min="0" :value="settings.downloadSpeedKBps" @change="setKey('downloadSpeedKBps', Math.max(0, Number(($event.target as HTMLInputElement).value) || 0))" /></div>
            <label class="st-switch-row"><span><b>微软登录使用系统代理</b><small>默认直连；直连失败时可开启</small></span><button type="button" class="res-switch" :class="{ on: !!settings.msUseProxy }" @click="setKey('msUseProxy', !settings.msUseProxy)"><i></i></button></label>
          </div>
          <div class="pg-card st-card">
            <h2>启动器更新</h2>
            <label class="st-switch-row"><span><b>自动下载更新</b><small>发现新版本后静默下载，启动器关闭时自动安装</small></span><button type="button" class="res-switch" :class="{ on: settings.autoUpdate !== false }" @click="setKey('autoUpdate', settings.autoUpdate === false)"><i></i></button></label>
            <div class="pg-field">
              <label>更新下载源</label>
              <SelectMenu class="pg-select" aria-label="更新下载源" :model-value="settings.updateSource || 'auto'" :options="UPDATE_SOURCE_OPTIONS" @update:model-value="setKey('updateSource', $event as any)" />
            </div>
          </div>
        </template>

        <!-- 更新 -->
        <template v-else-if="tab === 'update'">
          <div class="pg-card st-card">
            <h2>检查更新</h2>
            <div class="st-row st-wrap">
              <button class="pg-btn primary" :disabled="checkingUpdate" @click="doCheckUpdate">{{ checkingUpdate ? '检查中…' : '立即检查更新' }}</button>
              <span class="st-hint" v-if="store.availableUpdate">发现新版本 v{{ store.availableUpdate.version }}</span>
            </div>
            <p class="st-hint">当前版本 v{{ appVersion }}。更新下载与安装进度会显示在弹窗和右上角任务中心。</p>
          </div>
          <div class="pg-card st-card">
            <h2>历史版本</h2>
            <div v-if="!releases.length" class="pg-empty sm">暂时读取不到发布记录</div>
            <div v-else class="st-release-list">
              <div v-for="r in releases.slice(0, 12)" :key="r.version" class="st-release-row"><b>v{{ r.version }}</b><span>{{ (r.publishedAt || '').slice(0, 10) }}</span></div>
            </div>
          </div>
        </template>

        <!-- 关于 -->
        <template v-else>
          <div class="pg-card st-card">
            <h2>WUHUICL</h2>
            <p class="st-hint">Minecraft 启动器 · v{{ appVersion }} · 配置版本 {{ settings.configVersion ?? 1 }}</p>
            <div class="st-row st-wrap">
              <button class="pg-btn danger" @click="resetAll">重置所有设置</button>
            </div>
          </div>
          <div class="pg-card st-card">
            <h2>当前数据</h2>
            <div class="st-kv"><span>已安装版本</span><b>{{ store.installed.length }}</b></div>
            <div class="st-kv"><span>账号</span><b>{{ store.accounts.length }}</b></div>
            <div class="st-kv"><span>当前活动文件夹</span><b>{{ settings.activeFolder || settings.gameDir }}</b></div>
          </div>
        </template>
      </div>
    </div>
  </section>
  <section v-else class="pg"><div class="pg-empty sm">正在读取设置…</div></section>
</template>