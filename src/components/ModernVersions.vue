<script setup lang="ts">
import { computed, ref } from 'vue';
import { launchGame, openDir, removeVersion } from '../api';
import { launchWithMinecraft2ShellCheck } from '../minecraft2ShellLaunch';
import {
    displayVersionName,
    isFavorite,
    selectInstance,
    selectedInstance,
    store,
    toast,
    versionIconUrl
} from '../store';
import { groupVersionsByFolder, loaderLabelOf, matchesVersionQuery, type VersionRow } from '../modernUi';
import type { InstalledVersion } from '@shared/types';

const query = ref('');
const current = computed(() => selectedInstance.value|| null);
const activeFolder = computed(() => (store.settings?.activeFolder || store.settings?.gameDir || '').replaceAll('\\', '/').replace(/\/$/, '').toLowerCase());

const groups = computed(() => {
    const list = store.installed.filter((v) => matchesVersionQuery(v, query.value));
    return groupVersionsByFolder(list, store.settings?.activeFolder || store.settings?.gameDir || '');
});

const launchingId = computed(() => {
    const s = store.launchState?.status;
    if (s !== 'launching' && s !== 'waiting-window') return '';
    return store.launchingVersionId || '';
});
const running = computed(() => store.launchState?.status === 'running');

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

async function makeCurrent(v: InstalledVersion) {
    try { await selectInstance(v.id, v.folder); toast(`已切换到 ${displayVersionName(v)}`, 'success'); }
    catch (e) { toast('切换失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
}

async function launch(v: InstalledVersion) {
    if (launchingId.value) return;
    if (!store.selectedAccount) { toast('请先选择或添加账号', 'error'); store.currentView = 'accounts'; return; }
    const folder = v.folder ?? '';
    await launchWithMinecraft2ShellCheck({ id: v.id, folder, createCommandWorld: false }, async () => {
        await selectInstance(v.id, folder);
        store.launchingVersionId = v.id;
        store.launchingFolder = folder;
        store.launchState = { status: 'launching', text: '正在准备启动…' };
        try { await launchGame(v.id, undefined, folder, false); }
        catch (error) { store.launchState = { status: 'error', text: error instanceof Error ? error.message : String(error) }; throw error; }
    });
}

async function openFolder(v: InstalledVersion) {
    try { await openDir('', v.folder); } catch (e) { toast('打开失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
}

async function remove(v: InstalledVersion) {
    if (launchingId.value === v.id || (running.value && store.launchingVersionId === v.id)) { toast('运行中的版本不能删除', 'error'); return; }
    if (!window.confirm(`删除版本「${displayVersionName(v)}」？`)) return;
    try { await removeVersion(v.id, v.folder); toast('已删除', 'success'); }
    catch (e) { toast('删除失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
}

function goDownload() {
    sessionStorage.setItem('kamucl.game.tab', 'download');
    store.currentView = 'game-download' as any;
}

function toggleFav(v: InstalledVersion) {
    try { toggleFavorite(v.id); } catch { /* 旧版无收藏时忽略 */ }
}
import { toggleFavorite } from '../store';
</script>

<template>
  <section class="mv">
    <header class="mv-head">
      <div>
        <h1>版本</h1>
        <p>{{ store.installed.length }} 个已安装版本</p>
      </div>
      <div class="mv-head-actions">
        <div class="mv-search">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg>
          <input v-model="query" placeholder="搜索版本" aria-label="搜索版本" />
        </div>
        <button type="button" class="mv-btn primary" @click="goDownload">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v12M7 11l5 5 5-5"/><path d="M4 20h16"/></svg>
          下载新版本
        </button>
      </div>
    </header>

    <div v-if="!groups.length" class="mv-empty">
      <img src="/loaders/grass.png" alt="" />
      <b>{{ query ? '没有匹配的版本' : '还没有已安装版本' }}</b>
      <span>{{ query ? '换个关键词试试' : '去版本页下载或导入一个实例' }}</span>
      <button v-if="!query" type="button" class="mv-btn primary" @click="goDownload">下载新版本</button>
    </div>

    <div v-else class="mv-groups">
      <div v-for="g in groups" :key="g.folder" class="mv-group">
        <div class="mv-group-head"><span>{{ folderTitle(g.folder) }}</span><em>{{ g.items.length }}</em></div>
        <div class="mv-list">
          <div v-for="row in g.items" :key="row.id" class="mv-row" :class="{ current: isCurrent(row) }" @dblclick="launch(row)">
            <img class="mv-ico" :src="versionIconUrl(row)" alt="" />
            <div class="mv-main">
              <div class="mv-name">
                <span>{{ displayVersionName(row) }}</span>
                <span v-if="isCurrent(row)" class="mv-tag">当前</span>
                <span v-if="row.incomplete || row.failed" class="mv-tag warn">需检查</span>
              </div>
              <div class="mv-meta">
                <span>Minecraft {{ row.mcVersion }}</span><i></i><span>{{ loaderLabelOf(row.loader) }}</span>
                <template v-if="row.modpackName"><i></i><span>{{ row.modpackName }}</span></template>
              </div>
            </div>
            <div class="mv-actions">
              <button type="button" class="mv-ico-btn" :class="{ on: isFavorite(row.id) }" :title="isFavorite(row.id) ? '取消收藏' : '收藏'" @click="toggleFav(row)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="m12 3 2.8 5.7 6.2.9-4.5 4.4 1 6.2-5.5-2.9-5.5 2.9 1-6.2L3 9.6l6.2-.9Z"/></svg>
              </button>
              <button type="button" class="mv-ico-btn" title="打开文件夹" @click="openFolder(row)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/></svg>
              </button>
              <button type="button" class="mv-ico-btn danger" title="删除" @click="remove(row)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/></svg>
              </button>
              <button v-if="!isCurrent(row)" type="button" class="mv-btn small" @click="makeCurrent(row)">设为当前</button>
              <button type="button" class="mv-btn small primary" :disabled="!!launchingId" @click="launch(row)">
                {{ (running && isCurrent(row)) ? '运行中' : launchingId === row.id ? '启动中' : '启动' }}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.mv { display: flex; flex-direction: column; gap: 16px; }
.mv-head { display: flex; align-items: flex-end; justify-content: space-between; gap: 16px; }
.mv-head h1 { margin: 0; font-size: 24px; font-weight: 750; letter-spacing: -.015em; color: #171b19; }
.mv-head p { margin: 4px 0 0; font-size: 12px; color: #6c766f; }
.mv-head-actions { display: flex; align-items: center; gap: 8px; }
.mv-search { display: flex; align-items: center; gap: 7px; height: 36px; padding: 0 12px; border-radius: 10px; border: 1px solid rgba(23,27,25,.1); background: rgba(255,255,255,.75); }
.mv-search:focus-within { border-color: rgba(43,138,87,.5); box-shadow: 0 0 0 3px rgba(43,138,87,.1); }
.mv-search svg { width: 15px; height: 15px; color: #6c766f; flex: none; }
.mv-search input { border: 0; background: transparent; outline: none; width: 170px; font-size: 12.5px; color: #171b19; }
.mv-btn { display: inline-flex; align-items: center; gap: 6px; height: 36px; padding: 0 14px; border-radius: 10px; border: 1px solid rgba(23,27,25,.1); background: rgba(255,255,255,.75); color: #171b19; font-size: 12.5px; font-weight: 650; cursor: pointer; transition: background .15s, border-color .15s, transform .15s; white-space: nowrap; }
.mv-btn:hover { background: #fff; border-color: rgba(23,27,25,.18); }
.mv-btn:active { transform: scale(.97); }
.mv-btn.primary { background: #246b4b; border-color: transparent; color: #fff; box-shadow: 0 5px 16px rgba(36,107,75,.22); }
.mv-btn.primary:hover { background: #1f5e42; }
.mv-btn.small { height: 30px; padding: 0 11px; font-size: 11.5px; }
.mv-btn svg { width: 15px; height: 15px; }
.mv-btn:disabled { opacity: .6; cursor: default; }
.mv-groups { display: flex; flex-direction: column; gap: 16px; }
.mv-group-head { display: flex; align-items: center; gap: 7px; margin: 0 2px 7px; font-size: 11px; font-weight: 700; letter-spacing: .06em; color: #6c766f; }
.mv-group-head em { font-style: normal; font-size: 10.5px; font-weight: 600; color: #88918b; background: rgba(23,27,25,.055); padding: 1px 6px; border-radius: 999px; }
.mv-list { display: flex; flex-direction: column; background: rgba(255,255,255,.72); border: 1px solid rgba(23,27,25,.09); border-radius: 18px; overflow: hidden; }
.mv-row { display: flex; align-items: center; gap: 13px; min-height: 62px; padding: 8px 14px 8px 16px; border-bottom: 1px solid rgba(23,27,25,.06); transition: background .14s; }
.mv-row:last-child { border-bottom: 0; }
.mv-row:hover { background: rgba(255,255,255,.75); }
.mv-row.current { background: linear-gradient(90deg, rgba(43,138,87,.095), rgba(43,138,87,.02)); box-shadow: inset 3px 0 0 #246b4b; }
.mv-ico { width: 40px; height: 40px; object-fit: contain; flex: none; }
.mv-main { flex: 1; min-width: 0; }
.mv-name { display: flex; align-items: center; gap: 6px; font-size: 13.5px; font-weight: 700; color: #171b19; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.mv-tag { font-size: 10px; font-weight: 700; letter-spacing: .04em; color: #246b4b; background: rgba(43,138,87,.11); padding: 2px 7px; border-radius: 999px; }
.mv-tag.warn { color: #9c4a28; background: rgba(156,74,40,.1); }
.mv-meta { display: flex; align-items: center; gap: 7px; margin-top: 3px; font-size: 11.5px; color: #6c766f; font-variant-numeric: tabular-nums; }
.mv-meta i { width: 3px; height: 3px; border-radius: 50%; background: rgba(23,27,25,.22); }
.mv-actions { display: flex; align-items: center; gap: 4px; flex: none; }
.mv-ico-btn { width: 30px; height: 30px; border: 0; border-radius: 8px; background: transparent; color: #6c766f; display: grid; place-items: center; cursor: pointer; transition: background .14s, color .14s; }
.mv-ico-btn svg { width: 15px; height: 15px; }
.mv-ico-btn:hover { background: rgba(23,27,25,.06); color: #171b19; }
.mv-ico-btn.on { color: #c58a1f; }
.mv-ico-btn.danger:hover { background: rgba(182,72,63,.09); color: #b6483f; }
.mv-actions .mv-btn { margin-left: 3px; }
.mv-empty { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; padding: 58px 20px; border-radius: 18px; border: 1px dashed rgba(23,27,25,.14); background: rgba(255,255,255,.48); text-align: center; }
.mv-empty img { width: 46px; height: 46px; object-fit: contain; opacity: .75; }
.mv-empty b { font-size: 14px; color: #171b19; }
.mv-empty span { font-size: 12px; color: #6c766f; margin-bottom: 6px; }
@media (max-width: 1080px) {
  .mv-actions .mv-ico-btn { display: none; }
  .mv-search input { width: 120px; }
}
@media (max-width: 760px) {
  .mv-head { flex-direction: column; align-items: stretch; }
  .mv-head-actions { flex-wrap: wrap; }
  .mv-row { flex-wrap: wrap; }
  .mv-actions { margin-left: auto; }
}
</style>