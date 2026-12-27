<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { errText, getVersionCatalog, installModpack, installVersion, listFabricApi, listLoaders, probeModpack, selectFile } from '../api';
import { store, toast } from '../store';
import SelectMenu from '../components/SelectMenu.vue';
import { cacheGet, cacheSet, cachedFetch } from '../netCache';
import type { FabricApiVersion, LoaderName, ModpackInfo, RemoteVersion } from '@shared/types';

const tab = ref<'game' | 'modpack'>(sessionStorage.getItem('wuhuicl.download.tab') === 'modpack' ? 'modpack' : 'game');
const loading = ref(false);
const error = ref('');
const versions = ref<RemoteVersion[]>([]);
const filter = ref<'all' | 'release' | 'snapshot'>('release');
const query = ref('');
const selected = ref<RemoteVersion | null>(null);
const loader = ref<'vanilla' | LoaderName>('vanilla');
const loaderVersions = ref<string[]>([]);
const loaderVersion = ref('');
const loaderLoading = ref(false);
const apiVersions = ref<FabricApiVersion[]>([]);
const apiVersion = ref('');
const instanceName = ref('');

const packFile = ref('');
const packInfo = ref<ModpackInfo | null>(null);
const packProbing = ref(false);

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  return versions.value.filter((v) => {
    if (filter.value !== 'all') {
      if (filter.value === 'release' && v.type !== 'release') return false;
      if (filter.value === 'snapshot' && v.type === 'release') return false;
    }
    return !q || v.id.toLowerCase().includes(q);
  }).slice(0, 160);
});
const FILTER_OPTIONS = [
  { value: 'release', label: '正式版' },
  { value: 'snapshot', label: '快照' },
  { value: 'all', label: '全部' }
];
const loaderVersionOptions = computed(() =>
  loaderLoading.value
    ? [{ value: '', label: '读取中…' }]
    : loaderVersions.value.map((lv) => ({ value: lv, label: lv }))
);
const apiVersionOptions = computed(() =>
  apiVersions.value.map((a) => ({ value: a.version, label: a.version }))
);
const progress = computed(() => selected.value ? store.installProgress[selected.value.id] ?? (store.progress?.versionId === selected.value.id ? store.progress : null) : null);
const installing = computed(() => !!selected.value && store.installing.has(selected.value.id));

