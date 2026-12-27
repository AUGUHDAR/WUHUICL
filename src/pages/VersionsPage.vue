<script setup lang="ts">
import { uiConfirm, uiPrompt } from '../uiDialog';
import { computed, ref } from 'vue';
import { openDir, removeVersion, renameVersion } from '../api';
import { launchInstance } from '../launchActions';
import { isLaunchActive, launchStateForInstance } from '@shared/launchTracking';
import {
    displayVersionName,
    isFavorite,
    selectInstance,
    selectedInstance,
    store,
    toast,
    toggleFavorite,
    versionIconUrl
} from '../store';
import { groupVersionsByFolder, loaderLabelOf, matchesVersionQuery } from '../modernUi';
import { openVersionSettings } from '../versionSettings';
import type { InstalledVersion } from '@shared/types';

const query = ref('');
const current = computed(() => selectedInstance.value || null);
const activeFolder = computed(() => (store.settings?.activeFolder || store.settings?.gameDir || '').replaceAll('\\', '/').replace(/\/$/, '').toLowerCase());

const groups = computed(() => {
    const list = store.installed.filter((v) => matchesVersionQuery(v, query.value));
    return groupVersionsByFolder(list, store.settings?.activeFolder || store.settings?.gameDir || '');
});

function stateOf(v: InstalledVersion) {
    return launchStateForInstance(store.launchStates, v.id, v.folder ?? '');
}
function isBusy(v: InstalledVersion) {
    const s = stateOf(v)?.status;
    return s === 'launching' || s === 'waiting-window';
}
function isRunning(v: InstalledVersion) {
    return stateOf(v)?.status === 'running';
}
function launchLabel(v: InstalledVersion) {
    const s = stateOf(v);
    if (s?.status === 'running') return '运行中';
    if (s?.status === 'waiting-window') return '等待窗口';
    if (s?.status === 'launching') {
        const repairing = store.progress?.stage === 'repair' || /补全|修复/.test(store.progress?.text || '');
        return repairing ? '补全中' : '启动中';
    }
    return v.incomplete ? '补全' : '启动';
}

function isCurrent(v: InstalledVersion) {
    return !!current.value && current.value.id === v.id && (current.value.folder || '') === (v.folder || '');
}
function isActiveFolder(folder: string) {
    return (folder || '').replaceAll('\\', '/').replace(/\/$/, '').toLowerCase() === activeFolder.value;
}
function folderTitle(folder: string) {
    if (!folder) return '默认文件夹';
    if (isActiveFolder(folder)) return '当前文件夹';
    const parts = folder.split(/[\\/]/).filter(Boolean);
    return parts[parts.length - 1] || folder;
}
function iconOf(v: InstalledVersion) {
    return versionIconUrl(v) || '/loaders/grass.png';
}

