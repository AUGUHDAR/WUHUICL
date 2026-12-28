<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import SkinViewer3D from '../components/SkinViewer3D.vue';
import {
    loadBootSkinProfile,
    loadSharedSkinProfile,
    sharedSkinProfile
} from '../skinProfileCache';
import { builtInLaunchImages } from '../launchImages';
import {
    activeInstalled,
    displayVersionName,
    fmtLastPlayed,
    selectedInstance,
    selectInstance,
    store,
    toast,
    versionIconUrl
} from '../store';
import { loaderLabelOf, sortVersionsByRecent } from '../modernUi';
import { beginSharedTransition, cancelSharedTransition } from '../sharedMotion';
import { saveUiPrefs, uiPrefs } from '../uiPrefs';
import { skinRevision } from '../skinRevision';
import type { InstalledVersion, SkinVariant } from '@shared/types';

const scenes = computed(() => builtInLaunchImages.length ? builtInLaunchImages : []);
const sceneIndex = computed(() => scenes.value.length ? Math.min(uiPrefs.value.scene, scenes.value.length - 1) : 0);
const heroBg = computed(() => scenes.value[sceneIndex.value]?.src || scenes.value[0]?.src || '');
const current = computed(() => selectedInstance.value || null);
const versions = computed(() => sortVersionsByRecent(activeInstalled.value, store.lastPlayed));
const recent = computed(() => versions.value.slice(0, 4));
const pickerOpen = ref(false);

const loaderLabel = (v?: InstalledVersion | null) => loaderLabelOf(v?.loader);
const iconOf = (v?: InstalledVersion | null) => (v ? versionIconUrl(v) || '/loaders/grass.png' : '/loaders/grass.png');
const accountName = computed(() => store.selectedAccount?.username || '未登录');

// 首页与启动骨架共用同一份皮肤档案；启动时先等档案返回再挂 3D 预览，
// 避免底层先画出史蒂夫、淡出后再跳成玩家皮肤。
const skinProfile = sharedSkinProfile;
// 只在启动初次加载（store 还没初始化完）时等档案；之后从别的页面回到首页立即挂载预览
const skinViewerReady = ref(store.initialized);
let bootSkinStarted = false;

function bootSkinLoad() {
    if (bootSkinStarted) return;
    bootSkinStarted = true;
    const id = store.selectedAccount?.id;
    if (!id) {
        skinViewerReady.value = true;
        return;
    }
    void loadBootSkinProfile()
        .catch(() => null)
        .finally(() => {
            skinViewerReady.value = true;
        });
}

watch(
    [() => store.initialized, () => store.selectedAccount?.id, skinRevision],
    ([initialized, id]) => {
        if (!initialized) return;
        if (!bootSkinStarted) {
            bootSkinLoad();
            return;
        }
        if (!id) {
            skinViewerReady.value = true;
            return;
        }
        void loadSharedSkinProfile(id);
    },
    { immediate: true }
);

const currentSkin = computed(() => skinProfile.value?.skins?.[0] ?? null);
const skinSrc = computed(() => currentSkin.value?.dataUrl ?? '');
const skinAvatarSrc = computed(() => skinSrc.value || '/skins/steve.png');
const skinVariant = computed<SkinVariant>(() => currentSkin.value?.variant === 'slim' ? 'slim' : 'classic');
const activeCape = computed(() => skinProfile.value?.capes?.find(c => !!c.active)?.dataUrl ?? '');

async function pick(v: InstalledVersion) {
    if (!v.id) return;
    try { await selectInstance(v.id, v.folder); } catch { /* 忽略切换失败 */ }
    pickerOpen.value = false;
}

function cycleScene() {
    if (scenes.value.length <= 1) return;
    const next = (sceneIndex.value + 1) % scenes.value.length;
    void saveUiPrefs({ scene: next }).catch(() => undefined);
}

