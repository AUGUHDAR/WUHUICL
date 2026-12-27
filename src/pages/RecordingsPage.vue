<script setup lang="ts">
import { uiConfirm, uiPrompt } from '../uiDialog';
import { computed, onMounted, ref, watch } from 'vue';
import { errText } from '../api';
import { selectedInstance, store, toast } from '../store';
import SelectMenu from '../components/SelectMenu.vue';
import type { RecordingCatalog, RecordingEntry, RecordingRequest, RecordingResult } from '@shared/recordings';

const invoke = <T,>(channel: string, ...args: unknown[]) => window.kamucl.invoke(channel, ...args) as Promise<T>;
const data = ref<RecordingCatalog>({ entries: [], warnings: [], library: '', instances: [] });
const scope = ref<'instance' | 'folder'>('instance');
const kind = ref<'all' | 'replaymod' | 'flashback'>('all');
const query = ref(''); const loading = ref(false); const busy = ref(false); const error = ref('');
const selected = ref<string[]>([]); const targetId = ref('');
const instanceOptions = computed(() => data.value.instances.map((i) => ({ value: i.id, label: i.name || i.id })));
const target = computed(() => {
  const v = data.value.instances.find((i) => i.id === (targetId.value || selectedInstance.value?.id));
  return v ? { id: v.id, folder: v.folder } : null;
});
const filtered = computed(() => data.value.entries.filter((e) => {
  if (kind.value !== 'all' && e.kind !== kind.value) return false;
  if (scope.value === 'instance' && !e.library && e.instanceId !== target.value?.id) return false;
  return `${e.name} ${e.source}`.toLowerCase().includes(query.value.trim().toLowerCase());
}).sort((a, b) => b.modified - a.modified));
const size = (n: number) => n < 1048576 ? `${(n / 1024).toFixed(0)} KB` : `${(n / 1048576).toFixed(1)} MB`;
const kindLabel = (k: string) => k === 'replaymod' ? 'ReplayMod' : k === 'flashback' ? 'Flashback' : k;

async function load(silent = false, force = false) {
  if (!silent) loading.value = true; error.value = '';
  try { data.value = (await invoke<RecordingCatalog>('recordings:list', scope.value, target.value ?? {}, force)) || { entries: [], warnings: [], library: '', instances: [] }; }
  catch (e) { if (!silent) error.value = errText(e); }
  finally { loading.value = false; }
}
watch(() => store.fsRefreshTick, () => void load(true));
watch([scope, targetId], () => void load());
function toggle(id: string) { selected.value = selected.value.includes(id) ? selected.value.filter((x) => x !== id) : [...selected.value, id]; }
function toggleAll() { const ids = filtered.value.map((e) => e.id); selected.value = ids.every((id) => selected.value.includes(id)) ? [] : ids; }
function finish(r: RecordingResult[]) { const failed = r.filter((x) => !x.ok).length; toast(`完成 ${r.length - failed} 项${failed ? `，${failed} 项失败` : ''}`, failed ? 'error' : 'success'); }
async function doImport() {
  if (busy.value) return; busy.value = true;
  try { const r = await invoke<RecordingResult[] | null>('recordings:import'); if (r) finish(r); await load(true, true); }
  catch (e) { toast('导入失败：' + errText(e), 'error'); }
  finally { busy.value = false; }
}
async function operate(action: RecordingRequest['action'], ids: string[]) {
  if (!ids.length || busy.value) return;
  if (action === 'trash' && !(await uiConfirm({ title: `移到回收站 ${ids.length} 个录像？`, confirmText: '移到回收站', danger: true }))) return;
  busy.value = true;
  try { const r = await invoke<RecordingResult[] | null>('recordings:operate', { action, ids, target: target.value ?? undefined } satisfies RecordingRequest); if (r) finish(r); selected.value = []; await load(true, true); }
  catch (e) { toast('操作失败：' + errText(e), 'error'); }
  finally { busy.value = false; }
}
async function open(e: RecordingEntry) { try { await invoke('recordings:open', e.id); } catch (err) { toast(errText(err), 'error'); } }
onMounted(() => void load());
</script>

<template>
  <section class="pg pg--content">
    <header class="pg-head">
      <div><h1 class="pg-title">录像</h1><p class="pg-sub">{{ filtered.length }} 个录像</p></div>
      <div class="pg-actions">
        <div class="pg-tabs">
          <button type="button" :class="{ on: scope === 'instance' }" @click="scope = 'instance'">当前实例 + 收藏库</button>
          <button type="button" :class="{ on: scope === 'folder' }" @click="scope = 'folder'">全部</button>
        </div>
        <SelectMenu v-if="scope === 'instance' && data.instances.length" class="pg-select" aria-label="选择实例" :model-value="targetId || target?.id || ''" :options="instanceOptions" @update:model-value="targetId = $event" />
        <button class="pg-btn" :disabled="loading" @click="load(false, true)">刷新</button>
        <button class="pg-btn primary" :disabled="busy" @click="doImport">导入录像</button>
      </div>
    </header>
    <div class="pg-card res-card">
      <div class="res-toolbar">
        <label class="pg-search"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg><input v-model="query" placeholder="搜索录像" /></label>
        <div class="pg-tabs">
          <button type="button" :class="{ on: kind === 'all' }" @click="kind = 'all'">全部</button>
          <button type="button" :class="{ on: kind === 'replaymod' }" @click="kind = 'replaymod'">ReplayMod</button>
          <button type="button" :class="{ on: kind === 'flashback' }" @click="kind = 'flashback'">Flashback</button>
        </div>
        <template v-if="filtered.length">
          <button class="pg-btn sm" @click="toggleAll">{{ filtered.every(e => selected.includes(e.id)) ? '取消全选' : '全选' }}</button>
          <template v-if="selected.length">
            <span class="pg-chip">已选 {{ selected.length }}</span>
            <button class="pg-btn sm" :disabled="busy" @click="operate('collect', selected)">收藏</button>
            <button class="pg-btn sm" :disabled="busy" @click="operate('export', selected)">导出</button>
            <button class="pg-btn sm" :disabled="busy" @click="operate('dispatch', selected)">分发到实例</button>
            <button class="pg-btn sm danger" :disabled="busy" @click="operate('trash', selected)">移到回收站</button>
          </template>
        </template>
      </div>
      <div v-if="error" class="dl-error">{{ error }} <button type="button" @click="load()">重试</button></div>
      <div v-else-if="loading && !data.entries.length" class="pg-empty sm">读取录像…</div>
      <div v-else-if="!filtered.length" class="pg-empty"><b>{{ query ? '没有匹配的录像' : '还没有录像' }}</b><span>{{ query ? '换个关键词' : '在游戏里录制后会自动出现在这里，也可以点导入' }}</span></div>
      <div v-else class="media-list">
        <div v-for="e in filtered" :key="e.id" class="media-row" :class="{ on: selected.includes(e.id) }" @dblclick="open(e)">
          <input type="checkbox" :checked="selected.includes(e.id)" aria-label="选择录像" @change="toggle(e.id)" />
          <span class="media-badge">{{ kindLabel(e.kind) }}</span>
          <div class="media-main"><b>{{ e.name }}</b><small>{{ e.source }} · {{ size(e.size) }} · {{ new Date(e.modified).toLocaleString('zh-CN') }}</small></div>
          <button class="pg-btn sm" @click="open(e)">打开</button>
        </div>
      </div>
    </div>
  </section>
</template>