function typeLabel(type: RemoteVersion['type']) {
  return type === 'release' ? '正式版' : type === 'snapshot' ? '快照' : '远古版';
}
function typeIcon(type: RemoteVersion['type']) {
  return type === 'release' ? '/loaders/grass.png' : '/loaders/stone.png';
}
function fmtReleaseTime(value?: string) {
  if (!value) return '未知发布时间';
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value.slice(0, 10);
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

async function loadCatalog(refresh = false) {
  error.value = '';
  const hit = refresh ? null : cacheGet<RemoteVersion[]>('versions:catalog', 30 * 60_000);
  if (hit) {
    versions.value = [...hit.value].sort((a, b) => (b.releaseTime || '').localeCompare(a.releaseTime || ''));
    loading.value = !hit.fresh;
    if (hit.fresh) return;
  } else {
    loading.value = true;
  }
  try {
    const r = await getVersionCatalog(refresh);
    const list = [...r.versions].sort((a, b) => (b.releaseTime || '').localeCompare(a.releaseTime || ''));
    versions.value = list;
    cacheSet('versions:catalog', list, true);
  } catch (e) {
    if (!versions.value.length) error.value = errText(e);
  } finally { loading.value = false; }
}

async function pick(v: RemoteVersion) {
  selected.value = v;
  loader.value = 'vanilla';
  loaderVersions.value = []; loaderVersion.value = ''; apiVersions.value = []; apiVersion.value = '';
  instanceName.value = '';
  sessionStorage.removeItem('wuhuicl.download.autorun');
}

async function changeLoader() {
  const v = selected.value;
  if (!v) return;
  loaderVersions.value = []; loaderVersion.value = ''; apiVersions.value = []; apiVersion.value = '';
  if (loader.value === 'vanilla') return;
  loaderLoading.value = true;
  try {
    const list = (await cachedFetch(`loaders:${loader.value}:${v.id}`, 30 * 60_000, () => listLoaders(loader.value as LoaderName, v.id), { persist: true })).value;
    loaderVersions.value = list || [];
    loaderVersion.value = loaderVersions.value[0] || '';
    if (!loaderVersions.value.length) toast('这个版本暂无该加载器', 'info');
    if (loader.value === 'fabric') {
      const apis = (await cachedFetch(`fabric-api:${v.id}`, 30 * 60_000, () => listFabricApi(v.id).catch(() => []), { persist: true }).catch(() => ({ value: [] }))).value;
      apiVersions.value = apis || [];
      apiVersion.value = apiVersions.value[0]?.version || '';
    }
  } catch (e) { toast('读取加载器失败：' + errText(e), 'error'); }
  finally { loaderLoading.value = false; }
}

async function startInstall() {
  const v = selected.value;
  if (!v || installing.value) return;
  if (loader.value !== 'vanilla' && !loaderVersion.value) { toast('先选择加载器版本', 'info'); return; }
  const opts = loader.value === 'vanilla' ? {} : {
    loader: loader.value as LoaderName,
    loaderVersion: loaderVersion.value,
    ...(loader.value === 'fabric' && apiVersion.value ? { fabricApi: apiVersion.value } : {}),
    ...(instanceName.value.trim() ? { instanceName: instanceName.value.trim() } : {})
  };
  store.installing.add(v.id);
  store.failedInstalls.delete(v.id);
  toast(`开始下载 ${v.id}`, 'info');
  try { await installVersion(v.id, opts); }
  catch (e) { store.installing.delete(v.id); store.failedInstalls.add(v.id); toast('安装失败：' + errText(e), 'error'); }
}

async function choosePack() {
  try {
    const file = await selectFile();
    if (!file) return;
    packFile.value = file;
    packInfo.value = null;
    packProbing.value = true;
    packInfo.value = await probeModpack(file);
  } catch (e) { toast('解析整合包失败：' + errText(e), 'error'); }
  finally { packProbing.value = false; }
}

async function startPackInstall() {
  if (!packFile.value) return;
  try { await installModpack(packFile.value); toast('已开始导入整合包，进度在右上角任务里', 'success'); packFile.value = ''; packInfo.value = null; }
  catch (e) { toast('导入失败：' + errText(e), 'error'); }
}

onMounted(() => void loadCatalog());
</script>

<template>
  <section class="pg pg--wide">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">下载新版本</h1>
      </div>
      <div class="pg-actions">
        <div class="pg-tabs">
          <button type="button" :class="{ on: tab === 'game' }" @click="tab = 'game'">下载游戏</button>
          <button type="button" :class="{ on: tab === 'modpack' }" @click="tab = 'modpack'">导入整合包</button>
        </div>
      </div>
    </header>

    <template v-if="tab === 'game'">
      <div class="dl-layout">
        <div class="pg-card dl-list-card">
          <div class="dl-toolbar">
            <label class="pg-search">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg>
              <input v-model="query" placeholder="搜索版本号，如 1.21.4" aria-label="搜索版本号" />
            </label>
            <SelectMenu v-model="filter" class="pg-select" aria-label="版本类型" :options="FILTER_OPTIONS" />
            <button type="button" class="pg-btn sm" :disabled="loading" @click="loadCatalog(true)">{{ loading ? '刷新中' : '刷新' }}</button>
          </div>
          <div v-if="error" class="dl-error">{{ error }} <button type="button" @click="loadCatalog(true)">重试</button></div>
          <div v-else-if="loading && !versions.length" class="pg-empty sm">正在获取版本列表…</div>
          <div v-else class="dl-list">
            <button v-for="v in filtered" :key="v.id" type="button" class="dl-ver" :class="{ on: selected?.id === v.id }" @click="pick(v)">
              <img class="dl-ver-ico" :src="typeIcon(v.type)" alt="" />
              <span class="dl-ver-main">
                <b class="dl-ver-id">{{ v.id }}</b>
                <span class="dl-ver-meta"><em class="dl-badge" :class="v.type">{{ typeLabel(v.type) }}</em><span>{{ fmtReleaseTime(v.releaseTime) }}</span></span>
              </span>
              <svg class="dl-ver-arrow" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 6 6 6-6 6"/></svg>
            </button>
            <div v-if="!filtered.length" class="pg-empty sm">没有匹配的版本</div>
          </div>
        </div>

        <aside class="pg-card dl-side">
          <template v-if="selected">
            <div class="dl-side-head">
              <img :src="typeIcon(selected.type)" alt="" />
              <div><b>{{ selected.id }}</b><span>{{ typeLabel(selected.type) }} · {{ fmtReleaseTime(selected.releaseTime) }}</span></div>
            </div>
            <div class="pg-field">
              <label>加载器</label>
              <div class="dl-loader-row">
                <button v-for="l in [{k:'vanilla',n:'原版'},{k:'fabric',n:'Fabric'},{k:'forge',n:'Forge'},{k:'neoforge',n:'NeoForge'},{k:'quilt',n:'Quilt'}]" :key="l.k" type="button" class="dl-chip" :class="{ on: loader === l.k }" @click="loader = l.k as any; changeLoader()">{{ l.n }}</button>
              </div>
            </div>
            <div v-if="loader !== 'vanilla'" class="pg-field">
              <label>加载器版本</label>
              <SelectMenu v-model="loaderVersion" class="pg-select" aria-label="加载器版本" :disabled="loaderLoading || !loaderVersions.length" :options="loaderVersionOptions" placeholder="读取中…" />
            </div>
            <div v-if="loader === 'fabric' && apiVersions.length" class="pg-field">
              <label>Fabric API</label>
              <SelectMenu v-model="apiVersion" class="pg-select" aria-label="Fabric API 版本" :options="apiVersionOptions" />
            </div>
            <div class="pg-field">
              <label>实例名称</label>
              <input v-model="instanceName" class="pg-input" placeholder="留空自动命名" />
            </div>
            <div v-if="progress" class="dl-progress">
              <div class="dl-progress-top"><span>{{ progress.text || progress.stage }}</span><b>{{ Math.round((progress.overall ?? progress.progress ?? 0) * 100) }}%</b></div>
              <div class="dl-bar"><i :style="{ width: `${Math.round((progress.overall ?? progress.progress ?? 0) * 100)}%` }"></i></div>
            </div>
            <button type="button" class="pg-btn primary dl-go" :disabled="installing || loaderLoading" @click="startInstall">{{ installing ? '正在下载…' : '下载并安装' }}</button>
          </template>
          <div v-else class="dl-side-empty">
            <img src="/loaders/grass.png" alt="" />
            <b>先选一个版本</b>
            <span>从左侧挑选版本，再选择原版或加载器</span>
          </div>
        </aside>
      </div>
    </template>

    <template v-else>
      <div class="pg-card dl-pack">
        <div class="dl-pack-head">
          <img :src="'/loaders/grass.png'" alt="" />
          <div><b>导入整合包</b><span>支持 .mrpack、CurseForge 整合包和整合包 zip</span></div>
        </div>
        <div class="dl-pack-drop" @click="choosePack">
          <strong>{{ packFile ? packFile.split(/[\\/]/).pop() : '选择一个整合包文件' }}</strong>
          <span>{{ packProbing ? '正在解析…' : packInfo ? `${packInfo.innerName || packInfo.fileName || '整合包'} ${packInfo.version || ''}` : '也可以直接把整合包拖进窗口' }}</span>
        </div>
        <div class="pg-actions">
          <button type="button" class="pg-btn" @click="choosePack">选择文件</button>
          <button type="button" class="pg-btn primary" :disabled="!packInfo || packProbing" @click="startPackInstall">开始导入</button>
        </div>
      </div>
    </template>
  </section>
</template>