<script setup lang="ts">
import { uiConfirm, uiPrompt } from '../uiDialog';
import { computed, onMounted, ref, watch } from 'vue';
import { errText } from '../api';
import { selectedInstance, store, toast } from '../store';
import { managedImageUrl } from '../managedAssets';
import SelectMenu from '../components/SelectMenu.vue';
import type { ScreenshotCatalog, ScreenshotEntry, ScreenshotRequest, ScreenshotResult } from '@shared/screenshots';

const invoke = <T,>(channel: string, ...args: unknown[]) => window.kamucl.invoke(channel, ...args) as Promise<T>;
const PAGE = 24;
const scope = ref<'instance' | 'folder'>(localStorage.getItem('wuhuicl.shotScope') === 'folder' ? 'folder' : 'instance');
const data = ref<ScreenshotCatalog>({ entries: [], warnings: [], folderRoot: '', instances: [] });
const loading = ref(false); const busy = ref(false); const error = ref('');
const query = ref(''); const page = ref(1); const sort = ref<'new' | 'old' | 'name'>('new');
const selected = ref<string[]>([]); const thumbs = ref<Record<string, string>>({});
const instanceOptions = computed(() => data.value.instances.map((i) => ({ value: i.id, label: i.name || i.id })));
const SORT_OPTIONS = [
  { value: 'new', label: '最新优先' },
  { value: 'old', label: '最早优先' },
  { value: 'name', label: '按名称' }
];
const targetId = ref('');
watch(scope, (v) => localStorage.setItem('wuhuicl.shotScope', v));
watch(() => store.fsRefreshTick, () => void load(true));

const target = computed<{ id: string; folder: string } | null>(() => {
  const id = targetId.value || store.resourceVersionId || selectedInstance.value?.id;
  const v = data.value.instances.find((i) => i.id === id) || selectedInstance.value;
  return v ? { id: v.id, folder: v.folder } : null;
});
const filtered = computed(() => data.value.entries.filter((e) =>
  (scope.value === 'folder' || (e.instanceId === target.value?.id) || (!e.instanceId && e.shared && e.folder === target.value?.folder)) &&
  `${e.name} ${e.source}`.toLowerCase().includes(query.value.trim().toLowerCase())));
const sorted = computed(() => {
  const r = [...filtered.value];
  if (sort.value === 'name') r.sort((a, b) => a.name.localeCompare(b.name, 'zh-Hans-CN'));
  else if (sort.value === 'old') r.sort((a, b) => a.modified - b.modified);
  else r.sort((a, b) => b.modified - a.modified);
  return r;
});
const pages = computed(() => Math.max(1, Math.ceil(sorted.value.length / PAGE)));
const rows = computed(() => sorted.value.slice((page.value - 1) * PAGE, page.value * PAGE));
watch([query, sort, scope], () => { page.value = 1; selected.value = []; });
watch(page, () => { selected.value = []; });

