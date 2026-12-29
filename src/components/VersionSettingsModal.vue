<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import {
    errText, exportPack, exportPackFormats, getSettings, getSystemInfo, listJava, openDir, previewExportPack,
    setVersionIsolation, setVersionJava, setVersionOverrides, setVersionResolution
} from '../api';
import { displayVersionName, refreshInstalled, store, toast, versionIconUrl } from '../store';
import { loaderLabelOf } from '../modernUi';
import { uiConfirm } from '../uiDialog';
import { versionSettings } from '../versionSettings';
import SelectMenu from './SelectMenu.vue';
import MemoryControl from './MemoryControl.vue';
import { ramValueToMB, snapRamMB } from '../memorySlider';
import type {
    GameResolution, InstalledVersion, JavaInfo, PackExportFormat, PackExportFormats, PackExportPreview,
    VersionOverridesPatch
} from '@shared/types';

const target = computed(() => versionSettings.target);
const version = computed<InstalledVersion | null>(() => {
    const t = target.value;
    if (!t) return null;
    return store.installed.find((v) => v.id === t.id && (v.folder || '') === (t.folder || ''))
        || store.installed.find((v) => v.id === t.id)
        || null;
});
const versionId = computed(() => version.value?.id || target.value?.id || '');
const folder = computed(() => version.value?.folder || target.value?.folder || '');
const title = computed(() => (version.value ? displayVersionName(version.value) : versionId.value));
const icon = computed(() => (version.value ? versionIconUrl(version.value) || '/loaders/grass.png' : '/loaders/grass.png'));

type TabKey = 'basic' | 'advanced' | 'export';
const TABS: Array<{ key: TabKey; label: string }> = [
    { key: 'basic', label: '基础设置' },
    { key: 'advanced', label: '高级设置' },
    { key: 'export', label: '导出整合包' }
];
const tab = ref<TabKey>('basic');
const paneDir = ref<'next' | 'prev'>('next');
const paneTransition = computed(() => (paneDir.value === 'next' ? 'vs-pane-next' : 'vs-pane-prev'));
const bodyEl = ref<HTMLElement | null>(null);
function setTab(next: TabKey) {
    if (next === tab.value) return;
    const from = TABS.findIndex((t) => t.key === tab.value);
    const to = TABS.findIndex((t) => t.key === next);
    paneDir.value = to > from ? 'next' : 'prev';
    tab.value = next;
}
watch(tab, () => { void nextTick(() => bodyEl.value?.scrollTo({ top: 0 })); });

// ---- 实时内存（PCL 定时刷新已使用/可用/总量） ----
const totalMem = ref(16384);
const freeMem = ref(8192);
const totalGB = computed(() => Math.max(0.5, totalMem.value / 1024));
let sysTimer: number | undefined;
function refreshSysInfo() {
    void getSystemInfo().then((s) => {
        if (s?.totalMemMB) totalMem.value = s.totalMemMB;
        if (s?.freeMemMB) freeMem.value = s.freeMemMB;
    }).catch(() => undefined);
}

// ---- 内存 ----
const memoryMode = ref<'global' | 'custom'>('global');
const memoryMB = ref(4096);
const autoMem = computed(() => {
    const quarter = totalMem.value * 0.25;
    const rounded = Math.round(quarter / 512) * 512;
    return snapRamMB(Math.min(8192, Math.max(2048, rounded)), totalGB.value);
});
const globalMemoryMB = computed(() => {
    const s = store.settings;
    if (!s || s.memoryAuto !== false) return autoMem.value;
    return snapRamMB(s.memoryMB || autoMem.value, totalGB.value);
});
const displayMemoryMB = computed(() => (memoryMode.value === 'custom' ? memoryMB.value : globalMemoryMB.value));
const globalMemText = computed(() =>
    store.settings?.memoryAuto !== false
        ? `跟随全局（自动约 ${(globalMemoryMB.value / 1024).toFixed(1)} GB）`
        : `跟随全局（${(globalMemoryMB.value / 1024).toFixed(1)} GB）`
);
function pickCustomMemory() {
    if (memoryMode.value !== 'custom') memoryMB.value = snapRamMB(globalMemoryMB.value, totalGB.value);
    memoryMode.value = 'custom';
}

// ---- Java ----
const javas = ref<JavaInfo[]>([]);
const javaLoading = ref(false);
const javaSel = ref('__global__');
const javaOptions = computed(() => [
    { value: '__global__', label: '跟随全局设置' },
    { value: '__auto__', label: '自动匹配（优先于全局手动指定）' },
    ...javas.value.map((j) => ({ value: j.path, label: `Java ${j.major} · ${j.path}` }))
]);

// ---- 窗口与隔离 ----
const RES_OPTIONS = [
    { value: '__global__', label: '跟随全局窗口设置' },
    { value: 'windowed', label: '窗口' },
    { value: 'launcher', label: '与启动器相同' },
    { value: 'maximized', label: '最大化' },
    { value: 'fullscreen', label: '全屏' }
];
const resMode = ref<string>('__global__');
const resWidth = ref(854);
const resHeight = ref(480);
const lastGameWindow = computed(() => store.settings?.lastGameWindow || null);
function applyLastGameWindow() {
    const last = lastGameWindow.value;
    if (!last) return;
    resMode.value = 'windowed';
    resWidth.value = last.width;
    resHeight.value = last.height;
}
const isolated = ref(false);
const isolationBusy = ref(false);

