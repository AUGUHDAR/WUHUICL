<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { activeInstalled, displayVersionName, selectInstance, store, versionIconUrl, type ViewName } from '../store';
import { uiPrefs } from '../uiPrefs';
import { ROUTE_ICONS, matchRouteQuery, matchSettingsActions, routeLabel } from '../uiRoutes';
import { loaderLabelOf, sortVersionsByRecent } from '../modernUi';

const open = ref(false);
const query = ref('');
const active = ref(0);
const inputEl = ref<HTMLInputElement | null>(null);

const routeHits = computed(() => matchRouteQuery(query.value).slice(0, 7));
const versionHits = computed(() => {
  const q = query.value.trim().toLowerCase();
  const list = sortVersionsByRecent(activeInstalled.value, store.lastPlayed);
  return (q ? list.filter((v) => `${v.id} ${v.mcVersion} ${v.loader || ''} ${v.modpackName || ''}`.toLowerCase().includes(q)) : list).slice(0, 5);
});
const actionHits = computed(() => matchSettingsActions(query.value, 6));
const total = computed(() => routeHits.value.length + actionHits.value.length + versionHits.value.length);
const versionOffset = computed(() => routeHits.value.length + actionHits.value.length);

watch(() => [routeHits.value.length, actionHits.value.length, versionHits.value.length], () => { active.value = 0; });
function show() {
  if (!uiPrefs.value.palette) return;
  open.value = true;
  query.value = '';
  active.value = 0;
  requestAnimationFrame(() => inputEl.value?.focus());
}
function hide() { open.value = false; }
function goRoute(key: string) {
  store.currentView = key as ViewName;
  hide();
}
function goSettings(tab: string) {
  try { sessionStorage.setItem('wuhuicl.settings.tab', tab); localStorage.setItem('wuhuicl.settings.tab', tab); } catch { /* ignore */ }
  store.currentView = 'settings';
  hide();
}
async function goVersion(id: string, folder?: string) {
  try { await selectInstance(id, folder); store.currentView = 'home'; } catch { /* ignore */ }
  hide();
}
function onKey(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    if (open.value) hide(); else show();
    return;
  }
  if (!open.value) return;
  if (e.key === 'Escape') { hide(); return; }
  if (e.key === 'ArrowDown') { e.preventDefault(); active.value = (active.value + 1) % Math.max(1, total.value); }
  if (e.key === 'ArrowUp') { e.preventDefault(); active.value = (active.value - 1 + Math.max(1, total.value)) % Math.max(1, total.value); }
  if (e.key === 'Enter') {
    e.preventDefault();
    if (active.value < routeHits.value.length) goRoute(routeHits.value[active.value].key);
    else if (active.value < versionOffset.value) goSettings(actionHits.value[active.value - routeHits.value.length].tab);
    else {
      const v = versionHits.value[active.value - versionOffset.value];
      if (v) void goVersion(v.id, v.folder);
    }
  }
}
onMounted(() => window.addEventListener('keydown', onKey));
onUnmounted(() => window.removeEventListener('keydown', onKey));
defineExpose({ show });
</script>

<template>
  <Teleport to="body">
    <Transition name="mp-fade">
      <div v-if="open" class="mp-mask" @mousedown.self="hide">
        <div class="mp-panel" role="dialog" aria-label="快速跳转">
          <div class="mp-input-row">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg>
            <input ref="inputEl" v-model="query" placeholder="搜索页面、设置或版本" aria-label="搜索页面、设置或版本" />
            <kbd>Esc</kbd>
          </div>
          <div v-if="total" class="mp-list">
            <template v-if="routeHits.length">
              <div class="mp-sec">页面</div>
              <button v-for="(r, i) in routeHits" :key="r.key" class="mp-row" :style="{ '--i': i }" :class="{ on: active === i }" @mouseenter="active = i" @click="goRoute(r.key)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" v-html="ROUTE_ICONS[r.key]"></svg>
                <span class="mp-main"><b>{{ r.label }}</b><small>{{ r.desc }}</small></span>
                <span class="mp-enter">打开</span>
              </button>
            </template>
            <template v-if="actionHits.length">
              <div class="mp-sec">设置与操作</div>
              <button v-for="(a, i) in actionHits" :key="a.key" class="mp-row" :style="{ '--i': i + routeHits.length }" :class="{ on: active === routeHits.length + i }" @mouseenter="active = routeHits.length + i" @click="goSettings(a.tab)">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" v-html="ROUTE_ICONS.settings"></svg>
                <span class="mp-main"><b>{{ a.label }}</b><small>{{ a.desc }}</small></span>
                <span class="mp-enter">打开</span>
              </button>
            </template>
            <template v-if="versionHits.length">
              <div class="mp-sec">版本</div>
              <button v-for="(v, i) in versionHits" :key="v.id" class="mp-row" :style="{ '--i': i + versionOffset }" :class="{ on: active === versionOffset + i }" @mouseenter="active = versionOffset + i" @click="goVersion(v.id, v.folder)">
                <img :src="versionIconUrl(v) || '/loaders/grass.png'" alt="" />
                <span class="mp-main"><b>{{ displayVersionName(v) }}</b><small>{{ v.mcVersion }} · {{ loaderLabelOf(v.loader) }}</small></span>
                <span class="mp-enter">切换</span>
              </button>
            </template>
          </div>
          <div v-else class="mp-empty">没有匹配的页面、设置或版本</div>
          <div class="mp-foot"><span>↑↓ 选择</span><span>Enter 确认</span><span>Ctrl K 开关</span></div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style>
