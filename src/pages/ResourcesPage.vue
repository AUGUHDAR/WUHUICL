<script setup lang="ts">
import { uiConfirm, uiPrompt } from '../uiDialog';
import { computed, onMounted, ref, watch } from 'vue';
import { errText, fsPath, getModIcons, importResources, listFs, modCatalogAt, openDir, removeFs, selectFiles, setModsLockedAt, toggleDisableFs } from '../api';
import { activeInstalled, selectInstance, selectedInstance, store, toast } from '../store';
import type { FsEntry } from '@shared/types';
import type { ManagedMod } from '@shared/modManagement';

const props = defineProps<{ kind: 'mods' | 'packs' | 'shaders' }>();
const META = {
  mods: { title: '模组', rel: 'mods', noun: '模组', placeholder: '搜索模组名称或文件名', link: true },
  packs: { title: '资源包', rel: 'resourcepacks', noun: '资源包', placeholder: '搜索资源包', link: false },
  shaders: { title: '光影', rel: 'shaderpacks', noun: '光影包', placeholder: '搜索光影包', link: false }
} as const;
const meta = computed(() => META[props.kind]);
const entries = ref<FsEntry[]>([]);
const catalog = ref<Record<string, ManagedMod>>({});
const icons = ref<Record<string, string>>({});
const dir = ref('');
const loading = ref(false);
const error = ref('');
const query = ref('');
const busy = ref<Record<string, boolean>>({});
const importBusy = ref(false);
const version = computed(() => selectedInstance.value || null);
const rel = computed(() => {
  const v = version.value;
  return v ? `versions/${v.id}/${meta.value.rel}` : meta.value.rel;
});

const rows = computed(() => {
  const q = query.value.trim().toLowerCase();
  return entries.value
    .filter((e) => !e.isDir)
    .map((e) => {
      const info = catalog.value[e.name] || catalog.value[e.name.replace(/\.disabled$/, '')];
      return { ...e, title: info?.name || e.name.replace(/\.disabled$/, ''), version: info?.version || '', disabled: e.name.endsWith('.disabled'), locked: !!info?.locked, icon: icons.value[e.name] || icons.value[info?.fileName || ''] || '' };
    })
    .filter((e) => !q || `${e.title} ${e.name}`.toLowerCase().includes(q))
    .sort((a, b) => b.mtime - a.mtime);
});
const disabledCount = computed(() => rows.value.filter((r) => r.disabled).length);

function fmtSize(n: number) {
  if (!n) return '—';
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}
function fmtTime(ms: number) {
  if (!ms) return '';
  const d = new Date(ms);
  const now = Date.now();
  const days = Math.max(0, Math.round((now - ms) / 86400000));
  if (days === 0) return '今天';
  if (days < 30) return `${days} 天前`;
  return d.toLocaleDateString('zh-CN');
}

async function load() {
  const v = version.value;
  if (!v) { entries.value = []; catalog.value = {}; icons.value = {}; dir.value = ''; return; }
  loading.value = true; error.value = '';
  try {
    const folder = v.folder || store.settings?.activeFolder || store.settings?.gameDir || '';
    const [list, path] = await Promise.all([listFs(rel.value, folder), fsPath(rel.value, folder).catch(() => '')]);
    entries.value = list || [];
    dir.value = path || '';
    catalog.value = {}; icons.value = {};
    if (props.kind === 'mods' && dir.value) {
      try {
        const mods = await modCatalogAt(dir.value);
        catalog.value = Object.fromEntries((mods || []).map((m) => [m.fileName, m]));
      } catch { /* 目录不可读时退回纯文件名 */ }
    }
    const names = entries.value.filter((x) => !x.isDir).map((x) => x.name);
    if (names.length) {
      try { icons.value = (await getModIcons(v.id, names, folder, props.kind)) || {}; } catch { /* 图标缺失不影响列表 */ }
    }
  } catch (e) { error.value = errText(e); entries.value = []; }
  finally { loading.value = false; }
}

async function pickVersion(id: string) {
  const v = activeInstalled.value.find((x) => x.id === id);
  if (v) await selectInstance(v.id, v.folder);
}
async function doImport() {
  const v = version.value;
  if (!v || importBusy.value) return;
  const filter = props.kind === 'mods' ? ['模组|*.jar'] : props.kind === 'packs' ? ['资源包|*.zip'] : ['光影包|*.zip'];
  const files = await selectFiles(filter).catch(() => [] as string[]);
  if (!files.length) return;
  importBusy.value = true;
  try {
    const count = await importResources(files, v.id, v.folder || store.settings?.activeFolder || store.settings?.gameDir || '', meta.value.rel);
    toast(`已导入 ${count} 项${meta.value.noun}`, 'success');
    await load();
  } catch (e) { toast('导入失败：' + errText(e), 'error'); }
  finally { importBusy.value = false; }
}
async function toggle(entry: { name: string; disabled: boolean }) {
  const v = version.value; if (!v || busy.value[entry.name]) return;
  busy.value[entry.name] = true;
  try {
    await toggleDisableFs(rel.value, entry.name, v.folder || '');
    toast(entry.disabled ? '已启用' : '已禁用', 'success');
    await load();
  } catch (e) { toast('操作失败：' + errText(e), 'error'); }
  finally { busy.value[entry.name] = false; }
}
async function toggleLock(entry: { name: string; locked: boolean }) {
  const v = version.value; if (!v || !dir.value) return;
  const name = entry.name.replace(/\.disabled$/, '');
  try {
    await setModsLockedAt(dir.value, [name], !entry.locked);
    await load();
  } catch (e) { toast('操作失败：' + errText(e), 'error'); }
}
async function remove(entry: { name: string; title: string }) {
  const v = version.value; if (!v) return;
  if (!(await uiConfirm({ title: `删除「${entry.title}」？`, message: '文件会从当前版本的目录中移除，无法在这里撤销。', confirmText: '删除', danger: true }))) return;
  try {
    const list = await removeFs(rel.value, entry.name, v.folder || '');
    if (Array.isArray(list)) entries.value = list; else await load();
    toast('已删除', 'success');
  } catch (e) { toast('删除失败：' + errText(e), 'error'); }
}
async function openFolder() {
  const v = version.value; if (!v) return;
  try { await openDir(rel.value, v.folder || ''); } catch (e) { toast('打开失败：' + errText(e), 'error'); }
}