// ---- 高级参数 ----
const windowTitle = ref('');
const customInfo = ref('');
const jvmArgs = ref('');
const extraGameArgs = ref('');

// ---- 导出整合包 ----
const exportFormats = ref<PackExportFormats | null>(null);
const exportPreview = ref<PackExportPreview | null>(null);
const previewLoading = ref(false);
const previewError = ref('');
const exportLoading = ref(false);
const exportFormat = ref<PackExportFormat>('mrpack');
const exportCategories = ref<string[]>([]);
const exportName = ref('');
const exportVersion = ref('1.0.0');
const exporting = ref(false);
const EXPORT_FORMAT_INFO: Record<PackExportFormat, { label: string; hint: string; target: string }> = {
    mrpack: { label: 'Modrinth 整合包', hint: '.mrpack', target: 'Modrinth、PCL、HMCL、Prism、FCL 都能导入，通用性最好。' },
    curseforge: { label: 'CurseForge 整合包', hint: '.zip', target: 'CurseForge App、PCL、HMCL、Prism、FCL 都能导入。' },
    multimc: { label: 'Prism / MultiMC 实例包', hint: '.zip', target: 'Prism Launcher 与 MultiMC 专用（HMCL 也认）。' },
    mcbbs: { label: 'MCBBS 整合包', hint: '.zip', target: 'HMCL、PCL、FCL 可导入，附带 CurseForge 清单兜底。' },
    local: { label: '纯本地包（零联网）', hint: '.mrpack', target: '所有文件直接打进包内，对方导入时完全不需要联网。' }
};
interface TreeChild { id: string; label: string; hint: string; }
interface TreeGroup {
    id: string;
    label: string;
    hint: string;
    /** 该组包含的导出分类 id（全选/半选都作用在这一组） */
    categories: string[];
    children: TreeChild[];
    previewFiles?: boolean;
    always?: boolean;
}
const versionHint = computed(() => {
    const v = version.value;
    if (!v) return '';
    const loader = v.loader ? `${loaderLabelOf(v.loader)}${v.loaderVersion ? ' ' + v.loaderVersion : ''}` : '';
    return `${v.mcVersion}${loader ? ` · ${loader}` : ''}`;
});
const categoryCount = (id: string) => exportPreview.value?.categories?.[id]?.count ?? 0;
const categoryFiles = (id: string) => exportPreview.value?.categories?.[id]?.files ?? [];
const exportTree = computed<TreeGroup[]>(() => {
    const modCount = categoryCount('mods');
    return [
        {
            id: 'root', label: '游戏本体', hint: versionHint.value, always: true, categories: ['options'],
            children: [{ id: 'options', label: '游戏本体设置', hint: '键位、音量、视频设置等' }]
        },
        {
            id: 'mod', label: 'Mod', hint: modCount ? `${modCount} 个模组` : '模组',
            categories: ['mods', 'config', 'mapdata', 'replay', 'scripts'],
            children: [
                { id: 'mods', label: '模组文件', hint: 'mods 目录下的模组与依赖' },
                { id: 'config', label: '模组设置', hint: '模组配置、按键与界面设置' },
                { id: 'mapdata', label: '已绘制的地图', hint: '地图 Mod 为现有存档、服务器记录的地图与路标点等' },
                { id: 'replay', label: '录像与投影', hint: '回放录像与投影文件' },
                { id: 'scripts', label: '脚本与数据包', hint: 'KubeJS 脚本、数据包与全局包' }
            ]
        },
        { id: 'resourcepacks', label: '资源包', hint: '纹理包 / 材质包', categories: ['resourcepacks'], children: [], previewFiles: true },
        { id: 'shaderpacks', label: '光影包', hint: '光影包', categories: ['shaderpacks'], children: [], previewFiles: true },
        { id: 'screenshots', label: '截图', hint: '截图文件夹', categories: ['screenshots'], children: [] },
        { id: 'saves', label: '单人游戏存档', hint: '世界 / 地图', categories: ['saves'], children: [] }
    ];
});
function catChecked(id: string) {
    return exportCategories.value.includes(id);
}
function setCat(id: string, on: boolean) {
    if (on) {
        if (!exportCategories.value.includes(id)) exportCategories.value = [...exportCategories.value, id];
    } else {
        exportCategories.value = exportCategories.value.filter((x) => x !== id);
    }
}
function groupChecked(g: TreeGroup) {
    return g.categories.every((id) => exportCategories.value.includes(id));
}
function groupIndeterminate(g: TreeGroup) {
    return !groupChecked(g) && g.categories.some((id) => exportCategories.value.includes(id));
}
function toggleGroup(g: TreeGroup, on: boolean) {
    if (g.always) return;
    if (on) {
        exportCategories.value = Array.from(new Set([...exportCategories.value, ...g.categories]));
    } else {
        exportCategories.value = exportCategories.value.filter((id) => !g.categories.includes(id));
    }
}
function baseName(path: string) {
    return path.split('/').filter(Boolean).pop() || path;
}
function fileDir(path: string) {
    const parts = path.split('/').filter(Boolean);
    return parts.length > 1 ? parts.slice(0, -1).join('/') : '';
}