function openGame() {
    if (current.value) {
        beginSharedTransition(document.querySelector('.mh-hero-ico'), {
            key: 'version-icon',
            kind: 'icon',
            src: iconOf(current.value),
            radius: 16,
            bg: 'rgba(255,255,255,.16)'
        });
    }
    store.currentView = 'game';
}
function openSkins(edit = false) {
    if (edit) {
        // 编辑皮肤是模态弹窗：不能把皮肤卡幽灵层飞到弹窗下方的舞台（否则会盖住编辑页）
        cancelSharedTransition();
        sessionStorage.setItem('wuhuicl.skins.edit', '1');
    } else {
        beginSharedTransition(document.querySelector('.mh-skin'), { key: 'skin-stage', kind: 'panel', radius: 22 });
    }
    store.currentView = 'skins';
}
function openAccounts() { store.currentView = 'accounts'; }
function openAppearance() { store.settingsSection = ''; store.currentView = 'settings'; sessionStorage.setItem('wuhuicl.settings.tab', 'appearance'); }
</script>

<template>
  <div class="mh">
    <section class="mh-hero">
      <Transition name="mh-bg">
        <div :key="heroBg" class="mh-hero-bg" :style="{ backgroundImage: `url(${heroBg})` }"></div>
      </Transition>
      <div class="mh-hero-shade"></div>
      <button class="mh-bg-switch" type="button" title="切换背景图" aria-label="切换背景图" @click="cycleScene">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="m4 17 5-4 4 3 3-2 4 3"/></svg>
        <span>{{ sceneIndex + 1 }}/{{ scenes.length || 1 }}</span>
      </button>
      <div class="mh-hero-main">
        <Transition name="mh-swap" mode="out-in">
          <div :key="current?.id || 'empty'" class="mh-hero-top">
            <img class="mh-hero-ico" :src="iconOf(current)" alt="" />
            <div class="mh-hero-text">
              <span class="mh-kicker">当前版本</span>
              <h1 class="mh-hero-name">{{ current ? displayVersionName(current) : '还没有游戏版本' }}</h1>
              <div v-if="current" class="mh-hero-meta">
                <span>Minecraft {{ current.mcVersion }}</span><i></i><span>{{ loaderLabel(current) }}</span>
                <template v-if="current.modpackName"><i></i><span>{{ current.modpackName }}</span></template>
              </div>
              <div v-else class="mh-hero-meta"><span>先去版本页下载或导入一个实例</span></div>
            </div>
          </div>
        </Transition>
        <div class="mh-hero-actions">
          <button class="mh-btn primary" type="button" @click="pickerOpen = !pickerOpen">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h16M4 12h16M4 17h10"/></svg>
            切换版本
          </button>
          <button class="mh-btn" type="button" @click="openGame">版本设置</button>
        </div>
        <Transition name="mh-pick">
          <div v-if="pickerOpen" class="mh-picker">
            <button v-for="v in versions" :key="v.id" type="button" class="mh-pick-row" :class="{ on: current?.id === v.id }" @click="pick(v)">
              <img :src="iconOf(v)" alt="" />
              <span class="mh-pick-main">
                <b>{{ displayVersionName(v) }}</b>
                <small>{{ v.mcVersion }} · {{ loaderLabel(v) }}</small>
              </span>
              <span v-if="current?.id === v.id" class="mh-pick-cur">当前</span>
            </button>
            <div v-if="!versions.length" class="mh-pick-empty">还没有版本</div>
          </div>
        </Transition>
      </div>
      <div class="mh-hero-foot">
        <span>{{ current?.folder ? '切换背景不影响版本设置' : '去版本页添加你的第一个实例' }}</span>
        <button type="button" @click="openAppearance">自定义背景</button>
      </div>
    </section>

    <section class="mh-recent">
      <div class="mh-sec-head"><h2>继续玩</h2><button type="button" @click="openGame">管理版本</button></div>
      <div class="mh-recent-row">
        <button v-for="v in recent" :key="v.id" type="button" class="mh-rec" :class="{ on: current?.id === v.id }" @click="pick(v)">
          <img :src="iconOf(v)" alt="" />
          <span class="mh-rec-main">
            <b>{{ displayVersionName(v) }}</b>
            <small>{{ loaderLabel(v) }}<template v-if="store.lastPlayed[v.id]"> · {{ fmtLastPlayed(store.lastPlayed[v.id]) }}</template></small>
          </span>
        </button>
        <div v-if="!recent.length" class="mh-rec-empty">还没有游戏实例，去版本页添加一个</div>
      </div>
    </section>

    <section class="mh-skin">
      <div class="mh-skin-glow"></div>
      <SkinViewer3D v-if="skinViewerReady" class="mh-skin-3d" :src="skinSrc" :variant="skinVariant" :cape="activeCape" :initial-zoom="0.86" />
      <div class="mh-account" role="button" tabindex="0" title="切换账号" @click="openAccounts" @keydown.enter="openAccounts">
        <span class="mh-account-av" aria-hidden="true">
          <i class="face-layer face-base" :style="{ backgroundImage: `url(${skinAvatarSrc})` }"></i>
          <i v-if="skinSrc" class="face-layer face-hat" :style="{ backgroundImage: `url(${skinSrc})` }"></i>
        </span>
        <span>{{ accountName }}</span>
      </div>
      <div class="mh-skin-pills">
        <button type="button" @click="openSkins()">换肤</button>
        <button type="button" @click="openSkins(true)">编辑</button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.mh { position: relative; display: grid; grid-template-columns: minmax(0, 1fr) minmax(300px, 348px); grid-template-rows: minmax(0, 1fr) auto; gap: 16px; width: 100%; max-width: 1560px; margin: 0 auto; min-height: calc(100vh - 196px); }
