<script setup lang="ts">
import { uiConfirm } from '../uiDialog';
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { errText } from '../api';
import { selectedInstance, store, toast } from '../store';
import SelectMenu from '../components/SelectMenu.vue';
import ResourcePathChip from '../components/ResourcePathChip.vue';
import { useSweepSelect } from '../composables/sweepSelect';
import type { ProjectionCatalog, ProjectionEntry, ProjectionResult } from '@shared/projections';
import type { SchematicPreviewSource } from '../lab/schematic-preview/backend';

const SchematicWorkshopWorkspace = defineAsyncComponent(() => import('../features/SchematicWorkshopWorkspace.vue'));

const invoke = <T,>(channel: string, ...args: unknown[]) => window.kamucl.invoke(channel, ...args) as Promise<T>;
const data = ref<ProjectionCatalog>({ entries: [], warnings: [], library: '', instances: [] });
const scope = ref<'instance' | 'folder'>('instance');
const query = ref('');
const loading = ref(false);
const busy = ref(false);
const error = ref('');
const targetId = ref('');
const listEl = ref<HTMLElement | null>(null);
const selected = ref<Set<string>>(new Set());

const norm = (p?: string) => (p || '').replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase();
const keyOf = (i: { id: string; folder?: string }) => `${norm(i.folder)}\u0000${i.id}`;
const baseName = (p?: string) => (p || '').split(/[\\/]/).filter(Boolean).pop() || '';

const instanceOptions = computed(() => {
    const counts = new Map<string, number>();
    for (const i of data.value.instances) counts.set(i.id, (counts.get(i.id) ?? 0) + 1);
    return data.value.instances.map((i) => ({
        value: keyOf(i),
        label: (counts.get(i.id) ?? 0) > 1 && baseName(i.folder) ? `${i.name || i.id}（${baseName(i.folder)}）` : i.name || i.id
    }));
});
const target = computed(() => {
    const list = data.value.instances;
    const picked =
        list.find((i) => keyOf(i) === targetId.value) ||
        list.find((i) => i.id === selectedInstance.value?.id && norm(i.folder) === norm(selectedInstance.value?.folder)) ||
        list.find((i) => i.id === selectedInstance.value?.id) ||
        list[0];
    if (picked) return { id: picked.id, folder: picked.folder };
    const v = selectedInstance.value;
    return v ? { id: v.id, folder: v.folder } : {};
});
const activeKey = computed(() => (target.value.id ? keyOf({ id: target.value.id, folder: target.value.folder }) : ''));
const targetLabel = computed(() => {
    const t = target.value;
    if (!t.id) return '未选择实例';
    return baseName(t.folder) ? `${t.id}（${baseName(t.folder)}）` : t.id;
});

const filtered = computed(() => {
    const q = query.value.trim().toLowerCase();
    return data.value.entries
        .filter((e) => {
            if (scope.value === 'instance') {
                if (e.instanceId !== target.value.id) return false;
                if (e.folder && target.value.folder && norm(e.folder) !== norm(target.value.folder)) return false;
            }
            return !q || `${e.name} ${e.source} ${e.kind}`.toLowerCase().includes(q);
        })
        .sort((a, b) => b.modified - a.modified);
});
const selectedRows = computed(() => filtered.value.filter((e) => selected.value.has(e.id)));
const selectedCount = computed(() => selectedRows.value.length);
const allVisibleSelected = computed(() => filtered.value.length > 0 && filtered.value.every((e) => selected.value.has(e.id)));