const saving = ref(false);

function initFromVersion(v: InstalledVersion | null) {
    if (!v) return;
    memoryMode.value = v.memoryMB ? 'custom' : 'global';
    memoryMB.value = snapRamMB(v.memoryMB || globalMemoryMB.value || autoMem.value, totalGB.value);
    javaSel.value = v.javaPath ? v.javaPath : v.javaAuto ? '__auto__' : '__global__';
    resMode.value = v.resolution?.mode || '__global__';
    resWidth.value = v.resolution?.width || store.settings?.resolution?.width || 854;
    resHeight.value = v.resolution?.height || store.settings?.resolution?.height || 480;
    isolated.value = !!v.isolated;
    windowTitle.value = v.windowTitle || '';
    customInfo.value = v.customInfo || '';
    jvmArgs.value = v.jvmArgs || '';
    extraGameArgs.value = v.extraGameArgs || '';
    exportName.value = v.id;
    exportVersion.value = '1.0.0';
}

function close() {
    versionSettings.target = null;
}

async function loadAux() {
    refreshSysInfo();
    javaLoading.value = true;
    try { javas.value = (await listJava()) || []; } catch { javas.value = []; }
    finally { javaLoading.value = false; }
}

async function ensureExportData(force = false) {
    if ((exportFormats.value && exportPreview.value && !force) || exportLoading.value) return;
    exportLoading.value = true;
    previewLoading.value = true;
    previewError.value = '';
    try {
        const [f, preview] = await Promise.all([
            exportPackFormats(),
            previewExportPack(versionId.value, folder.value).catch((e) => {
                previewError.value = errText(e);
                return null;
            })
        ]);
        exportFormats.value = f;
        if (preview) exportPreview.value = preview;
        if (!exportCategories.value.length) {
            exportCategories.value = [...f.defaultCategories];
        }
        const preferred = f.formats.find((x) => x.default)?.id;
        if (preferred && !exporting.value) exportFormat.value = preferred;
    } catch (e) {
        toast('读取导出选项失败：' + errText(e), 'error');
    } finally { exportLoading.value = false; previewLoading.value = false; }
}
watch(tab, (t) => { if (t === 'export') void ensureExportData(); });
watch(() => [versionId.value, folder.value], () => {
    if (tab.value === 'export') { exportPreview.value = null; void ensureExportData(true); }
});
watch(totalMem, () => {
    if (memoryMode.value === 'custom') memoryMB.value = snapRamMB(memoryMB.value, totalGB.value);
});

async function toggleIsolation() {
    if (!version.value || isolationBusy.value) return;
    const next = !isolated.value;
    if (next) {
        const ok = await uiConfirm({
            title: '开启版本隔离？',
            message: '会把共享目录里已有的存档、模组与配置复制进该版本独立目录；已存在的文件不会覆盖。',
            confirmText: '开启隔离'
        });
        if (!ok) return;
    }
    isolationBusy.value = true;
    try {
        await setVersionIsolation(versionId.value, next, folder.value);
        isolated.value = next;
        await refreshInstalled();
        toast(next ? '已开启版本隔离' : '已关闭版本隔离', 'success');
    } catch (e) { toast('切换隔离失败：' + errText(e), 'error'); }
    finally { isolationBusy.value = false; }
}