.mp-mask { position: fixed; inset: 0; z-index: 96; background: rgba(15, 20, 17, .22); backdrop-filter: blur(4px); display: flex; justify-content: center; align-items: flex-start; padding-top: clamp(84px, 12vh, 140px); }
.mp-panel { width: min(560px, calc(100vw - 32px)); border-radius: 18px; background: rgba(251, 252, 250, .96); border: 1px solid rgba(23,27,25,.1); box-shadow: 0 28px 80px rgba(23,27,25,.22); overflow: hidden; color: var(--m-text); }
.mp-input-row { display: flex; align-items: center; gap: 10px; padding: 13px 16px; border-bottom: 1px solid rgba(23,27,25,.07); }
.mp-input-row svg { width: 17px; height: 17px; color: var(--m-text-dim); flex: none; }
.mp-input-row input { flex: 1; border: 0; outline: none; background: transparent; font-size: 14px; color: var(--m-text); box-shadow: none; }
.mp-input-row input:focus-visible { outline: none; box-shadow: none; }
.mp-input-row kbd { font: inherit; font-size: 12px; color: var(--m-text-dim); border: 1px solid rgba(23,27,25,.12); border-radius: 6px; padding: 2px 6px; background: rgba(255,255,255,.7); }
.mp-list { max-height: min(66vh, 620px); overflow-y: auto; padding: 6px 6px 10px; }
.mp-sec { padding: 8px 10px 4px; font-size: 12px; font-weight: 700; letter-spacing: .08em; color: var(--m-text-dim); }
.mp-row { display: flex; align-items: center; gap: 11px; width: 100%; padding: 8px 10px; border: 0; border-radius: 10px; background: transparent; text-align: left; cursor: pointer; }
.mp-row.on { background: rgba(var(--m-accent-rgb), .1); }
.mp-row > svg { width: 17px; height: 17px; color: var(--m-text-dim); flex: none; }
.mp-row.on > svg { color: var(--m-accent-press); }
.mp-row img { width: 26px; height: 26px; object-fit: contain; border-radius: 6px; flex: none; }
.mp-main { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
.mp-main b { font-size: 13px; font-weight: 650; color: var(--m-text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.mp-main small { font-size: 12px; color: var(--m-text-dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.mp-enter { font-size: 12px; font-weight: 650; color: var(--m-accent-press); opacity: 0; transition: opacity .12s; }
.mp-row.on .mp-enter { opacity: 1; }
.mp-empty { padding: 30px 16px; text-align: center; font-size: 12.5px; color: var(--m-text-dim); }
.mp-foot { display: flex; gap: 14px; padding: 9px 16px; border-top: 1px solid rgba(23,27,25,.07); font-size: 12px; color: var(--m-text-dim); background: rgba(255,255,255,.35); }
.mp-fade-enter-active, .mp-fade-leave-active { transition: opacity .16s ease; }
.mp-fade-enter-active .mp-panel, .mp-fade-leave-active .mp-panel { transition: transform .18s cubic-bezier(.22,1,.36,1), opacity .16s; }
.mp-fade-enter-from, .mp-fade-leave-to { opacity: 0; }
.mp-fade-enter-from .mp-panel, .mp-fade-leave-to .mp-panel { opacity: 0; transform: translateY(-8px) scale(.985); }
</style>