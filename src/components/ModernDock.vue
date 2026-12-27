<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch } from 'vue';
import { launchGame } from '../api';
import { launchWithMinecraft2ShellCheck } from '../minecraft2ShellLaunch';
import { selectedInstance, selectInstance, store, toast } from '../store';
import { uiPrefs } from '../uiPrefs';
import { ROUTE_ICONS, routeLabel, routesByGroup, dockDisplayMode, matchRouteQuery } from '../uiRoutes';

const moreOpen = ref(false);
const moreQuery = ref('');
const launching = computed(() => store.launchState?.status === 'launching' || store.launchState?.status === 'waiting-window');
const running = computed(() => store.launchState?.status === 'running');
const currentName = computed(() => selectedInstance.value ? (selectedInstance.value.modpackName || selectedInstance.value.id) : '选择版本');

const dockKeys = computed(() => uiPrefs.value.dock);
const compact = computed(() => dockDisplayMode(dockKeys.value.length) === 'icon');
const moreGroups = computed(() => {
  const q = moreQuery.value.trim();
  if (q) {
    const items = matchRouteQuery(q).map((r) => ({ key: r.key, label: r.label, icon: r.key }));
    return items.length ? [{ title: '搜索结果', items }] : [];
  }
  return routesByGroup(dockKeys.value).map((g) => ({ title: g.title, items: g.items.map((r) => ({ key: r.key, label: r.label, icon: r.key })) }));
});

/* 底部高亮胶囊：只做一次测量，之后靠 transform 滑动到当前项 */
const navEl = ref<HTMLElement | null>(null);
const indicatorReady = ref(false);
const indicator = reactive({ x: 0, w: 0, visible: false });
let indicatorRo: ResizeObserver | null = null;
let indicatorRaf = 0;

function measureIndicator() {
  const nav = navEl.value;
  if (!nav) { indicator.visible = false; return; }
  const key = moreOpen.value ? '__more' : store.currentView;
  const el = nav.querySelector<HTMLElement>(`[data-dock-key="${key}"]`);
  if (!el) { indicator.visible = false; return; }
  indicator.x = el.offsetLeft;
  indicator.w = el.offsetWidth;
  indicator.visible = true;
  if (!indicatorReady.value) {
    indicatorRaf = requestAnimationFrame(() => { indicatorReady.value = true; });
  }
}

watch(
  () => [store.currentView, moreOpen.value, dockKeys.value.join(','), compact.value],
  async () => { await nextTick(); measureIndicator(); }
);
onMounted(() => {
  measureIndicator();
  if (navEl.value) {
    indicatorRo = new ResizeObserver(() => measureIndicator());
    indicatorRo.observe(navEl.value);
  }
  window.addEventListener('resize', measureIndicator);
});
onUnmounted(() => {
  cancelAnimationFrame(indicatorRaf);
  indicatorRo?.disconnect();
  window.removeEventListener('resize', measureIndicator);
});

const indicatorStyle = computed(() => ({
  width: `${indicator.w}px`,
  transform: `translate3d(${indicator.x}px, 0, 0)`,
  opacity: indicator.visible ? 1 : 0
}));

function go(key: string) {
  store.currentView = key as any;
  moreOpen.value = false;
  moreQuery.value = '';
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
      <div v-if="moreOpen" class="md-more-wrap">
        <div class="md-more-search">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg>
          <input v-model="moreQuery" placeholder="搜索页面或功能" aria-label="搜索页面" />
        </div>
        <div v-if="moreGroups.length" class="md-more">
          <div v-for="g in moreGroups" :key="g.title" class="md-more-col">
            <span class="md-more-title">{{ g.title }}</span>
            <button v-for="(it, idx) in g.items" :key="g.title + it.key" class="md-more-item" :style="{ '--i': idx }" :class="{ active: store.currentView === it.key }" @click="go(it.key)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" v-html="ROUTE_ICONS[it.icon]"></svg>
              {{ it.label }}
            </button>
          </div>
        </div>
        <div v-else class="md-more-empty">没有匹配的页面</div>
      </div>
    </Transition>
    <nav class="md-dock" :class="{ many: compact }" aria-label="主导航">
      <div ref="navEl" class="md-nav">
        <span class="md-indicator" :class="{ ready: indicatorReady }" :style="indicatorStyle" aria-hidden="true"></span>
        <button v-for="key in dockKeys" :key="key" class="md-item" :data-dock-key="key" :class="{ active: store.currentView === key }" :title="routeLabel(key)" @click="go(key)">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" v-html="ROUTE_ICONS[key]"></svg>
          <span>{{ routeLabel(key) }}</span>
        </button>
        <button class="md-item" data-dock-key="__more" :class="{ active: moreOpen }" title="更多" @click="moreOpen = !moreOpen; moreQuery = ''">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" v-html="ROUTE_ICONS.more"></svg>
          <span>更多</span>
        </button>
      </div>
      <div class="md-launch-wrap">
        <button class="md-launch" :class="{ running, launching }" :disabled="launching" :title="currentName" @click="launch">
          <svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M8 5.5v13l11-6.5Z"/></svg>
          <span>{{ launching ? '启动中' : running ? '运行中' : '启动' }}</span>
        </button>
      </div>
    </nav>
  </div>
</template>