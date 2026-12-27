<script setup lang="ts">
import { computed, ref } from 'vue';
import { launchGame } from '../api';
import { launchWithMinecraft2ShellCheck } from '../minecraft2ShellLaunch';
import { selectedInstance, selectInstance, store, toast } from '../store';

type Item = { key: string; label: string; icon: string };

const ICONS: Record<string, string> = {
  home: '<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V21h14V9.5"/><path d="M9 21v-6h6v6"/>',
  game: '<rect x="2" y="7" width="20" height="11" rx="5.5"/><path d="M7.5 10.8v3.4M5.8 12.5h3.4"/><circle cx="15.6" cy="11.9" r=".7" fill="currentColor" stroke="none"/><circle cx="18" cy="13.6" r=".7" fill="currentColor" stroke="none"/>',
  mods: '<path d="M4 7a2 2 0 0 1 2-2h4l2 2h6a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2Z"/><path d="M4 11h16"/>',
  friends: '<circle cx="8" cy="8" r="3"/><path d="M2 21v-3a6 6 0 0 1 12 0v3M16 5a3 3 0 0 1 0 6M18 15a5 5 0 0 1 4 5"/>',
  skins: '<path d="m9 4-6 3 2 5 3-1v9h8v-9l3 1 2-5-6-3a3 3 0 0 1-6 0Z"/>',
  more: '<rect x="4" y="4" width="6" height="6" rx="1.6"/><rect x="14" y="4" width="6" height="6" rx="1.6"/><rect x="4" y="14" width="6" height="6" rx="1.6"/><rect x="14" y="14" width="6" height="6" rx="1.6"/>',
  download: '<path d="M12 4v12M7 11l5 5 5-5"/><path d="M4 20h16"/>',
  play: '<path d="M8 5.5v13l11-6.5Z" fill="currentColor" stroke="none"/>',
  gear: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06-.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/>',
  upload: '<path d="M12 16V4M7 9l5-5 5 5"/><path d="M4 16v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a13.5 13.5 0 0 1 0 18"/><path d="M12 3a13.5 13.5 0 0 0 0 18"/>',
  user: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
  message: '<path d="M21 11.5a8.4 8.4 0 0 1-9 8.4 8.9 8.9 0 0 1-3.8-.8L3 20l1-4.5a8.2 8.2 0 0 1-1-4 8.4 8.4 0 0 1 8.5-8.5A8.4 8.4 0 0 1 21 11.5Z"/>',
  compass: '<circle cx="12" cy="12" r="9"/><path d="m15.5 8.5-2 5-5 2 2-5Z"/>',
  map: '<path d="M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2Z"/><path d="M9 4v14M15 6v14"/>',
  cube: '<path d="m12 3 8 4.5v9L12 21l-8-4.5v-9Z"/><path d="m4 7.5 8 4.5 8-4.5M12 12v9"/>',
  image: '<rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="m4 17 5-4 4 3 3-2 4 3"/>',
  video: '<rect x="3" y="6" width="13" height="12" rx="2.5"/><path d="m16 10 5-3v10l-5-3Z"/>',
  server: '<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5h.01M7 16.5h.01"/>'
};

const mainItems: Item[] = [
  { key: 'home', label: '首页', icon: 'home' },
  { key: 'game', label: '版本', icon: 'game' },
  { key: 'mods', label: '资源', icon: 'mods' },
  { key: 'friends', label: '联机', icon: 'friends' },
  { key: 'skins', label: '皮肤', icon: 'skins' }
];

const moreGroups: Array<{ title: string; items: Item[] }> = [
  { title: '内容', items: [
    { key: 'game-download', label: '下载新版本', icon: 'download' },
    { key: 'mods', label: '模组', icon: 'mods' },
    { key: 'packs', label: '资源包', icon: 'cube' },
    { key: 'shaders', label: '光影', icon: 'image' },
    { key: 'projections', label: '投影', icon: 'cube' },
    { key: 'seedmap', label: '种子地图', icon: 'compass' },
    { key: 'worldmap', label: '世界地图', icon: 'map' },
    { key: 'recordings', label: '录像', icon: 'video' },
    { key: 'screenshots', label: '截图', icon: 'image' }
  ] },
  { title: '社区', items: [
    { key: 'community', label: '社区资源', icon: 'globe' },
    { key: 'skins', label: '皮肤', icon: 'skins' },
    { key: 'accounts', label: '账号', icon: 'user' }
  ] },
  { title: '联机', items: [
    { key: 'friends', label: '联机房间', icon: 'friends' },
    { key: 'servers', label: '服务器', icon: 'server' }
  ] },
  { title: '系统', items: [
    { key: 'feedback', label: '反馈与建议', icon: 'message' },
    { key: 'settings', label: '设置', icon: 'gear' }
  ] }
];

const moreOpen = ref(false);
const launching = computed(() => store.launchState?.status === 'launching' || store.launchState?.status === 'waiting-window');
const running = computed(() => store.launchState?.status === 'running');
const currentName = computed(() => selectedInstance.value?.name || '选择版本');

function go(key: string) {
  store.currentView = key as any;
  moreOpen.value = false;
}

async function launch() {
  if (launching.value) return;
  if (store.launchState?.status === 'running') { go('home'); return; }
  const version = selectedInstance.value;
  if (!version?.id) { toast('请先选择或下载一个版本', 'info'); go('game'); return; }
  if (!store.selectedAccount) { toast('请先在账号页选择或添加账号', 'error'); go('accounts'); return; }
  const folder = version.folder ?? store.settings?.activeFolder ?? store.settings?.gameDir ?? '';
  await launchWithMinecraft2ShellCheck({ id: version.id, folder, createCommandWorld: false }, async () => {
    await selectInstance(version.id, folder);
    store.launchingVersionId = version.id;
    store.launchingFolder = folder;
    store.launchState = { status: 'launching', text: '正在准备启动…' };
    try { await launchGame(version.id, undefined, folder, false); }
    catch (error) { store.launchState = { status: 'error', text: error instanceof Error ? error.message : String(error) }; throw error; }
  });
}
</script>

<template>
  <div class="md-layer">
    <Transition name="md-pop">
      <div v-if="moreOpen" class="md-more">
        <div v-for="g in moreGroups" :key="g.title" class="md-more-col">
          <span class="md-more-title">{{ g.title }}</span>
          <button v-for="it in g.items" :key="g.title + it.key" class="md-more-item" :class="{ active: store.currentView === it.key }" @click="go(it.key)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><g v-html="ICONS[it.icon]"></g></svg>
            {{ it.label }}
          </button>
        </div>
      </div>
    </Transition>
    <nav class="md-dock" aria-label="主导航">
      <div class="md-nav">
        <button v-for="it in mainItems" :key="it.key" class="md-item" :class="{ active: store.currentView === it.key }" :title="it.label" @click="go(it.key)">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><g v-html="ICONS[it.icon]"></g></svg>
          <span>{{ it.label }}</span>
        </button>
        <button class="md-item" :class="{ active: moreOpen }" title="更多" @click="moreOpen = !moreOpen">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><g v-html="ICONS.more"></g></svg>
          <span>更多</span>
        </button>
      </div>
      <div class="md-launch-wrap">
        <button class="md-launch" :class="{ running, launching }" :disabled="launching" :title="currentName" @click="launch">
          <svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><g v-html="ICONS.play"></g></svg>
          <span>{{ launching ? '启动中' : running ? '运行中' : '启动' }}</span>
        </button>
      </div>
    </nav>
  </div>
</template>
