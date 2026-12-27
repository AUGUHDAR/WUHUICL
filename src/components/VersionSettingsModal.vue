<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import {
    errText, exportPack, exportPackFormats, getSystemInfo, listJava, openDir, setVersionIsolation,
    setVersionJava, setVersionOverrides, setVersionResolution
} from '../api';
import { refreshInstalled, store, toast, versionIconUrl } from '../store';
import { displayVersionName } from '../store';
import { loaderLabelOf } from '../modernUi';
import { uiConfirm } from '../uiDialog';
import { instanceCenter, openInstanceCenter } from '../instanceCenter';
import { versionSettings } from '../versionSettings';
import SelectMenu from './SelectMenu.vue';
import type {
    GameResolution, InstalledVersion, JavaInfo, PackExportFormat, PackExportFormats, VersionOverridesPatch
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
const tab = ref<TabKey>('basic');

// ---- 内存 ----
const totalMem = ref(16384);
const maxMem = computed(() => Math.max(2048, Math.floor((totalMem.value - 512) / 512) * 512));
const memoryMode = ref<'global' | 'custom'>('global');
const memoryMB = ref(4096);
const autoMem = computed(() => {
    const quarter = totalMem.value * 0.25;
    return Math.min(8192, Math.max(2048, Math.round(quarter / 512) * 512));
});
const globalMemText = computed(() => {
    const s = store.settings;
    if (!s) return '跟随全局';
    if (s.memoryAuto !== false) return `跟随全局（自动约 ${(autoMem.value / 1024).toFixed(0)} GB）`;
    return `跟随全局（${((s.memoryMB || 4096) / 1024).toFixed(1)} GB）`;
});
const memQuick = [2048, 4096, 6144, 8192, 10240];
const memPct = computed({
    get: () => memoryMB.value,
    set: (v: number) => { memoryMB.value = clampMem(Number(v)); }
});
function clampMem(v: number) {
    return Math.min(maxMem.value, Math.max(512, Math.round((Number.isFinite(v) ? v : 4096) / 512) * 512));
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
    { value: 'maximized', label: '最大化' },
    { value: 'fullscreen', label: '全屏' }
];
const resMode = ref<string>('__global__');
const resWidth = ref(854);
const resHeight = ref(480);
const isolated = ref(false);
const isolationBusy = ref(false);

// ---- 高级参数 ----
const windowTitle = ref('');
const customInfo = ref('');
const jvmArgs = ref('');
const extraGameArgs = ref('');

// ---- 导出整合包 ----
const exportFormats = ref<PackExportFormats | null>(null);
const exportLoading = ref(false);
const exportFormat = ref<PackExportFormat>('mrpack');
const exportCategories = ref<string[]>([]);
const exportName = ref('');
const exporting = ref(false);
const EXPORT_FORMAT_INFO: Record<PackExportFormat, { label: string; hint: string; target: string }> = {
    mrpack: { label: 'Modrinth 整合包', hint: '.mrpack', target: 'Modrinth、PCL、HMCL、Prism、FCL 都能导入，通用性最好。' },
    curseforge: { label: 'CurseForge 整合包', hint: '.zip', target: 'CurseForge App、PCL、HMCL、Prism、FCL 都能导入。' },
    multimc: { label: 'Prism / MultiMC 实例包', hint: '.zip', target: 'Prism Launcher 与 MultiMC 专用（HMCL 也认）。' },
    mcbbs: { label: 'MCBBS 整合包', hint: '.zip', target: 'HMCL、PCL、FCL 可导入，附带 CurseForge 清单兜底。' },
    local: { label: '纯本地包（零联网）', hint: '.mrpack', target: '所有文件直接打进包内，对方导入时完全不需要联网。' }
};
const exportNeedsScan = computed(() => exportFormat.value !== 'local');

const saving = ref(false);

function initFromVersion(v: InstalledVersion | null) {
    if (!v) return;
    memoryMode.value = v.memoryMB ? 'custom' : 'global';
    memoryMB.value = clampMem(v.memoryMB || store.settings?.memoryMB || autoMem.value || 4096);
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
}

function close() {
    versionSettings.target = null;
}

async function loadAux() {
    void getSystemInfo().then((s) => { if (s?.totalMemMB) totalMem.value = s.totalMemMB; }).catch(() => undefined);
    javaLoading.value = true;
    try { javas.value = (await listJava()) || []; } catch { javas.value = []; }
    finally { javaLoading.value = false; }
}

async function ensureExportData() {
    if (exportFormats.value || exportLoading.value) return;
    exportLoading.value = true;
    try {
        const f = await exportPackFormats();
        exportFormats.value = f;
        exportCategories.value = [...f.defaultCategories];
        const preferred = f.formats.find((x) => x.default)?.id;
        if (preferred) exportFormat.value = preferred;
    } catch (e) {
        toast('读取导出选项失败：' + errText(e), 'error');
    } finally { exportLoading.value = false; }
}
function toggleExportCategory(id: string) {
    const i = exportCategories.value.indexOf(id);
    if (i >= 0) exportCategories.value.splice(i, 1);
    else exportCategories.value.push(id);
}
watch(tab, (t) => { if (t === 'export') void ensureExportData(); });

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
    if (memoryMode.value === 'custom' && (memoryMB.value < 512 || memoryMB.value > 65536)) {
        toast('内存必须在 0.5 GB 到 64 GB 之间', 'error');
        return;
    }
    saving.value = true;
    const id = versionId.value;
    const f = folder.value;
    try {
        const patch: VersionOverridesPatch = {
            memoryMB: memoryMode.value === 'custom' ? clampMem(memoryMB.value) : null,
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

async function confirmExport() {
    if (exporting.value || !version.value) return;
    exporting.value = true;
    try {
        await exportPack(versionId.value, folder.value, {
            format: exportFormat.value,
            name: exportName.value.trim() || versionId.value,
            version: '1.0.0',
            categories: exportNeedsScan.value ? exportCategories.value : undefined
        });
        toast('已开始导出，进度可在任务中心查看', 'success');
        close();
    } catch (e) { toast('导出失败：' + errText(e), 'error'); }
    finally { exporting.value = false; }
}

async function openVersionFolder() {
    try { await openDir('', folder.value); } catch (e) { toast('打开失败：' + errText(e), 'error'); }
}
function openCenter() {
    const t = target.value;
    if (!t) return;
    close();
    instanceCenter.target = null;
    void openInstanceCenter({ id: t.id, folder: t.folder }, 'overview');
}

onMounted(() => {
    initFromVersion(version.value);
    void loadAux();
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
          <button type="button" role="tab" :aria-selected="tab === 'basic'" :class="{ on: tab === 'basic' }" @click="tab = 'basic'">基础设置</button>
          <button type="button" role="tab" :aria-selected="tab === 'advanced'" :class="{ on: tab === 'advanced' }" @click="tab = 'advanced'">高级参数</button>
          <button type="button" role="tab" :aria-selected="tab === 'export'" :class="{ on: tab === 'export' }" @click="tab = 'export'">导出整合包</button>
        </div>

        <div class="vs-body">
          <template v-if="tab === 'basic'">
            <section class="vs-section">
              <div class="vs-section-head">
                <div><h3>内存分配</h3><p>只对这个版本生效；不单独设置时跟随全局内存。</p></div>
                <span class="pg-chip">{{ (totalMem / 1024).toFixed(0) }} GB 物理内存</span>
              </div>
              <div class="pg-tabs vs-seg">
                <button type="button" :class="{ on: memoryMode === 'global' }" @click="memoryMode = 'global'">{{ globalMemText }}</button>
                <button type="button" :class="{ on: memoryMode === 'custom' }" @click="memoryMode = 'custom'; memoryMB = clampMem(store.settings?.memoryMB || autoMem)">单独设置</button>
              </div>
              <div class="st-mem vs-mem" :class="{ disabled: memoryMode !== 'custom' }">
                <div class="st-mem-top">
                  <span class="st-mem-val">{{ (memoryMB / 1024).toFixed(1) }} <small>GB</small></span>
                  <button type="button" class="pg-btn sm" :disabled="memoryMode !== 'custom'" @click="memoryMB = clampMem(autoMem)">推荐 {{ (autoMem / 1024).toFixed(0) }} GB</button>
                </div>
                <input
                  class="st-mem-range" type="range" :min="512" :max="maxMem" step="512"
                  :value="memoryMB" :disabled="memoryMode !== 'custom'"
                  :style="{ '--fill': `${((memoryMB - 512) / Math.max(1, maxMem - 512)) * 100}%` }"
                  aria-label="该版本内存"
                  @input="memPct = Number(($event.target as HTMLInputElement).value)"
                />
                <div class="st-mem-scale"><span>0.5 GB</span><span>可分配上限 {{ (maxMem / 1024).toFixed(1) }} GB</span><span>{{ (maxMem / 1024).toFixed(1) }} GB</span></div>
                <div class="st-row st-wrap">
                  <button class="pg-btn sm" :disabled="memoryMode !== 'custom'" @click="memoryMB = clampMem(memoryMB - 512)">− 0.5 GB</button>
                  <input class="pg-input sm st-mem-num" type="number" :min="512" :max="maxMem" step="512" :value="memoryMB" :disabled="memoryMode !== 'custom'" aria-label="该版本内存 MB" @change="memoryMB = clampMem(Number(($event.target as HTMLInputElement).value))" /><span class="st-unit">MB</span>
                  <button class="pg-btn sm" :disabled="memoryMode !== 'custom'" @click="memoryMB = clampMem(memoryMB + 512)">+ 0.5 GB</button>
                </div>
                <div class="st-mem-chips">
                  <button v-for="m in memQuick" :key="m" type="button" class="dl-chip" :class="{ on: memoryMode === 'custom' && memoryMB === m }" :disabled="memoryMode !== 'custom' || m > maxMem" @click="memoryMB = clampMem(m)">{{ m / 1024 }} GB</button>
                </div>
              </div>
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
              <p v-if="resMode !== '__global__' && resMode !== 'windowed'" class="vs-hint">宽度与高度仍会写入版本设置，游戏进入该模式后自适应。</p>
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
          </template>

          <template v-else-if="tab === 'advanced'">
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
          </template>

          <template v-else>
            <section class="vs-section">
              <div class="vs-section-head">
                <div><h3>导出为整合包</h3><p>打包成别的启动器能直接导入的格式；进度会显示在右上角任务中心。</p></div>
              </div>
              <div v-if="exportLoading" class="pg-empty sm">正在读取导出选项…</div>
              <template v-else-if="exportFormats">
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
                <div class="pg-field">
                  <label>整合包名称</label>
                  <input v-model="exportName" class="pg-input" maxlength="80" placeholder="留空使用版本名" />
                </div>
                <template v-if="exportNeedsScan && exportFormats.categories.length">
                  <div class="pg-field">
                    <label>打包内容</label>
                    <div class="vs-cat-grid">
                      <label v-for="c in exportFormats.categories" :key="c.id" class="cm-check">
                        <input type="checkbox" :checked="exportCategories.includes(c.id)" @change="toggleExportCategory(c.id)" />
                        {{ c.label }}
                      </label>
                    </div>
                  </div>
                </template>
                <button type="button" class="pg-btn primary vs-wide" :disabled="exporting" @click="confirmExport">
                  {{ exporting ? '正在开始导出…' : `导出为 ${EXPORT_FORMAT_INFO[exportFormat].label}` }}
                </button>
              </template>
            </section>
          </template>
        </div>

        <footer class="vs-foot">
          <div class="vs-foot-left">
            <button type="button" class="pg-btn sm" @click="openCenter">实例中心</button>
            <button type="button" class="pg-btn sm" @click="openVersionFolder">打开文件夹</button>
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
.vs-mask { z-index: var(--z-modal, 1300); }
.vs-modal {
  width: min(680px, calc(100vw - 40px));
  height: min(760px, calc(100vh - 48px));
  max-width: none;
  max-height: none;
  padding: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border-radius: 20px;
  background: var(--m-bg-2, #f7f9f6);
  color: var(--m-text, #171b19);
  box-shadow: 0 32px 90px rgba(15, 20, 17, .28);
}
.vs-head { display: flex; align-items: center; gap: 12px; padding: 16px 20px; border-bottom: 1px solid var(--m-border, rgba(23,27,25,.09)); background: rgba(var(--m-surface-rgb, 255,255,255), .72); }
.vs-head img { width: 42px; height: 42px; border-radius: 11px; object-fit: cover; flex: none; background: rgba(23,27,25,.05); }
.vs-head-main { flex: 1; min-width: 0; }
.vs-head-main h2 { margin: 0; font-size: 16px; font-weight: 750; }
.vs-head-main p { margin: 3px 0 0; font-size: 12.5px; color: var(--m-text-dim, #5c6660); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.vs-head-main p b { font-weight: 680; color: var(--m-text, #171b19); }
.vs-head-main p span { margin-left: 6px; }
.vs-close { width: 34px; height: 34px; flex: none; display: grid; place-items: center; border: 0; border-radius: 10px; background: rgba(23, 27, 25, .055); color: var(--m-text-2, #424c46); cursor: pointer; transition: background .14s, transform .16s cubic-bezier(.34,1.4,.64,1); }
.vs-close svg { width: 16px; height: 16px; }
.vs-close:hover { background: rgba(23, 27, 25, .1); color: var(--m-text, #171b19); }
.vs-close:active { transform: scale(.92); }
.vs-close:focus-visible { outline: 2px solid var(--m-accent, #2b8a57); outline-offset: 2px; }
.vs-tabs { display: flex; gap: 4px; padding: 10px 20px 0; border-bottom: 1px solid var(--m-border, rgba(23,27,25,.09)); background: rgba(var(--m-surface-rgb, 255,255,255), .45); }
.vs-tabs button { position: relative; padding: 9px 14px 11px; border: 0; background: transparent; color: var(--m-text-dim, #5c6660); font-size: 13px; font-weight: 650; cursor: pointer; border-radius: 9px 9px 0 0; transition: color .14s, background .14s; }
.vs-tabs button:hover { color: var(--m-text, #171b19); background: rgba(23, 27, 25, .04); }
.vs-tabs button.on { color: var(--m-accent-ink, #1f5e42); }
.vs-tabs button.on::after { content: ''; position: absolute; left: 12px; right: 12px; bottom: -1px; height: 3px; border-radius: 3px 3px 0 0; background: var(--m-accent, #2b8a57); }
.vs-tabs button:focus-visible { outline: 2px solid var(--m-accent, #2b8a57); outline-offset: -2px; }
.vs-body { flex: 1; min-height: 0; overflow-y: auto; padding: 18px 20px 20px; display: flex; flex-direction: column; gap: 14px; }
.vs-section { display: flex; flex-direction: column; gap: 10px; padding: 14px 16px; border-radius: 14px; border: 1px solid var(--m-border, rgba(23,27,25,.09)); background: var(--m-card, rgba(255,255,255,.72)); }
.vs-section-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
.vs-section-head h3 { margin: 0; font-size: 13.5px; font-weight: 720; color: var(--m-text, #171b19); }
.vs-section-head p { margin: 3px 0 0; font-size: 12px; line-height: 1.5; color: var(--m-text-dim, #5c6660); }
.vs-seg { align-self: flex-start; flex-wrap: wrap; }
.vs-wide { width: 100%; }
.vs-mem { margin: 0; padding: 12px 14px; border-radius: 12px; background: rgba(23, 27, 25, .035); }
.vs-res-row { align-items: flex-end; }
.vs-times { padding-bottom: 9px; font-size: 13px; color: var(--m-text-dim, #5c6660); }
.vs-hint { margin: 0; font-size: 12px; color: var(--m-text-dim, #5c6660); line-height: 1.55; }
.vs-gap-top { margin-top: 6px; }
.vs-export-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
.vs-export-opt { display: flex; flex-direction: column; gap: 3px; padding: 10px 12px; border-radius: 11px; border: 1px solid var(--m-border, rgba(23,27,25,.09)); background: rgba(23, 27, 25, .025); text-align: left; cursor: pointer; transition: border-color .14s, background .14s, transform .16s cubic-bezier(.34,1.4,.64,1); }
.vs-export-opt:hover { border-color: var(--m-border-strong, rgba(23,27,25,.16)); }
.vs-export-opt:active { transform: scale(.985); }
.vs-export-opt.on { border-color: var(--m-accent, #2b8a57); background: var(--m-accent-soft, rgba(43,138,87,.1)); }
.vs-export-opt b { font-size: 12.5px; font-weight: 680; color: var(--m-text, #171b19); }
.vs-export-opt b em { font-style: normal; font-weight: 500; margin-left: 4px; font-size: 11.5px; color: var(--m-text-dim, #5c6660); }
.vs-export-opt small { font-size: 11.5px; line-height: 1.45; color: var(--m-text-dim, #5c6660); }
.vs-cat-grid { display: flex; flex-wrap: wrap; gap: 8px 14px; }
.vs-foot { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 12px 20px; border-top: 1px solid var(--m-border, rgba(23,27,25,.09)); background: rgba(var(--m-surface-rgb, 255,255,255), .72); }
.vs-foot-left, .vs-foot-right { display: flex; gap: 8px; flex-wrap: wrap; }
@media (max-width: 620px) {
  .vs-modal { width: calc(100vw - 20px); height: calc(100vh - 28px); }
  .vs-export-grid { grid-template-columns: 1fr; }
  .vs-foot { flex-direction: column; align-items: stretch; }
}
@media (prefers-reduced-motion: reduce) {
  .vs-close, .vs-tabs button, .vs-export-opt { transition: none; }
}
</style>