const kindLabel = (kind: string) => ({ litematic: 'Litematic', schem: 'Sponge', schematic: 'MCEdit', nbt: 'NBT' } as Record<string, string>)[kind] || kind.toUpperCase();
const kindShort = (kind: string) => ({ litematic: 'LIT', schem: 'SCM', schematic: 'SCH', nbt: 'NBT' } as Record<string, string>)[kind] || kind.slice(0, 3).toUpperCase();
const fmtSize = (n: number) => n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(n < 10240 ? 1 : 0)} KB` : `${(n / 1048576).toFixed(1)} MB`;
const fmtTime = (ms: number) => {
    if (!ms) return '';
    const days = Math.max(0, Math.round((Date.now() - ms) / 86400000));
    if (days === 0) return '今天';
    if (days < 30) return `${days} 天前`;
    return new Date(ms).toLocaleDateString('zh-CN');
};

function toggleSelected(id: string) {
    if (busy.value) return;
    const next = new Set(selected.value);
    if (next.has(id)) next.delete(id); else next.add(id);
    selected.value = next;
}
function setSelectedMany(keys: string[], on: boolean) {
    const next = new Set(selected.value);
    for (const key of keys) { if (on) next.add(key); else next.delete(key); }
    selected.value = next;
}
function clearSelection() { selected.value = new Set(); }
function toggleSelectAll() {
    selected.value = allVisibleSelected.value ? new Set() : new Set(filtered.value.map((e) => e.id));
}
useSweepSelect({
    container: () => listEl.value,
    itemSelector: '.res-row',
    enabled: () => !loading.value && !busy.value,
    isSelected: (key) => selected.value.has(key),
    setMany: setSelectedMany
});

async function load(silent = false, force = false) {
    if (!silent) loading.value = true;
    error.value = '';
    try {
        data.value = (await invoke<ProjectionCatalog>('projections:list', scope.value, target.value, force)) || { entries: [], warnings: [], library: '', instances: [] };
        const valid = new Set(filtered.value.map((e) => e.id));
        const next = new Set([...selected.value].filter((id) => valid.has(id)));
        if (next.size !== selected.value.size) selected.value = next;
    } catch (e) {
        if (!silent) error.value = errText(e);
    } finally {
        loading.value = false;
    }
}
watch(() => store.fsRefreshTick, () => void load(true));
watch([scope, targetId], () => { selected.value = new Set(); void load(); });
watch(scope, () => { query.value = ''; });

function finish(r: ProjectionResult[]) {
    const failed = r.filter((x) => !x.ok).length;
    toast(`完成 ${r.length - failed} 项${failed ? `，${failed} 项失败` : ''}`, failed ? 'error' : 'success');
}
async function doImport() {
    if (busy.value) return;
    if (!target.value.id) { toast('请先选择一个实例，投影会导入到它的 schematics 文件夹', 'info'); return; }
    busy.value = true;
    try {
        const r = await invoke<ProjectionResult[] | null>('projections:import', target.value);
        if (r) finish(r);
        await load(true, true);
    } catch (e) {
        toast('导入失败：' + errText(e), 'error');
    } finally {
        busy.value = false;
    }
}
async function operate(action: 'collect' | 'export' | 'trash', ids: string[]) {
    if (!ids.length || busy.value) return;
    if (action === 'trash' && !(await uiConfirm({ title: `移入回收站 ${ids.length} 个投影？`, message: '文件会从磁盘移到系统回收站，投影所在实例正在运行时不会执行。', confirmText: `移入回收站（${ids.length}）`, danger: true }))) return;
    busy.value = true;
    try {
        const r = await invoke<ProjectionResult[] | null>('projections:operate', { action, ids, target: target.value });
        if (r) finish(r);
        selected.value = new Set();
        await load(true, true);
    } catch (e) {
        toast('操作失败：' + errText(e), 'error');
    } finally {
        busy.value = false;
    }
}
async function batchCollect() {
    if (!target.value.id) { toast('请先选择目标实例', 'info'); return; }
    const rows = selectedRows.value;
    const todo = rows.filter((e) => norm(e.directory) !== norm(data.value.library));
    if (!todo.length) { toast(`选中的投影已经在「${targetLabel.value}」里了`, 'info'); return; }
    await operate('collect', todo.map((e) => e.id));
}
async function batchExport() {
    await operate('export', selectedRows.value.map((e) => e.id));
}
async function batchTrash() {
    await operate('trash', selectedRows.value.map((e) => e.id));
}

/** 后端 projections:open 的语义是在资源管理器中定位文件（不是交给系统默认程序打开） */
async function reveal(e: ProjectionEntry) {
    try { await invoke('projections:open', e.id, target.value); }
    catch (err) { toast('定位失败：' + errText(err), 'error'); }
}

/* 结构工坊：litematic / schem 可在内置 3D 预览里看结构，其余格式提示用对应工具打开 */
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
function onWorkshopKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && workshopOpen.value) workshopOpen.value = false;
}
onMounted(() => {
    void load();
    window.addEventListener('keydown', onWorkshopKey);
});
onBeforeUnmount(() => window.removeEventListener('keydown', onWorkshopKey));
</script>

<template>
  <section class="pg pg--wide">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">投影</h1>
        <p class="pg-sub">
          {{ scope === 'instance' ? `${targetLabel} · ` : '全部实例 · ' }}{{ filtered.length }} 个投影文件
        </p>
      </div>
      <div class="pg-actions">
        <div class="pg-tabs" role="tablist" aria-label="投影范围">
          <button type="button" :class="{ on: scope === 'instance' }" @click="scope = 'instance'">当前实例</button>
          <button type="button" :class="{ on: scope === 'folder' }" @click="scope = 'folder'">全部实例</button>
        </div>
        <SelectMenu
          v-if="scope === 'instance' && instanceOptions.length"
          class="pg-select proj-instance-select"
          aria-label="选择实例"
          :model-value="activeKey"
          :options="instanceOptions"
          @update:model-value="targetId = $event"
        />
        <button class="pg-btn" :disabled="loading" @click="load(false, true)">刷新</button>
        <button class="pg-btn" @click="openWorkshop()">结构工坊</button>
        <button class="pg-btn primary" :disabled="busy || !target.id" :title="!target.id ? '先选择一个实例' : `导入到 ${targetLabel} 的 schematics 文件夹`" @click="doImport">导入投影</button>
      </div>
    </header>

    <ResourcePathChip v-if="data.library" label="导入与保存位置" :path="data.library" />

    <div class="pg-card res-card">
      <div class="res-toolbar">
        <label class="pg-search">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg>
          <input v-model="query" placeholder="搜索投影名称、来源或格式" aria-label="搜索投影" />
        </label>
        <span class="res-select-hint">点击条目多选 · 按住上下拖动可连选</span>
        <span v-if="data.warnings.length" class="proj-warn" :title="data.warnings.join('\n')">{{ data.warnings.length }} 条目录警告</span>
      </div>

      <Teleport to="body">
        <div v-if="selectedCount" class="res-batch" role="toolbar" aria-label="批量操作">
          <span class="res-batch-count">已选 <b>{{ selectedCount }}</b> 项</span>
          <div class="res-batch-actions">
            <button type="button" class="pg-btn sm" :disabled="busy" @click="toggleSelectAll">{{ allVisibleSelected ? '取消全选' : `全选筛选结果（${filtered.length}）` }}</button>
            <button type="button" class="pg-btn sm" :disabled="busy || !target.id" :title="`复制到 ${targetLabel} 的 schematics`" @click="batchCollect">复制到「{{ targetLabel }}」</button>
            <button type="button" class="pg-btn sm" :disabled="busy" @click="batchExport">导出到文件夹</button>
            <button type="button" class="pg-btn sm danger" :disabled="busy" @click="batchTrash">移入回收站</button>
            <button type="button" class="pg-btn sm" :disabled="busy" @click="clearSelection">取消选择</button>
          </div>
        </div>
      </Teleport>

      <div v-if="error" class="dl-error">{{ error }} <button type="button" @click="load()">重试</button></div>
      <div v-else-if="loading && !data.entries.length" class="pg-empty sm">正在扫描投影文件…</div>
      <div v-else-if="!filtered.length" class="pg-empty">
        <img src="/loaders/grass.png" alt="" />
        <b>{{ query ? '没有匹配的投影' : scope === 'instance' ? `${targetLabel} 里还没有投影` : '还没有投影' }}</b>
        <span v-if="query">换个关键词试试</span>
        <span v-else-if="scope === 'instance' && data.othersHaveProjections">同文件夹的其它实例里有投影</span>
        <span v-else>把 .litematic、.schem 文件拖进窗口，或点右上角「导入投影」</span>
        <button v-if="!query && scope === 'instance' && data.othersHaveProjections" class="pg-btn primary" @click="scope = 'folder'">查看全部实例的投影</button>
      </div>
      <div v-else ref="listEl" class="res-list" role="listbox" aria-multiselectable="true" aria-label="投影列表">
        <div
          v-for="e in filtered"
          :key="e.id"
          class="res-row"
          :class="{ selected: selected.has(e.id) }"
          :data-sweep-key="e.id"
          role="option"
          :aria-selected="selected.has(e.id)"
          tabindex="0"
          :title="e.error ? `解析失败：${e.error}` : `${e.source} · ${e.directory}`"
          @click="toggleSelected(e.id)"
          @dblclick="reveal(e)"
          @keydown.enter.prevent="toggleSelected(e.id)"
          @keydown.space.prevent="toggleSelected(e.id)"
        >
          <span class="res-ico ph proj-ico" :class="{ bad: !!e.error }">{{ kindShort(e.kind) }}</span>
          <div class="res-main">
            <div class="res-name">
              <span>{{ e.name }}</span>
              <em v-if="e.error" class="lock">解析失败</em>
            </div>
            <div class="res-meta">
              <span>{{ kindLabel(e.kind) }}</span><i></i>
              <span>{{ e.source }}</span><i></i>
              <span>{{ fmtSize(e.size) }}</span>
              <template v-if="e.blocks"><i></i><span>{{ e.blocks.toLocaleString('zh-CN') }} 方块</span></template>
              <template v-if="e.gameVersion"><i></i><span>MC {{ e.gameVersion }}</span></template>
              <template v-if="fmtTime(e.modified)"><i></i><span>{{ fmtTime(e.modified) }}</span></template>
            </div>
          </div>
          <div class="res-actions">
            <button v-if="canRender(e)" class="pg-btn sm" type="button" title="在内置 3D 工坊里预览结构" @click.stop="openWorkshop(e)">3D 预览</button>
            <button class="pg-btn sm" type="button" title="在资源管理器中定位该文件" @click.stop="reveal(e)">定位文件</button>
          </div>
        </div>
      </div>
    </div>

    <Teleport to="body">
      <Transition name="ws">
        <div v-if="workshopOpen" class="workshop-mask" role="dialog" aria-modal="true" aria-label="结构工坊" @click.self="workshopOpen = false">
          <div class="workshop-modal">
            <header class="workshop-bar">
              <b>结构工坊</b>
              <span>{{ workshopSource ? '预览投影结构 · 拖拽旋转、滚轮缩放' : '导入或拖入 litematic / schem 文件查看 3D 结构' }}</span>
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

<style scoped>
.proj-instance-select { min-width: 190px; max-width: 260px; }
.proj-ico { font-size: 9.5px; letter-spacing: .02em; font-weight: 750; }
.proj-ico.bad { background: rgba(182, 72, 63, .12); color: #b6483f; }
.proj-warn { margin-left: auto; font-size: 12px; color: #9a6a1b; cursor: help; }
@media (max-width: 900px) {
  .proj-instance-select { max-width: 200px; }
}
</style>