watch(() => [props.kind, version.value?.id, version.value?.folder, store.fsRefreshTick], () => void load());
onMounted(() => void load());
</script>

<template>
  <section class="pg pg--content">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">{{ meta.title }}</h1>
        <p class="pg-sub">{{ rows.length }} 个{{ meta.noun }}<template v-if="disabledCount"> · {{ disabledCount }} 个已禁用</template></p>
      </div>
      <div class="pg-actions">
        <select v-if="activeInstalled.length" class="pg-select" :value="version?.id || ''" aria-label="选择版本" @change="pickVersion(($event.target as HTMLSelectElement).value)">
          <option v-for="v in activeInstalled" :key="v.id" :value="v.id">{{ v.id }}</option>
        </select>
        <button v-if="!activeInstalled.length" class="pg-btn primary" @click="store.currentView = 'game-download'">下载版本</button>
        <template v-else>
          <button v-if="meta.link" class="pg-btn" @click="store.currentView = 'community'">去社区找模组</button>
          <button class="pg-btn" @click="openFolder">打开文件夹</button>
          <button class="pg-btn primary" :disabled="importBusy" @click="doImport">{{ importBusy ? '导入中…' : `导入${meta.noun}` }}</button>
        </template>
      </div>
    </header>

    <div class="pg-card res-card">
      <div class="res-toolbar">
        <label class="pg-search">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg>
          <input v-model="query" :placeholder="meta.placeholder" aria-label="搜索" />
        </label>
        <span class="res-path" v-if="dir" :title="dir">{{ dir }}</span>
      </div>

      <div v-if="error" class="dl-error">{{ error }} <button type="button" @click="load">重试</button></div>
      <div v-else-if="!version" class="pg-empty">
        <img :src="'/loaders/grass.png'" alt="" />
        <b>还没有可管理的版本</b>
        <span>先下载一个游戏版本</span>
        <button class="pg-btn primary" @click="store.currentView = 'game-download'">下载版本</button>
      </div>
      <div v-else-if="loading && !entries.length" class="pg-empty sm">正在读取{{ meta.noun }}…</div>
      <div v-else-if="!rows.length" class="pg-empty">
        <img :src="'/loaders/grass.png'" alt="" />
        <b>{{ query ? '没有匹配的' + meta.noun : `还没有安装${meta.noun}` }}</b>
        <span>{{ query ? '换个关键词试试' : '点击右上角导入，或把文件拖进窗口' }}</span>
      </div>
      <div v-else class="res-list">
        <div v-for="r in rows" :key="r.name" class="res-row" :class="{ off: r.disabled }">
          <img v-if="r.icon" class="res-ico" :src="r.icon" alt="" />
          <span v-else class="res-ico ph">{{ (r.title || r.name).slice(0, 1).toUpperCase() }}</span>
          <div class="res-main">
            <div class="res-name"><span>{{ r.title }}</span><em v-if="r.disabled">已禁用</em><em v-if="r.locked" class="lock">已锁定</em></div>
            <div class="res-meta">
              <span>{{ r.name }}</span><i></i><span>{{ fmtSize(r.size) }}</span><template v-if="r.version"><i></i><span>{{ r.version }}</span></template><template v-if="fmtTime(r.mtime)"><i></i><span>{{ fmtTime(r.mtime) }}</span></template>
            </div>
          </div>
          <div class="res-actions">
            <button v-if="kind === 'mods'" class="res-ico-btn" :title="r.locked ? '解锁' : '锁定'" :disabled="!!busy[r.name]" @click="toggleLock(r)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><rect x="5" y="11" width="14" height="9" rx="2"/><path :d="r.locked ? 'M8 11V8a4 4 0 0 1 8 0v3' : 'M8 11V8a4 4 0 0 1 7.5-2'"/></svg>
            </button>
            <button class="res-switch" :class="{ on: !r.disabled }" role="switch" :aria-checked="!r.disabled" :title="r.disabled ? '启用' : '禁用'" :disabled="!!busy[r.name]" @click="toggle(r)"><i></i></button>
            <button class="res-ico-btn danger" title="删除" @click="remove(r)">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/></svg>
            </button>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>