async function saveAll() {
    if (saving.value || !target.value) return;
    const titleText = windowTitle.value.trim();
    const infoText = customInfo.value.trim().replace(/["'\r\n\t]/g, '');
    const jvmText = jvmArgs.value.trim();
    const extraText = extraGameArgs.value.trim();
    if (titleText.length > 100) { toast('窗口标题最多 100 个字符', 'error'); return; }
    if (infoText.length > 100) { toast('自定义信息最多 100 个字符', 'error'); return; }
    if (jvmText.length > 4000) { toast('JVM 参数最多 4000 个字符', 'error'); return; }
    if (extraText.length > 1000) { toast('额外游戏参数最多 1000 个字符', 'error'); return; }
    if (memoryMode.value === 'custom' && (memoryMB.value < 256 || memoryMB.value > 65536)) {
        toast('内存必须在 0.3 GB 到 64 GB 之间', 'error');
        return;
    }
    saving.value = true;
    const id = versionId.value;
    const f = folder.value;
    try {
        const patch: VersionOverridesPatch = {
            memoryMB: memoryMode.value === 'custom' ? snapRamMB(memoryMB.value, totalGB.value) : null,
            jvmArgs: jvmText || null,
            windowTitle: titleText || null,
            customInfo: infoText || null,
            extraGameArgs: extraText || null
        };
        await setVersionOverrides(id, patch, f);
        if (javaSel.value === '__global__') await setVersionJava(id, '', false, f);
        else if (javaSel.value === '__auto__') await setVersionJava(id, '', true, f);
        else await setVersionJava(id, javaSel.value, false, f);
        let resolution: GameResolution | null = null;
        if (resMode.value !== '__global__') {
            const mode = resMode.value as GameResolution['mode'];
            resolution = {
                mode,
                width: Math.min(4096, Math.max(320, Math.round(Number(resWidth.value) || 854))),
                height: Math.min(2160, Math.max(240, Math.round(Number(resHeight.value) || 480))),
                fullscreen: mode === 'fullscreen'
            };
        }
        await setVersionResolution(id, resolution, f);
        await refreshInstalled();
        toast('版本设置已保存', 'success');
        close();
    } catch (e) {
        toast('保存失败：' + errText(e), 'error');
    } finally { saving.value = false; }
}

function resetExportDefaults() {
    if (!exportFormats.value) return;
    exportCategories.value = [...exportFormats.value.defaultCategories];
    const preferred = exportFormats.value.formats.find((x) => x.default)?.id;
    if (preferred) exportFormat.value = preferred;
    exportName.value = versionId.value;
    exportVersion.value = '1.0.0';
}

async function confirmExport() {
    if (exporting.value || !version.value) return;
    if (!exportCategories.value.length) {
        toast('至少勾选一项要导出的内容', 'info');
        return;
    }
    exporting.value = true;
    try {
        await exportPack(versionId.value, folder.value, {
            format: exportFormat.value,
            name: exportName.value.trim() || versionId.value,
            version: exportVersion.value.trim() || '1.0.0',
            categories: [...exportCategories.value]
        });
        toast('已开始导出，进度可在任务中心查看', 'success');
        close();
    } catch (e) { toast('导出失败：' + errText(e), 'error'); }
    finally { exporting.value = false; }
}

async function openVersionFolder() {
    try { await openDir('', folder.value); } catch (e) { toast('打开失败：' + errText(e), 'error'); }
}

onMounted(() => {
    initFromVersion(version.value);
    void getSettings().then((s) => { if (s) store.settings = s; }).catch(() => undefined);
    void loadAux();
    sysTimer = window.setInterval(refreshSysInfo, 4000);
});
onUnmounted(() => {
    if (sysTimer) window.clearInterval(sysTimer);
});
watch(() => [version.value?.id, version.value?.folder], () => { initFromVersion(version.value); });
watch(() => version.value?.isolationReason, () => { if (version.value) isolated.value = !!version.value.isolated; });
</script>

<template>
  <Teleport to="body">
    <div class="modal-mask vs-mask" @mousedown.self="close">
      <div class="modal vs-modal" role="dialog" aria-modal="true" :aria-label="`版本设置：${title}`">
        <header class="vs-head">
          <img :src="icon" alt="" @error="($event.target as HTMLImageElement).src = '/loaders/grass.png'" />
          <div class="vs-head-main">
            <h2>版本设置</h2>
            <p>
              <b>{{ title }}</b>
              <span v-if="version">Minecraft {{ version.mcVersion }} · {{ loaderLabelOf(version.loader) }}</span>
            </p>
          </div>
          <button type="button" class="vs-close" aria-label="关闭版本设置" data-modal-dismiss @click="close">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18" /></svg>
          </button>
        </header>

        <div class="vs-tabs" role="tablist" aria-label="版本设置分区">
          <button
            v-for="t in TABS" :key="t.key" type="button" role="tab" :aria-selected="tab === t.key"
            :class="{ on: tab === t.key }" @click="setTab(t.key)"
          >{{ t.label }}</button>
        </div>

        <div ref="bodyEl" class="vs-body">
          <Transition :name="paneTransition" mode="out-in">
            <div v-if="tab === 'basic'" key="basic" class="vs-pane">
              <section class="vs-section">
                <div class="vs-section-head">
                  <div><h3>内存分配</h3><p>只对这个版本生效；不单独设置时跟随全局内存。滑块照搬 PCL 分段档位与物理内存上限。</p></div>
                  <span class="pg-chip">{{ (totalMem / 1024).toFixed(1) }} GB 物理内存</span>
                </div>
                <div class="pg-tabs vs-seg">
                  <button type="button" :class="{ on: memoryMode === 'global' }" @click="memoryMode = 'global'">{{ globalMemText }}</button>
                  <button type="button" :class="{ on: memoryMode === 'custom' }" @click="pickCustomMemory">单独设置</button>
                </div>
                <MemoryControl
                  :model-value="displayMemoryMB" :total-mb="totalMem" :free-mb="freeMem"
                  :disabled="memoryMode !== 'custom'" @update:model-value="memoryMB = $event"
                />
              </section>

              <section class="vs-section">
                <div class="vs-section-head">
                  <div><h3>Java 运行时</h3><p>为这个版本指定 Java；未指定时跟随全局设置。</p></div>
                  <button type="button" class="pg-btn sm" :disabled="javaLoading" @click="loadAux">{{ javaLoading ? '读取中…' : '刷新列表' }}</button>
                </div>
                <SelectMenu v-model="javaSel" class="pg-select vs-wide" aria-label="该版本 Java" :options="javaOptions" />
              </section>

              <section class="vs-section">
                <div class="vs-section-head">
                  <div><h3>窗口设置</h3><p>覆盖这个版本的窗口模式与分辨率；未设置时跟随全局。</p></div>
                </div>
                <SelectMenu v-model="resMode" class="pg-select vs-wide" aria-label="该版本窗口模式" :options="RES_OPTIONS" />
                <div v-if="resMode === 'windowed'" class="st-row vs-res-row">
                  <div class="pg-field grow"><label>宽度</label><input v-model.number="resWidth" class="pg-input" type="number" min="320" max="4096" /></div>
                  <span class="vs-times">×</span>
                  <div class="pg-field grow"><label>高度</label><input v-model.number="resHeight" class="pg-input" type="number" min="240" max="2160" /></div>
                </div>
                <p v-if="resMode === 'launcher'" class="vs-hint">游戏窗口会使用启动器当前窗口大小，和 PCL 的「与启动器尺寸一致」一样；缩放启动器窗口后下次启动生效。</p>
                <p v-else-if="resMode !== '__global__' && resMode !== 'windowed'" class="vs-hint">宽度与高度仍会写入版本设置，游戏进入该模式后自适应。</p>
                <div class="vs-last-res" :class="{ empty: !lastGameWindow }">
                  <span v-if="lastGameWindow">上次关闭游戏时：<b>{{ lastGameWindow.width }} × {{ lastGameWindow.height }}</b></span>
                  <span v-else>上次关闭游戏时的分辨率会在游戏退出后记录在这里</span>
                  <button v-if="lastGameWindow" type="button" class="pg-btn sm" @click="applyLastGameWindow">套用为窗口尺寸</button>
                </div>
              </section>

              <section class="vs-section">
                <div class="vs-section-head">
                  <div><h3>版本隔离</h3><p>开启后这个版本拥有独立的 mods、存档与配置目录。</p></div>
                  <button
                    type="button" class="res-switch" :class="{ on: isolated }" role="switch" :aria-checked="isolated"
                    :disabled="isolationBusy" aria-label="版本隔离" @click="toggleIsolation"
                  ><i></i></button>
                </div>
                <p class="vs-hint">{{ isolated ? '已开启：当前版本的存档、模组和配置只存放在自己的版本目录里。' : '当前未隔离：与其他未隔离版本共用同一份存档、模组和配置。' }}</p>
              </section>
            </div>

            <div v-else-if="tab === 'advanced'" key="advanced" class="vs-pane">
              <section class="vs-section">
                <div class="vs-section-head">
                  <div><h3>游戏窗口与信息</h3><p>留空即恢复默认；这些设置只影响这个版本。</p></div>
                </div>
                <div class="pg-field">
                  <label>游戏窗口标题</label>
                  <input v-model="windowTitle" class="pg-input" maxlength="100" placeholder="默认使用游戏自己的标题，例如：Minecraft* 1.20.1" />
                </div>
                <div class="pg-field">
                  <label>自定义信息（替换游戏内 version_type 字段）</label>
                  <input v-model="customInfo" class="pg-input" maxlength="100" placeholder="例如：WUHUICL" />
                </div>
              </section>
              <section class="vs-section">
                <div class="vs-section-head">
                  <div><h3>JVM 参数</h3><p>覆盖全局 JVM 参数（-XX 等），不要填内存 -Xmx，内存请在上方分配。</p></div>
                </div>
                <div class="pg-field">
                  <input v-model="jvmArgs" class="pg-input" maxlength="4000" placeholder="留空跟随全局；例如 -XX:+UseG1GC -XX:+UnlockExperimentalVMOptions" />
                </div>
                <div class="vs-section-head vs-gap-top">
                  <div><h3>额外游戏参数</h3><p>追加在游戏启动参数末尾，例如 --fullscreen 或自定义调试参数。</p></div>
                </div>
                <div class="pg-field">
                  <input v-model="extraGameArgs" class="pg-input" maxlength="1000" placeholder="留空不追加；例如 --width 1280 --height 720" />
                </div>
              </section>
            </div>

            <div v-else key="export" class="vs-pane vs-export-pane">
              <div v-if="exportLoading && !exportFormats" class="pg-empty sm">正在读取导出选项与实例内容…</div>
              <template v-else-if="exportFormats">
                <section class="vs-section">
                  <div class="vs-export-meta">
                    <div class="pg-field grow">
                      <label>整合包名称</label>
                      <input v-model="exportName" class="pg-input" maxlength="80" placeholder="留空使用版本名" />
                    </div>
                    <div class="pg-field vs-export-version">
                      <label>整合包版本</label>
                      <input v-model="exportVersion" class="pg-input" maxlength="24" placeholder="1.0.0" />
                    </div>
                  </div>
                </section>

                <section class="vs-section">
                  <div class="vs-section-head">
                    <div><h3>导出格式</h3><p>按接收方选格式：社区平台用 Modrinth / CurseForge，其他启动器用 Prism / MultiMC / MCBBS。</p></div>
                  </div>
                  <div class="vs-export-grid" role="radiogroup" aria-label="导出格式">
                    <button
                      v-for="f in exportFormats.formats" :key="f.id" type="button" class="vs-export-opt"
                      :class="{ on: exportFormat === f.id }" role="radio" :aria-checked="exportFormat === f.id"
                      @click="exportFormat = f.id"
                    >
                      <b>{{ EXPORT_FORMAT_INFO[f.id].label }} <em>{{ EXPORT_FORMAT_INFO[f.id].hint }}</em></b>
                      <small>{{ EXPORT_FORMAT_INFO[f.id].target }}</small>
                    </button>
                  </div>
                </section>

                <section class="vs-section">
                  <div class="vs-section-head">
                    <div><h3>导出内容列表</h3><p>像 PCL 一样按树状勾选：父项控制整组，子项可以单独取消；资源包与光影包会列出将要打进包里的文件。</p></div>
                    <span v-if="previewLoading" class="pg-chip">读取文件清单…</span>
                    <span v-else-if="previewError" class="pg-chip warn" :title="previewError">文件清单读取失败</span>
                  </div>
                  <div class="vs-tree">
                    <div v-for="g in exportTree" :key="g.id" class="vs-tree-group">
                      <label class="vs-tree-row root">
                        <input
                          type="checkbox" class="ui-check"
                          :checked="g.always ? true : groupChecked(g)"
                          :indeterminate.prop="!g.always && groupIndeterminate(g)"
                          :disabled="g.always"
                          @change="toggleGroup(g, ($event.target as HTMLInputElement).checked)"
                        />
                        <span class="vs-tree-text">
                          <b>{{ g.label }}</b>
                          <small>{{ g.hint }}<template v-if="!g.always && categoryCount(g.categories[0])"> · 共 {{ categoryCount(g.categories[0]) }} 个文件</template></small>
                        </span>
                        <template v-if="g.children.length">
                          <em class="vs-tree-subcount">{{ g.children.length }} 项</em>
                        </template>
                      </label>
                      <div v-if="g.children.length" class="vs-tree-children">
                        <label v-for="c in g.children" :key="c.id" class="vs-tree-row child">
                          <input type="checkbox" class="ui-check" :checked="catChecked(c.id)" @change="setCat(c.id, ($event.target as HTMLInputElement).checked)" />
                          <span class="vs-tree-text">
                            <b>{{ c.label }}</b>
                            <small>{{ c.hint }}</small>
                          </span>
                          <em v-if="categoryCount(c.id)" class="vs-tree-count">{{ categoryCount(c.id) }} 个文件</em>
                        </label>
                      </div>
                      <div v-if="g.previewFiles && catChecked(g.categories[0]) && categoryFiles(g.categories[0]).length" class="vs-tree-children vs-tree-files">
                        <div v-for="f in categoryFiles(g.categories[0])" :key="f" class="vs-tree-row file" :title="f">
                          <span class="vs-tree-checkmark" aria-hidden="true">
                            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12 4.5 4.5L19 7" /></svg>
                          </span>
                          <span class="vs-tree-text">
                            <b>{{ baseName(f) }}</b>
                            <small v-if="fileDir(f)">{{ fileDir(f) }}</small>
                          </span>
                        </div>
                        <div v-if="categoryCount(g.categories[0]) > categoryFiles(g.categories[0]).length" class="vs-tree-more">
                          还有 {{ categoryCount(g.categories[0]) - categoryFiles(g.categories[0]).length }} 个文件，导出时一并包含
                        </div>
                      </div>
                    </div>
                  </div>
                </section>

                <details class="vs-section vs-advanced-export">
                  <summary>高级选项</summary>
                  <label class="vs-tree-row advanced-toggle">
                    <input
                      type="checkbox" class="ui-check"
                      :checked="exportFormat === 'local'"
                      @change="exportFormat = ($event.target as HTMLInputElement).checked ? 'local' : 'mrpack'"
                    />
                    <span class="vs-tree-text">
                      <b>打包资源文件，以避免在导入时下载</b>
                      <small>勾选后改用「纯本地包」，模组与资源直接打进整合包，对方不需要联网下载</small>
                    </span>
                  </label>
                </details>

                <div class="vs-export-actions">
                  <button type="button" class="pg-btn" :disabled="exporting" @click="resetExportDefaults">恢复默认</button>
                  <button type="button" class="pg-btn primary vs-export-go" :disabled="exporting || !exportCategories.length" @click="confirmExport">
                    {{ exporting ? '正在开始导出…' : `开始导出为 ${EXPORT_FORMAT_INFO[exportFormat].label}` }}
                  </button>
                </div>
              </template>
            </div>
          </Transition>
        </div>

        <footer class="vs-foot">
          <div class="vs-foot-left">
            <button type="button" class="pg-btn sm" @click="openVersionFolder">打开文件夹</button>
            <span class="vs-foot-path" :title="folder">{{ folder }}</span>
          </div>
          <div class="vs-foot-right">
            <button type="button" class="pg-btn" @click="close">取消</button>
            <button type="button" class="pg-btn primary" :disabled="saving" @click="saveAll">{{ saving ? '保存中…' : '保存设置' }}</button>
          </div>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.vs-mask {
  z-index: var(--z-modal, 1300);
  padding: 28px;
  display: flex;
  align-items: center;
  justify-content: center;
}
.vs-modal {
  width: min(1120px, 100%);
  height: min(860px, 100%);
  max-width: none;
  max-height: none;
  padding: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border-radius: 24px;
  background: var(--m-bg-2, #f7f9f6);
  color: var(--m-text, #171b19);
  box-shadow: 0 32px 90px rgba(15, 20, 17, .28);
}
.vs-head { display: flex; align-items: center; gap: 14px; padding: 20px 26px 16px; border-bottom: 1px solid var(--m-border, rgba(23,27,25,.09)); background: rgba(var(--m-surface-rgb, 255,255,255), .72); }
.vs-head img { width: 46px; height: 46px; border-radius: 12px; object-fit: cover; flex: none; background: rgba(23,27,25,.05); }
.vs-head-main { flex: 1; min-width: 0; }
.vs-head-main h2 { margin: 0; font-size: 18px; font-weight: 760; }
.vs-head-main p { margin: 3px 0 0; font-size: 13px; color: var(--m-text-dim, #5c6660); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.vs-head-main p b { font-weight: 700; color: var(--m-text, #171b19); }
.vs-head-main p span { margin-left: 8px; }
.vs-close { width: 36px; height: 36px; flex: none; display: grid; place-items: center; border: 0; border-radius: 11px; background: rgba(23, 27, 25, .055); color: var(--m-text-2, #424c46); cursor: pointer; transition: background .14s, transform .16s cubic-bezier(.34,1.4,.64,1); }
.vs-close svg { width: 17px; height: 17px; }
.vs-close:hover { background: rgba(23, 27, 25, .1); color: var(--m-text, #171b19); }
.vs-close:active { transform: scale(.92); }
.vs-close:focus-visible { outline: 2px solid var(--m-accent, #2b8a57); outline-offset: 2px; }
.vs-tabs { display: flex; gap: 6px; padding: 10px 26px 0; border-bottom: 1px solid var(--m-border, rgba(23,27,25,.09)); background: rgba(var(--m-surface-rgb, 255,255,255), .45); }
.vs-tabs button { position: relative; padding: 10px 16px 12px; border: 0; background: transparent; color: var(--m-text-dim, #5c6660); font-size: 13.5px; font-weight: 650; cursor: pointer; border-radius: 10px 10px 0 0; transition: color .18s ease, background-color .18s ease; }
.vs-tabs button:hover { color: var(--m-text, #171b19); background: rgba(23, 27, 25, .04); }
.vs-tabs button.on { color: var(--m-accent-ink, #1f5e42); }
.vs-tabs button::after { content: ''; position: absolute; left: 12px; right: 12px; bottom: -1px; height: 3px; border-radius: 3px 3px 0 0; background: var(--m-accent, #2b8a57); transform: scaleX(0); transform-origin: center; transition: transform .26s var(--ease-spring, cubic-bezier(.34,1.38,.64,1)); }
.vs-tabs button.on::after { transform: scaleX(1); }
.vs-tabs button:focus-visible { outline: 2px solid var(--m-accent, #2b8a57); outline-offset: -2px; }
.vs-body { flex: 1; min-height: 0; overflow-y: auto; padding: 20px 26px 24px; }
.vs-pane { display: flex; flex-direction: column; gap: 14px; }
.vs-pane-next-enter-active, .vs-pane-next-leave-active,
.vs-pane-prev-enter-active, .vs-pane-prev-leave-active { transition: opacity .17s ease, transform .22s cubic-bezier(.22, 1, .36, 1); }
.vs-pane-next-enter-from { opacity: 0; transform: translateX(20px); }
.vs-pane-next-leave-to { opacity: 0; transform: translateX(-14px); }
.vs-pane-prev-enter-from { opacity: 0; transform: translateX(-20px); }
.vs-pane-prev-leave-to { opacity: 0; transform: translateX(14px); }
.vs-section { display: flex; flex-direction: column; gap: 10px; padding: 16px 18px; border-radius: 16px; border: 1px solid var(--m-border, rgba(23,27,25,.09)); background: var(--m-card, rgba(255,255,255,.72)); }
.vs-section-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
.vs-section-head h3 { margin: 0; font-size: 14px; font-weight: 720; color: var(--m-text, #171b19); }
.vs-section-head p { margin: 4px 0 0; font-size: 12.5px; line-height: 1.55; color: var(--m-text-dim, #5c6660); }
.vs-seg { align-self: flex-start; flex-wrap: wrap; }
.vs-wide { width: 100%; }
.vs-res-row { align-items: flex-end; }
.vs-last-res { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; padding: 9px 11px; border-radius: 10px; border: 1px solid rgba(23, 27, 25, .07); background: rgba(var(--m-accent-rgb, 45, 106, 79), .07); font-size: 12.5px; color: var(--m-text-2, #424c46); }
.vs-last-res b { color: var(--m-text, #171b19); font-variant-numeric: tabular-nums; }
.vs-last-res.empty { background: rgba(23, 27, 25, .035); color: var(--m-text-dim, #5c6660); }
.vs-times { padding-bottom: 9px; font-size: 13px; color: var(--m-text-dim, #5c6660); }
.vs-hint { margin: 0; font-size: 12.5px; color: var(--m-text-dim, #5c6660); line-height: 1.55; }
.vs-gap-top { margin-top: 6px; }
.vs-export-meta { display: flex; gap: 14px; align-items: flex-end; }
.vs-export-version { width: 160px; flex: none; }
.vs-export-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 10px; }
.vs-export-opt { display: flex; flex-direction: column; gap: 4px; padding: 11px 13px; border-radius: 12px; border: 1px solid var(--m-border, rgba(23,27,25,.09)); background: rgba(23, 27, 25, .025); text-align: left; cursor: pointer; transition: border-color .16s, background .16s, transform .18s cubic-bezier(.34,1.4,.64,1), box-shadow .16s; }
.vs-export-opt:hover { border-color: var(--m-border-strong, rgba(23,27,25,.16)); }
.vs-export-opt:active { transform: scale(.985); }
.vs-export-opt.on { border-color: var(--m-accent, #2b8a57); background: var(--m-accent-soft, rgba(43,138,87,.1)); box-shadow: inset 0 0 0 1px rgba(var(--m-accent-rgb, 43,138,87), .16); }
.vs-export-opt b { font-size: 13px; font-weight: 700; color: var(--m-text, #171b19); }
.vs-export-opt b em { font-style: normal; font-weight: 500; margin-left: 4px; font-size: 11.5px; color: var(--m-text-dim, #5c6660); }
.vs-export-opt small { font-size: 12px; line-height: 1.5; color: var(--m-text-dim, #5c6660); }
.vs-tree { display: flex; flex-direction: column; gap: 2px; }
.vs-tree-group { display: flex; flex-direction: column; }
.vs-tree-row { display: flex; align-items: flex-start; gap: 9px; padding: 7px 8px; border-radius: 9px; cursor: pointer; transition: background-color .14s ease; }
.vs-tree-row:hover { background: rgba(23, 27, 25, .04); }
.vs-tree-row.root { align-items: center; padding: 8px 8px; }
.vs-tree-row.root b { font-size: 13.5px; }
.vs-tree-row.child { margin-left: 26px; cursor: pointer; }
.vs-tree-row.child b { font-size: 13px; font-weight: 650; }
.vs-tree-row.file { align-items: center; margin-left: 52px; padding: 5px 8px; cursor: default; }
.vs-tree-row.file:hover { background: transparent; }
.vs-tree-row.file b { font-size: 12.5px; font-weight: 550; color: var(--m-text-2, #424c46); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.vs-tree-row :deep(input.ui-check) { margin-top: 2px; }
.vs-tree-row.root :deep(input.ui-check), .vs-tree-row.file :deep(input.ui-check) { margin-top: 0; }
.vs-tree-text { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: 8px; flex-wrap: wrap; }
.vs-tree-text b { color: var(--m-text, #171b19); }
.vs-tree-text small { font-size: 12px; color: var(--m-text-dim, #5c6660); line-height: 1.45; }
.vs-tree-subcount, .vs-tree-count { font-style: normal; font-size: 12px; color: var(--m-text-dim, #5c6660); font-variant-numeric: tabular-nums; white-space: nowrap; }
.vs-tree-children { display: flex; flex-direction: column; }
.vs-tree-files { margin-top: 2px; }
.vs-tree-checkmark { width: 17px; height: 17px; flex: none; display: grid; place-items: center; border-radius: 5px; background: var(--m-accent-deep, #1f6b43); color: #fff; }
.vs-tree-checkmark svg { width: 11px; height: 11px; }
.vs-tree-more { margin-left: 52px; padding: 4px 8px 8px; font-size: 12px; color: var(--m-text-dim, #5c6660); }
.vs-advanced-export summary { cursor: pointer; font-size: 13.5px; font-weight: 700; color: var(--m-text, #171b19); list-style: none; display: flex; align-items: center; gap: 6px; }
.vs-advanced-export summary::-webkit-details-marker { display: none; }
.vs-advanced-export summary::before { content: '›'; font-size: 17px; line-height: 1; color: var(--m-text-dim, #5c6660); transition: transform .2s var(--ease-spring, cubic-bezier(.34,1.38,.64,1)); }
.vs-advanced-export[open] summary::before { transform: rotate(90deg); }
.vs-advanced-export .advanced-toggle { margin-top: 6px; cursor: pointer; }
.vs-export-actions { display: flex; justify-content: flex-end; gap: 10px; padding: 2px 0 4px; }
.vs-export-go { min-width: 240px; }
.vs-foot { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 14px 26px; border-top: 1px solid var(--m-border, rgba(23,27,25,.09)); background: rgba(var(--m-surface-rgb, 255,255,255), .72); }
.vs-foot-left { display: flex; align-items: center; gap: 10px; min-width: 0; flex: 1; }
.vs-foot-path { font-size: 12px; color: var(--m-text-dim, #5c6660); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-variant-numeric: tabular-nums; }
.vs-foot-right { display: flex; gap: 8px; flex-wrap: wrap; }
@media (max-width: 720px) {
  .vs-mask { padding: 12px; }
  .vs-modal { width: 100%; height: 100%; border-radius: 18px; }
  .vs-export-meta { flex-direction: column; align-items: stretch; }
  .vs-export-version { width: auto; }
  .vs-foot { flex-direction: column; align-items: stretch; }
  .vs-foot-path { display: none; }
}
@media (prefers-reduced-motion: reduce) {
  .vs-close, .vs-tabs button, .vs-tabs button::after, .vs-export-opt, .vs-advanced-export summary::before { transition: none; }
  .vs-pane-next-enter-active, .vs-pane-next-leave-active,
  .vs-pane-prev-enter-active, .vs-pane-prev-leave-active { transition: none; }
}
</style>