const size = (n: number) => n < 1048576 ? `${(n / 1024).toFixed(0)} KB` : `${(n / 1048576).toFixed(1)} MB`;
const dateText = (n: number) => n ? new Date(n).toLocaleString('zh-CN', { month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' }) : '';
const thumbKey = (e: ScreenshotEntry) => `${e.id}:${e.modified}`;

async function loadThumbs(list: ScreenshotEntry[]) {
  const missing = list.filter((e) => !thumbs.value[thumbKey(e)]);
  if (!missing.length) return;
  try {
    const r = await invoke<{ thumbs: Record<string, string> }>('screenshots:thumbs', missing.map((e) => e.id), 420);
    for (const e of missing) { const v = r.thumbs?.[e.id]; if (typeof v === 'string') thumbs.value = { ...thumbs.value, [thumbKey(e)]: managedImageUrl(v) }; }
  } catch { /* 占位 */ }
}
watch(rows, (list) => void loadThumbs(list), { immediate: true });

async function load(silent = false) {
  if (!silent) loading.value = true; error.value = '';
  try {
    const r = await invoke<ScreenshotCatalog>('screenshots:list', scope.value, target.value ?? {}, silent);
    data.value = r || { entries: [], warnings: [], folderRoot: '', instances: [] };
    if (!data.value.instances.some((i) => i.id === targetId.value)) targetId.value = '';
    page.value = Math.min(page.value, pages.value);
  } catch (e) { if (!silent) error.value = errText(e); }
  finally { loading.value = false; }
}
function toggle(id: string) { selected.value = selected.value.includes(id) ? selected.value.filter((x) => x !== id) : [...selected.value, id]; }
function togglePage() { const ids = rows.value.map((e) => e.id); selected.value = ids.every((id) => selected.value.includes(id)) ? selected.value.filter((id) => !ids.includes(id)) : [...new Set([...selected.value, ...ids])]; }

async function open(e: ScreenshotEntry) { try { await invoke('screenshots:open', target.value ?? {}, e.id); } catch (err) { toast(errText(err), 'error'); } }
async function doImport() {
  if (busy.value) return; busy.value = true;
  try { const r = await invoke<ScreenshotResult[] | null>('screenshots:import'); if (r) finish(r); await load(true); }
  catch (e) { toast('导入失败：' + errText(e), 'error'); }
  finally { busy.value = false; }
}
function finish(r: ScreenshotResult[]) {
  const failed = r.filter((x) => !x.ok).length;
  toast(`完成 ${r.length - failed} 项${failed ? `，${failed} 项失败` : ''}`, failed ? 'error' : 'success');
}
async function operate(action: ScreenshotRequest['action'], ids: string[]) {
  if (!ids.length || busy.value) return;
  if (action === 'trash' && !(await uiConfirm({ title: `移到回收站 ${ids.length} 张截图？`, confirmText: '移到回收站', danger: true }))) return;
  busy.value = true;
  try { const r = await invoke<ScreenshotResult[] | null>('screenshots:operate', { action, ids, target: target.value ?? undefined } satisfies ScreenshotRequest); if (r) finish(r); selected.value = []; await load(true); }
  catch (e) { toast('操作失败：' + errText(e), 'error'); }
  finally { busy.value = false; }
}
onMounted(() => void load());
</script>

<template>
  <section class="pg pg--content">
    <header class="pg-head">
      <div><h1 class="pg-title">截图</h1><p class="pg-sub">{{ filtered.length }} 张截图<template v-if="data.warnings.length"> · {{ data.warnings.length }} 个目录读取异常</template></p></div>
      <div class="pg-actions">
        <div class="pg-tabs">
          <button type="button" :class="{ on: scope === 'folder' }" @click="scope = 'folder'">全部实例</button>
          <button type="button" :class="{ on: scope === 'instance' }" @click="scope = 'instance'">当前实例</button>
        </div>
        <SelectMenu v-if="scope === 'instance' && data.instances.length" class="pg-select" aria-label="选择实例" :model-value="targetId || target?.id || ''" :options="instanceOptions" @update:model-value="targetId = $event; load()" />
        <button class="pg-btn" :disabled="busy || loading" @click="load(true)">刷新</button>
        <button class="pg-btn primary" :disabled="busy" @click="doImport">导入截图</button>
      </div>
    </header>

    <div class="pg-card res-card">
      <div class="res-toolbar">
        <label class="pg-search"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg><input v-model="query" placeholder="搜索截图文件名" /></label>
        <SelectMenu v-model="sort" class="pg-select sm" aria-label="排序" :options="SORT_OPTIONS" />
        <template v-if="rows.length">
          <button class="pg-btn sm" @click="togglePage">{{ rows.every(r => selected.includes(r.id)) ? '取消本页' : '全选本页' }}</button>
          <template v-if="selected.length">
            <span class="pg-chip">已选 {{ selected.length }} 张</span>
            <button class="pg-btn sm" :disabled="busy" @click="operate('export', selected)">导出</button>
            <button class="pg-btn sm" :disabled="busy" @click="operate('copy', selected)">复制到实例</button>
            <button class="pg-btn sm danger" :disabled="busy" @click="operate('trash', selected)">移到回收站</button>
          </template>
        </template>
      </div>
      <div v-if="error" class="dl-error">{{ error }} <button type="button" @click="load()">重试</button></div>
      <div v-else-if="loading && !data.entries.length" class="pg-empty sm">读取截图…</div>
      <div v-else-if="!rows.length" class="pg-empty"><b>{{ query ? '没有匹配的截图' : '还没有截图' }}</b><span>{{ query ? '换个关键词' : '按 F2 截一张，或直接拖进来' }}</span></div>
      <div v-else class="media-grid shots-grid">
        <button v-for="e in rows" :key="e.id" class="shot-card" :class="{ on: selected.includes(e.id) }" type="button" @click="open(e)" @contextmenu.prevent="toggle(e.id)">
          <span class="shot-thumb"><img v-if="thumbs[thumbKey(e)]" :src="thumbs[thumbKey(e)]" alt="" loading="lazy" /><span v-else class="shot-ph"></span><i v-if="selected.includes(e.id)" class="shot-check" @click.stop="toggle(e.id)">✓</i></span>
          <span class="shot-info"><b>{{ e.name }}</b><small>{{ size(e.size) }} · {{ dateText(e.modified) }}</small></span>
        </button>
      </div>
      <div v-if="pages > 1" class="media-pager"><button class="pg-btn sm" :disabled="page <= 1" @click="page--">上一页</button><span class="pg-chip">{{ page }} / {{ pages }}</span><button class="pg-btn sm" :disabled="page >= pages" @click="page++">下一页</button></div>
    </div>
  </section>
</template>