async function makeCurrent(v: InstalledVersion) {
    try { await selectInstance(v.id, v.folder); toast(`已切换到 ${displayVersionName(v)}`, 'success'); }
    catch (e) { toast('切换失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
}

async function launch(v: InstalledVersion) {
    const s = stateOf(v);
    if (s?.status === 'running') { toast('这个版本已经在运行了，可以选另一个版本多开', 'info'); return; }
    if (isBusy(v)) return;
    if (!store.selectedAccount) { toast('请先选择或添加账号', 'error'); store.currentView = 'accounts'; return; }
    const folder = v.folder ?? '';
    await launchInstance({ id: v.id, folder, switchSelection: true });
}

async function openFolder(v: InstalledVersion) {
    try { await openDir('', v.folder); } catch (e) { toast('打开失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
}

async function rename(v: InstalledVersion) {
    const next = await uiPrompt({ title: '重命名版本', label: '版本名称', value: v.id, confirmText: '保存' });
    if (!next || next.trim() === v.id) return;
    try { await renameVersion(v.id, next.trim(), v.folder); toast('已重命名', 'success'); store.installed = await (await import('../api')).getInstalled(); }
    catch (e) { toast('重命名失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
}

async function remove(v: InstalledVersion) {
    if (isLaunchActive(stateOf(v))) { toast('运行中的版本不能删除', 'error'); return; }
    if (!(await uiConfirm({ title: `删除版本「${displayVersionName(v)}」？`, message: '会删除这个版本目录里的文件，无法在这里撤销。', confirmText: '删除', danger: true }))) return;
    try { await removeVersion(v.id, v.folder); store.installed = store.installed.filter((x) => !(x.id === v.id && (x.folder || '') === (v.folder || ''))); toast('已删除', 'success'); }
    catch (e) { toast('删除失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
}

function goDownload() {
    sessionStorage.setItem('wuhuicl.download.autorun', '');
    store.currentView = 'game-download';
}

async function toggleFav(v: InstalledVersion) {
    await toggleFavorite(v.id, v.folder);
}
</script>

<template>
  <section class="pg pg--content">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">版本</h1>
        <p class="pg-sub">{{ store.installed.length }} 个已安装版本 · 双击直接启动</p>
      </div>
      <div class="pg-actions">
        <label class="pg-search">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg>
          <input v-model="query" placeholder="搜索版本、加载器或整合包" aria-label="搜索版本" />
        </label>
        <button type="button" class="pg-btn primary" @click="goDownload">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v12M7 11l5 5 5-5"/><path d="M4 20h16"/></svg>
          下载新版本
        </button>
      </div>
    </header>

    <div v-if="!groups.length" class="pg-empty">
      <img :src="'/loaders/grass.png'" alt="" />
      <b>{{ query ? '没有匹配的版本' : '还没有已安装版本' }}</b>
      <span>{{ query ? '换个关键词试试' : '去下载一个游戏版本，或导入整合包' }}</span>
      <button v-if="!query" type="button" class="pg-btn primary" @click="goDownload">下载新版本</button>
    </div>

    <div v-else class="mv-groups">
      <div v-for="g in groups" :key="g.folder" class="mv-group">
        <div class="mv-group-head"><span>{{ folderTitle(g.folder) }}</span><em>{{ g.items.length }}</em></div>
        <div class="mv-list">
          <div v-for="v in g.items" :key="v.id" class="mv-row" :class="{ current: isCurrent(v) }" @dblclick="launch(v)">
            <img class="mv-ico" :src="iconOf(v)" alt="" :data-shared-target="isCurrent(v) ? 'version-icon' : undefined" @error="($event.target as HTMLImageElement).src='/loaders/grass.png'" />
            <div class="mv-main">
              <div class="mv-name">
                <span>{{ displayVersionName(v) }}</span>
                <span v-if="isCurrent(v)" class="mv-tag">当前</span>
                <span v-if="v.incomplete || v.failed" class="mv-tag warn">{{ v.incomplete ? '需补全' : '需检查' }}</span>
                <span v-if="isRunning(v)" class="mv-tag">运行中</span>
              </div>
              <div class="mv-meta">
                <span>Minecraft {{ v.mcVersion }}</span><i></i><span>{{ loaderLabelOf(v.loader) }}</span>
                <template v-if="v.modpackName"><i></i><span>{{ v.modpackName }}</span></template>
              </div>
            </div>
            <div class="mv-actions">
              <button type="button" class="pg-btn sm mv-settings-btn" title="版本设置：内存、Java、窗口、隔离、高级参数与导出整合包" @click="openVersionSettings(v)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .34 1.87l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06A1.7 1.7 0 0 0 15 19.4a1.7 1.7 0 0 0-1 .6 1.7 1.7 0 0 0-.4 1.1V21a2 2 0 1 1-4 0v-.09A1.7 1.7 0 0 0 8.6 19.4a1.7 1.7 0 0 0-1.87.34l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.7 1.7 0 0 0 4.6 15a1.7 1.7 0 0 0-.6-1 1.7 1.7 0 0 0-1.1-.4H3a2 2 0 1 1 0-4h.09A1.7 1.7 0 0 0 4.6 8.6a1.7 1.7 0 0 0-.34-1.87l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.7 1.7 0 0 0 9 4.6a1.7 1.7 0 0 0 1-.6 1.7 1.7 0 0 0 .4-1.1V3a2 2 0 1 1 4 0v.09A1.7 1.7 0 0 0 15.4 4.6a1.7 1.7 0 0 0 1.87-.34l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.7 1.7 0 0 0 19.4 9c.14.37.4.7.74.94.33.24.73.37 1.14.37H21a2 2 0 1 1 0 4h-.09a1.7 1.7 0 0 0-1.51.69Z"/></svg>
                设置
              </button>
              <button type="button" class="mv-ico-btn" :class="{ on: isFavorite(v.id, v.folder) }" :title="isFavorite(v.id, v.folder) ? '取消收藏' : '收藏'" @click="toggleFav(v)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="m12 3 2.8 5.7 6.2.9-4.5 4.4 1 6.2-5.5-2.9-5.5 2.9 1-6.2L3 9.6l6.2-.9Z"/></svg>
              </button>
              <button type="button" class="mv-ico-btn" title="重命名" @click="rename(v)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4Z"/></svg>
              </button>
              <button type="button" class="mv-ico-btn" title="打开文件夹" @click="openFolder(v)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/></svg>
              </button>
              <button type="button" class="mv-ico-btn danger" title="删除" @click="remove(v)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/></svg>
              </button>
              <button v-if="!isCurrent(v)" type="button" class="pg-btn sm" @click="makeCurrent(v)">设为当前</button>
              <button type="button" class="pg-btn sm" :class="{ primary: !isBusy(v) && !isRunning(v) }" :disabled="isBusy(v)" @click="launch(v)">
                {{ launchLabel(v) }}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>