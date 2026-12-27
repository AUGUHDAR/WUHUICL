<script setup lang="ts">
import { uiConfirm, uiPrompt } from '../uiDialog';
import { computed, defineAsyncComponent, onMounted, ref, watch } from 'vue';
import { errText } from '../api';
import { selectedInstance, store, toast } from '../store';
import SelectMenu from '../components/SelectMenu.vue';
import type { ProjectionCatalog, ProjectionEntry, ProjectionResult } from '@shared/projections';
import type { SchematicPreviewSource } from '../lab/schematic-preview/backend';

const SchematicWorkshopWorkspace = defineAsyncComponent(() => import('../features/SchematicWorkshopWorkspace.vue'));

const invoke = <T,>(channel: string, ...args: unknown[]) => window.kamucl.invoke(channel, ...args) as Promise<T>;
const data = ref<ProjectionCatalog>({ entries: [], warnings: [], library: '', instances: [] });
const scope = ref<'instance' | 'folder'>('instance');
const query = ref(''); const loading = ref(false); const busy = ref(false); const error = ref('');
const selected = ref<string[]>([]); const targetId = ref('');
const instanceOptions = computed(() => data.value.instances.map((i) => ({ value: i.id, label: i.name || i.id })));
const target = computed(() => {
  const v = data.value.instances.find((i) => i.id === (targetId.value || selectedInstance.value?.id));
  return v ? { id: v.id, folder: v.folder } : {};
});
const filtered = computed(() => data.value.entries.filter((e) => {
  if (scope.value === 'instance' && e.instanceId !== target.value.id) return false;
  return `${e.name} ${e.source} ${e.kind}`.toLowerCase().includes(query.value.trim().toLowerCase());
}).sort((a, b) => b.modified - a.modified));
const size = (n: number) => n < 1048576 ? `${(n / 1024).toFixed(0)} KB` : `${(n / 1048576).toFixed(1)} MB`;

async function load(silent = false, force = false) {
  if (!silent) loading.value = true; error.value = '';
  try { data.value = (await invoke<ProjectionCatalog>('projections:list', scope.value, target.value, force)) || { entries: [], warnings: [], library: '', instances: [] }; }
  catch (e) { if (!silent) error.value = errText(e); }
  finally { loading.value = false; }
}
watch(() => store.fsRefreshTick, () => void load(true));
watch([scope, targetId], () => void load());
function toggle(id: string) { selected.value = selected.value.includes(id) ? selected.value.filter((x) => x !== id) : [...selected.value, id]; }
function toggleAll() { const ids = filtered.value.map((e) => e.id); selected.value = ids.every((id) => selected.value.includes(id)) ? [] : ids; }
function finish(r: ProjectionResult[]) { const failed = r.filter((x) => !x.ok).length; toast(`完成 ${r.length - failed} 项${failed ? `，${failed} 项失败` : ''}`, failed ? 'error' : 'success'); }
async function doImport() {
  if (busy.value) return; busy.value = true;
  try { const r = await invoke<ProjectionResult[] | null>('projections:import'); if (r) finish(r); await load(true, true); }
  catch (e) { toast('导入失败：' + errText(e), 'error'); }
  finally { busy.value = false; }
}
async function operate(action: 'collect' | 'export' | 'dispatch' | 'trash', ids: string[]) {
  if (!ids.length || busy.value) return;
  if (action === 'trash' && !(await uiConfirm({ title: `移到回收站 ${ids.length} 个投影？`, confirmText: '移到回收站', danger: true }))) return;
  busy.value = true;
  try { const r = await invoke<ProjectionResult[] | null>('projections:operate', { action, ids, target: target.value }); if (r) finish(r); selected.value = []; await load(true, true); }
  catch (e) { toast('操作失败：' + errText(e), 'error'); }
  finally { busy.value = false; }
}
async function open(e: ProjectionEntry) { try { await invoke('projections:open', e.id, target.value); } catch (err) { toast(errText(err), 'error'); } }

