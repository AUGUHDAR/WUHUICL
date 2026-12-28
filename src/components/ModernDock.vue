<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch } from 'vue';
import { errText, killAllGames } from '../api';
import { launchInstance } from '../launchActions';
import { selectedInstance, store, toast } from '../store';
import { uiConfirm } from '../uiDialog';
import { uiPrefs } from '../uiPrefs';
import { activeGameLaunchStates, launchButtonLabel, launchStateForInstance } from '@shared/launchTracking';
import { ROUTE_ICONS, routeLabel, routesByGroup, dockDisplayMode, matchRouteQuery } from '../uiRoutes';

const moreOpen = ref(false);
const moreQuery = ref('');
const selectedFolder = computed(() => selectedInstance.value?.folder ?? store.settings?.activeFolder ?? store.settings?.gameDir ?? '');
const selectedLaunch = computed(() => {
  const v = selectedInstance.value;
  return v ? launchStateForInstance(store.launchStates, v.id, selectedFolder.value) : null;
});
const selectedStatus = computed(() => selectedLaunch.value?.status ?? '');
const launching = computed(() => selectedStatus.value === 'launching' || selectedStatus.value === 'waiting-window');
const running = computed(() => selectedStatus.value === 'running');
const repairing = computed(() => {
  if (selectedStatus.value !== 'launching') return false;
  const text = (store.progress?.text || '').trim();
  return store.progress?.stage === 'repair' || /补全|修复/.test(text);
});
const activeGames = computed(() => activeGameLaunchStates(store.launchStates));
const currentName = computed(() => selectedInstance.value ? (selectedInstance.value.modpackName || selectedInstance.value.id) : '选择版本');
const launchLabel = computed(() => launchButtonLabel(selectedLaunch.value, !!selectedInstance.value?.incomplete, repairing.value));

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
  if (running.value) { toast('这个版本已经在运行了，切换另一个版本即可多开', 'info'); return; }
  const version = selectedInstance.value;
  if (!version?.id) { toast('请先选择或下载一个版本', 'info'); go('game'); return; }
  if (!store.selectedAccount) { toast('请先在账号页选择或添加账号', 'error'); go('accounts'); return; }
  const folder = version.folder ?? selectedFolder.value;
  await launchInstance({ id: version.id, folder, switchSelection: true });
}
async function forceStop() {
  const games = activeGames.value;
  if (!games.length) return;
  const names = [...new Set(games.map((g) => g.versionId || '游戏'))].join('、');
  const anyRunning = games.some((g) => g.status === 'running' || g.status === 'waiting-window');
  const ok = await uiConfirm({
    title: anyRunning
      ? games.length > 1
        ? `强制结束全部 Minecraft 进程（${games.length} 个）？`
        : '强制结束 Minecraft 进程？'
      : '取消正在准备启动的游戏？',
    message: anyRunning
      ? `正在运行：${names}。未保存的游戏进度会丢失。`
      : `正在启动：${names}。将立即取消这次启动，不会进入游戏。`,
    confirmText: anyRunning ? '强制结束' : '取消启动',
    danger: true
  });
  if (!ok) return;
  try {
    const result = await killAllGames();
    const stopped = result.stopped ?? 0;
    const cancelled = result.cancelled ?? 0;
    const parts: string[] = [];
    if (stopped) parts.push(`结束 ${stopped} 个进程`);
    if (cancelled) parts.push(`取消 ${cancelled} 个启动`);
    const failed = result.errors?.length ?? 0;
    toast(
      parts.length ? `${parts.join('，')}${failed ? `，${failed} 个未能结束` : ''}` : '已停止',
      failed ? 'error' : 'success'
    );
  } catch (error) {
    toast('强制结束失败：' + errText(error), 'error');
  }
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
        <Transition name="md-stop-pop">
          <button v-if="activeGames.length" type="button" class="md-stop" title="强制结束 Minecraft 进程" aria-label="强制结束 Minecraft 进程" @click="forceStop">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><rect x="6" y="6" width="12" height="12" rx="2" fill="currentColor" stroke="none"/><path d="m4 4 16 16" /></svg>
          </button>
        </Transition>
        <button class="md-launch" :class="{ running, launching: selectedStatus === 'launching', waiting: selectedStatus === 'waiting-window', repairing }" :disabled="launching" :title="`${currentName} · ${launchLabel}`" @click="launch">
          <svg v-if="selectedStatus !== 'waiting-window'" viewBox="0 0 24 24" fill="currentColor" stroke="none"><path v-if="selectedStatus !== 'running'" d="M8 5.5v13l11-6.5Z"/><rect v-else x="7" y="7" width="10" height="10" rx="2"/></svg>
          <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><circle cx="12" cy="12" r="8"/><path d="M12 8v4l2.5 2"/></svg>
          <span>{{ launchLabel }}</span>
        </button>
      </div>
    </nav>
  </div>
</template>