.mh-hero { grid-column: 1; grid-row: 1; position: relative; min-height: clamp(300px, 44vh, 380px); border-radius: 22px; overflow: hidden; background: #1c2822; box-shadow: 0 16px 40px rgba(23,27,25,.14); }
.mh-hero-bg { position: absolute; inset: 0; background-size: cover; background-position: center; }
.mh-bg-enter-active { transition: opacity .6s cubic-bezier(.22,1,.36,1); }
.mh-bg-leave-active { transition: opacity .6s ease; }
.mh-bg-enter-from, .mh-bg-leave-to { opacity: 0; }
.mh-swap-enter-active { transition: opacity .2s ease, transform .24s cubic-bezier(.22,1,.36,1); }
.mh-swap-leave-active { transition: opacity .12s ease, transform .12s ease-in; }
.mh-swap-enter-from { opacity: 0; transform: translateY(6px); }
.mh-swap-leave-to { opacity: 0; transform: translateY(-4px); }
.mh-hero-shade { position: absolute; inset: 0; background: linear-gradient(90deg, rgba(16,22,19,.82) 0%, rgba(16,22,19,.52) 46%, rgba(16,22,19,.12) 100%), linear-gradient(0deg, rgba(16,22,19,.42), transparent 45%); }
.mh-bg-switch { position: absolute; top: 16px; right: 16px; z-index: 3; display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 11px; border-radius: 999px; border: 1px solid rgba(255,255,255,.24); background: rgba(20,26,23,.38); color: #fff; font-size: 12px; font-weight: 650; cursor: pointer; backdrop-filter: blur(12px); transition: background .15s, transform .16s cubic-bezier(.22,1,.36,1), scale .38s cubic-bezier(.34,1.38,.64,1); }
.mh-bg-switch:hover { background: rgba(20,26,23,.58); transform: translateY(-1px); }
.mh-bg-switch:active { scale: .93; transition-duration: 70ms; }
.mh-bg-switch svg { width: 15px; height: 15px; }
.mh-hero-main { position: relative; z-index: 1; height: 100%; padding: 26px 28px 22px; display: flex; flex-direction: column; justify-content: space-between; color: #fff; }
.mh-hero-foot { position: absolute; left: 28px; right: 28px; bottom: 16px; z-index: 2; display: none; }
.mh-hero-top { display: flex; align-items: center; gap: 16px; }
.mh-hero-ico { width: 66px; height: 66px; object-fit: contain; border-radius: 16px; background: rgba(255,255,255,.12); padding: 8px; }
.mh-hero-text { min-width: 0; }
.mh-kicker { font-size: 12px; font-weight: 650; letter-spacing: .14em; color: rgba(255,255,255,.62); }
.mh-hero-name { margin: 3px 0 5px; font-size: 38px; line-height: 1.05; font-weight: 750; letter-spacing: -.01em; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.mh-hero-meta { display: flex; align-items: center; gap: 8px; font-size: 12.5px; color: rgba(255,255,255,.78); font-weight: 500; }
.mh-hero-meta i { width: 3px; height: 3px; border-radius: 50%; background: rgba(255,255,255,.45); }
.mh-hero-actions { display: flex; align-items: center; gap: 8px; }
.mh-btn { display: inline-flex; align-items: center; gap: 7px; height: 38px; padding: 0 16px; border-radius: 11px; border: 1px solid rgba(255,255,255,.22); background: rgba(255,255,255,.14); color: #fff; font-size: 12.5px; font-weight: 650; cursor: pointer; backdrop-filter: blur(12px); transition: background .16s, transform .16s cubic-bezier(.22,1,.36,1), scale .38s cubic-bezier(.34,1.38,.64,1); }
.mh-btn:hover { background: rgba(255,255,255,.24); }
.mh-btn:active { scale: .945; transition-duration: 70ms; }
.mh-btn.primary { background: #fff; color: var(--m-text); border-color: transparent; }
.mh-btn.primary:hover { background: #f0f3ef; }
.mh-btn svg, .mh-icon-btn svg { width: 15px; height: 15px; }
.mh-icon-btn { width: 38px; height: 38px; border-radius: 11px; border: 1px solid rgba(255,255,255,.22); background: rgba(255,255,255,.14); color: #fff; display: grid; place-items: center; cursor: pointer; backdrop-filter: blur(12px); transition: background .16s, transform .16s cubic-bezier(.22,1,.36,1), scale .38s cubic-bezier(.34,1.38,.64,1); }
.mh-icon-btn:hover { background: rgba(255,255,255,.24); transform: translateY(-1px); }
.mh-icon-btn:active { scale: .92; transition-duration: 70ms; }
.mh-picker { position: absolute; left: 28px; bottom: 70px; width: 310px; max-height: 280px; overflow-y: auto; padding: 6px; border-radius: 14px; background: rgba(251,252,250,.95); border: 1px solid rgba(23,27,25,.1); box-shadow: 0 18px 50px rgba(0,0,0,.28); color: var(--m-text); backdrop-filter: blur(18px); }
.mh-pick-row { display: flex; align-items: center; gap: 10px; width: 100%; padding: 8px 9px; border: 0; border-radius: 9px; background: transparent; text-align: left; cursor: pointer; }
.mh-pick-row:hover { background: rgba(23,27,25,.055); }
.mh-pick-row.on { background: rgba(var(--m-accent-press-rgb), .1); }
.mh-pick-row img { width: 28px; height: 28px; object-fit: contain; }
.mh-pick-main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
.mh-pick-main b { font-size: 13px; font-weight: 650; color: var(--m-text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.mh-pick-main small { font-size: 12px; color: var(--m-text-dim); }
.mh-pick-cur { font-size: 12px; font-weight: 650; color: var(--m-accent-press); }
.mh-pick-empty { padding: 14px 10px; font-size: 12px; color: var(--m-text-dim); text-align: center; }
.mh-pick-enter-active { transition: opacity .18s ease, transform .24s cubic-bezier(.16,1,.3,1); }
.mh-pick-leave-active { transition: opacity .12s ease, transform .12s ease-in; }
.mh-pick-enter-from, .mh-pick-leave-to { opacity: 0; transform: translateY(8px) scale(.97); transform-origin: 0 100%; }
.mh-pick-row { transition: background-color .14s ease, scale .34s cubic-bezier(.34,1.38,.64,1); }
.mh-pick-row:active { scale: .98; transition-duration: 70ms; }

.mh-recent { grid-column: 1; grid-row: 2; padding: 14px 18px 16px; border-radius: 18px; background: rgba(255,255,255,.72); border: 1px solid var(--border); }
.mh-sec-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 10px; }
.mh-sec-head h2 { margin: 0; font-size: 13px; font-weight: 700; color: var(--m-text); }
.mh-sec-head button { border: 0; background: transparent; font-size: 12px; font-weight: 600; color: var(--m-text-dim); cursor: pointer; }
.mh-sec-head button:hover { color: var(--m-accent-press); }
.mh-recent-row { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; }
.mh-rec { display: flex; align-items: center; gap: 10px; padding: 9px 11px; border: 1px solid var(--border); border-radius: 12px; background: rgba(255,255,255,.6); text-align: left; cursor: pointer; transition: background-color .15s ease, border-color .15s ease, box-shadow .2s cubic-bezier(.22,1,.36,1), transform .18s cubic-bezier(.22,1,.36,1), scale .38s cubic-bezier(.34,1.38,.64,1); min-width: 0; }
.mh-rec:hover { background: #fff; border-color: var(--border-strong); }
.mh-rec.on { background: rgba(var(--m-accent-press-rgb), .08); border-color: rgba(var(--m-accent-press-rgb), .24); }
.mh-rec:active { scale: .975; transition-duration: 70ms; }
.mh-rec img { width: 32px; height: 32px; object-fit: contain; flex: none; }
.mh-rec-main { min-width: 0; display: flex; flex-direction: column; gap: 1px; }
.mh-rec-main b { font-size: 12px; font-weight: 650; color: var(--m-text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.mh-rec-main small { font-size: 12px; color: var(--m-text-dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.mh-rec-empty { grid-column: 1 / -1; padding: 14px; font-size: 12px; color: var(--m-text-dim); text-align: center; }

.mh-skin { grid-column: 2; grid-row: 1 / span 2; position: relative; border-radius: 22px; overflow: hidden; background: linear-gradient(160deg, #f8f9f6 0%, #dfe7e0 58%, #ccd8ce 100%); border: 1px solid var(--border); min-height: clamp(380px, calc(100vh - 240px), 640px); }
.mh-skin-glow { position: absolute; inset: 0; background: radial-gradient(ellipse at 50% 68%, rgba(255,255,255,.9) 0%, transparent 55%); pointer-events: none; }
.mh-skin-3d { position: absolute; inset: 0; width: 100%; height: 100%; }
.mh-account { position: absolute; top: 14px; right: 14px; z-index: 2; display: inline-flex; align-items: center; gap: 7px; height: 34px; padding: 0 12px 0 4px; border-radius: 999px; background: rgba(255,255,255,.82); border: 1px solid rgba(23,27,25,.08); font-size: 12.5px; font-weight: 650; color: #333b36; cursor: pointer; backdrop-filter: blur(12px); transition: background .16s, transform .16s; }
.mh-account:hover { background: #fff; transform: translateY(-1px); }
.mh-account-av { width: 24px; height: 24px; flex: none; border-radius: 6px; overflow: hidden; position: relative; background: #dfe7e0; box-shadow: inset 0 0 0 1px rgba(23,27,25,.08); }
.face-layer { position: absolute; inset: 0; background-repeat: no-repeat; background-size: 192px 192px; image-rendering: pixelated; }
.face-base { background-position: -24px -24px; }
.face-hat { background-position: -120px -24px; }
.mh-skin-pills { position: absolute; left: 14px; bottom: 14px; z-index: 2; display: flex; gap: 6px; }
.mh-skin-pills button { height: 30px; padding: 0 13px; border-radius: 999px; border: 1px solid rgba(23,27,25,.09); background: rgba(255,255,255,.82); font-size: 12px; font-weight: 650; color: #333b36; cursor: pointer; backdrop-filter: blur(12px); transition: background .15s, transform .16s cubic-bezier(.22,1,.36,1), scale .38s cubic-bezier(.34,1.38,.64,1); }
.mh-skin-pills button:hover { background: #fff; transform: translateY(-1px); }
.mh-skin-pills button:active { scale: .93; transition-duration: 70ms; }
@media (max-width: 1120px) {
  .mh { grid-template-columns: minmax(0, 1fr) 300px; gap: 12px; }
  .mh-recent-row { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .mh-hero-name { font-size: 30px; }
  .mh-hero-main { padding: 22px 22px 18px; }
  .mh-hero-ico { width: 56px; height: 56px; border-radius: 14px; padding: 6px; }
  .mh-recent { padding: 12px 14px 14px; }
  .mh-recent-row { gap: 8px; }
  .mh-rec { padding: 8px 10px; gap: 8px; }
  .mh-rec img { width: 28px; height: 28px; }
  .mh-pick-row { padding: 8px; }
}
@media (max-width: 900px) {
  .mh-recent-row { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
@media (max-width: 780px) {
  .mh { grid-template-columns: 1fr; grid-template-rows: auto; }
  .mh-hero { grid-column: 1; min-height: 300px; }
  .mh-skin { grid-column: 1; grid-row: 2; min-height: 360px; }
  .mh-recent { grid-column: 1; grid-row: 3; }
}
@media (max-height: 700px) and (min-width: 781px) {
  .mh { min-height: 0; }
  .mh-hero { min-height: 300px; }
  .mh-skin { min-height: 400px; }
}
</style>