/* 3D 工坊：litematic / schem 可在内置预览里看结构，其余格式走系统打开 */
const canRender = (e: ProjectionEntry) => !e.error && (e.kind === 'litematic' || e.kind === 'schem');
const entryPath = (e: ProjectionEntry) => {
  const sep = e.directory.includes('\\') ? '\\' : '/';
  return `${e.directory.replace(/[\\/]+$/, '')}${sep}${e.name}`;
};
const workshopOpen = ref(false);
const workshopKey = ref(0);
const workshopSource = ref<SchematicPreviewSource | null>(null);
function openWorkshop(e?: ProjectionEntry) {
  workshopSource.value = e && canRender(e) ? { kind: 'external', path: entryPath(e) } : null;
  workshopKey.value += 1;
  workshopOpen.value = true;
}
onMounted(() => void load());
</script>

<template>
  <section class="pg pg--wide">
    <header class="pg-head">
      <div><h1 class="pg-title">投影</h1><p class="pg-sub">{{ filtered.length }} 个投影文件</p></div>
      <div class="pg-actions">
        <div class="pg-tabs">
          <button type="button" :class="{ on: scope === 'instance' }" @click="scope = 'instance'">当前实例</button>
          <button type="button" :class="{ on: scope === 'folder' }" @click="scope = 'folder'">全部实例</button>
        </div>
        <SelectMenu v-if="scope === 'instance' && data.instances.length" class="pg-select" aria-label="选择实例" :model-value="targetId || target.id || ''" :options="instanceOptions" @update:model-value="targetId = $event" />
        <button class="pg-btn" :disabled="loading" @click="load(false, true)">刷新</button>
        <button class="pg-btn" @click="openWorkshop()">3D 工坊</button>
        <button class="pg-btn primary" :disabled="busy" @click="doImport">导入投影</button>
      </div>
    </header>
    <div class="pg-card res-card">
      <div class="res-toolbar">
        <label class="pg-search"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg><input v-model="query" placeholder="搜索投影" /></label>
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
      <div v-else-if="loading && !data.entries.length" class="pg-empty sm">读取投影…</div>
      <div v-else-if="!filtered.length" class="pg-empty"><b>{{ query ? '没有匹配的投影' : '还没有投影' }}</b><span>{{ query ? '换个关键词' : '把 litematic、schem 拖进来，或点导入' }}</span></div>
      <div v-else class="media-list">
        <div v-for="e in filtered" :key="e.id" class="media-row" :class="{ on: selected.includes(e.id) }" @dblclick="open(e)">
          <input type="checkbox" :checked="selected.includes(e.id)" aria-label="选择投影" @change="toggle(e.id)" />
          <span class="media-badge">{{ e.kind }}</span>
          <div class="media-main"><b>{{ e.name }}</b><small>{{ e.source }} · {{ size(e.size) }}<template v-if="e.blocks"> · {{ e.blocks }} 方块</template><template v-if="e.gameVersion"> · {{ e.gameVersion }}</template></small></div>
          <button v-if="canRender(e)" class="pg-btn sm" @click="openWorkshop(e)">3D 预览</button>
          <button class="pg-btn sm" @click="open(e)">打开</button>
        </div>
      </div>
    </div>

    <Teleport to="body">
      <Transition name="ws">
      <div v-if="workshopOpen" class="workshop-mask" role="dialog" aria-label="3D 投影工坊" @click.self="workshopOpen = false">
      <div class="workshop-modal">
        <header class="workshop-bar">
          <b>3D 工坊</b>
          <span>{{ workshopSource ? '预览投影结构' : '导入或拖入投影文件查看结构' }}</span>
          <button class="pg-btn sm" type="button" @click="workshopOpen = false">关闭</button>
        </header>
        <div class="workshop-body">
          <SchematicWorkshopWorkspace :key="workshopKey" :auto-open="workshopSource" />
        </div>
      </div>
      </div>
      </Transition>
    </Teleport>
  </section>
</template>