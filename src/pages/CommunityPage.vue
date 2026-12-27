<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import { communityDownload, communityFiles, communityProject, communitySearch, errText, openUrl } from '../api';
import { cacheGet, cacheSet, cachedFetch } from '../netCache';
import SelectMenu from '../components/SelectMenu.vue';
import { selectedInstance, store, toast } from '../store';
import type { CommunityFile, CommunityKind, CommunityModProject, CommunityResult, CommunitySearchPage, CommunitySource } from '@shared/types';

const KINDS: Array<{ key: CommunityKind; label: string }> = [
  { key: 'mod', label: '模组' },
  { key: 'modpack', label: '整合包' },
  { key: 'resourcepack', label: '资源包' },
  { key: 'shader', label: '光影' },
  { key: 'datapack', label: '数据包' }
];
const SOURCE_OPTIONS = [
  { value: 'all', label: '全部来源' },
  { value: 'modrinth', label: 'Modrinth' },
  { value: 'curseforge', label: 'CurseForge' }
];
const SORT_OPTIONS = [
  { value: 'relevance', label: '相关度' },
  { value: 'downloads', label: '最多下载' },
  { value: 'newest', label: '最新发布' },
  { value: 'updated', label: '最近更新' }
];
const SEARCH_TTL = 10 * 60 * 1000;
const PROJECT_TTL = 30 * 60 * 1000;
const FILES_TTL = 8 * 60 * 1000;

const keyword = ref('');
const kind = ref<CommunityKind>('mod');
const source = ref<'all' | CommunitySource>('all');
const sort = ref<'relevance' | 'downloads' | 'newest' | 'updated'>('relevance');
const items = ref<CommunityResult[]>([]);
const total = ref(0);
const offset = ref(0);
const pageSize = 20;
const loading = ref(false);
const loadingMore = ref(false);
const error = ref('');
const moreError = ref('');
const searched = ref(false);
const sentinel = ref<HTMLElement | null>(null);
let searchSeq = 0;
let observer: IntersectionObserver | null = null;

const detailOpen = ref(false);
const detail = ref<CommunityResult | null>(null);
const project = ref<CommunityModProject | null>(null);
const files = ref<CommunityFile[]>([]);
const filesLoading = ref(false);
const filesError = ref('');
const downloading = ref<Record<string, boolean>>({});
const version = selectedInstance;
const filterVersion = ref(true);
let detailSeq = 0;

function fmtNum(n?: number) {
  if (!n) return '0';
  if (n >= 1e8) return `${(n / 1e8).toFixed(1)} 亿`;
  if (n >= 1e4) return `${(n / 1e4).toFixed(1)} 万`;
  return String(n);
}
function fmtSize(n?: number) {
  if (!n) return '—';
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}
function fmtDate(s?: string) {
  if (!s) return '';
  const d = new Date(s);
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString('zh-CN');
}

function fileFilterParams() {
  const v = version.value;
  return {
    kind: kind.value,
    ...(filterVersion.value && v?.mcVersion ? { mcVersion: v.mcVersion } : {}),
    ...(filterVersion.value && v?.loader && kind.value === 'mod' ? { loader: v.loader } : {})
  };
}

/** 后台刷新 / 自动翻页：必须带当前批次的序号，旧分类的晚到响应直接丢弃 */
async function search(append = false) {
  if (append && (loading.value || loadingMore.value)) return;
  const seq = append ? searchSeq : ++searchSeq;
  const off = append ? offset.value : 0;
  const v = version.value;
  const params = {
    keyword: keyword.value.trim(),
    kind: kind.value,
    source: source.value,
    sort: sort.value,
    offset: off,
    limit: pageSize,
    mcVersion: filterVersion.value && v?.mcVersion ? v.mcVersion : undefined,
    loader: filterVersion.value && v?.loader ? v.loader : undefined
  };
  const key = `community:search:${JSON.stringify(params)}`;

  if (append) {
    moreError.value = '';
    loadingMore.value = true;
  } else {
    loadingMore.value = false;
    error.value = '';
    moreError.value = '';
    searched.value = true;
    loading.value = true;
    const hit = cacheGet<CommunitySearchPage>(key, SEARCH_TTL);
    if (hit) {
      // 有缓存立即展示：新鲜就直接停，过期则先显示旧结果再静默刷新
      items.value = hit.value?.items || [];
      total.value = hit.value?.total ?? items.value.length;
      offset.value = items.value.length;
      if (hit.fresh) {
        loading.value = false;
        void rearmAutoLoad();
        return;
      }
    } else {
      items.value = [];
      total.value = 0;
      offset.value = 0;
    }
  }

  try {
    const r = await communitySearch(params);
    if (seq !== searchSeq) return;
    cacheSet(key, r, true);
    const list = r?.items || [];
    if (append) {
      const seen = new Set(items.value.map((it) => it.source + it.projectId));
      items.value = [...items.value, ...list.filter((it) => !seen.has(it.source + it.projectId))];
    } else {
      items.value = list;
    }
    total.value = r?.total ?? items.value.length;
    offset.value = off + list.length;
    if (r?.warnings?.length && !append && !list.length) error.value = r.warnings.join('；');
  } catch (e) {
    if (seq !== searchSeq) return;
    if (append) {
      moreError.value = errText(e);
    } else if (!items.value.length) {
      total.value = 0;
      error.value = errText(e);
    }
  } finally {
    if (seq === searchSeq) {
      loading.value = false;
      loadingMore.value = false;
      void rearmAutoLoad();
    }
  }
}

/** 切分类 / 换筛选条件：立刻清掉旧分类的结果，走新请求并展示骨架屏 */
function resetAndSearch() {
  items.value = [];
  total.value = 0;
  offset.value = 0;
  error.value = '';
  moreError.value = '';
  loadingMore.value = false;
  loading.value = true;
  searched.value = false;
  void search();
}
function pickKind(k: CommunityKind) {
  if (kind.value === k) return;
  kind.value = k;
  resetAndSearch();
}

function canLoadMore() {
  return (
    items.value.length > 0 &&
    items.value.length < total.value &&
    !loading.value &&
    !loadingMore.value &&
    !moreError.value &&
    !error.value
  );
}
async function rearmAutoLoad() {
  await nextTick();
  const el = sentinel.value;
  if (!observer || !el) return;
  observer.unobserve(el);
  observer.observe(el);
}
function retryMore() {
  moreError.value = '';
  void search(true);
}

async function openDetail(item: CommunityResult) {
  const seq = ++detailSeq;
  detail.value = item;
  project.value = null;
  files.value = [];
  filesError.value = '';
  detailOpen.value = true;
  filesLoading.value = true;
  const filter = fileFilterParams();
  const projectKey = `community:project:${item.source}:${item.projectId}`;
  const filesKey = `community:files:${item.source}:${item.projectId}:${JSON.stringify(filter)}`;
  try {
    const [proj, list] = await Promise.all([
      cachedFetch(projectKey, PROJECT_TTL, () => communityProject(item.source, item.projectId), { persist: true })
        .then((r) => r.value)
        .catch(() => null),
      cachedFetch(filesKey, FILES_TTL, () => communityFiles(item.source, item.projectId, filter), { persist: true })
        .then((r) => r.value)
    ]);
    if (seq !== detailSeq || detail.value?.projectId !== item.projectId) return;
    project.value = proj;
    files.value = list || [];
    if (!files.value.length) filesError.value = '没有匹配当前版本与加载器的文件，取消筛选后再试';
  } catch (e) {
    if (seq === detailSeq) filesError.value = errText(e);
  } finally {
    if (seq === detailSeq) filesLoading.value = false;
  }
}

async function refreshFiles() {
  if (!detail.value) return;
  await openDetail(detail.value);
}

async function download(file: CommunityFile) {
  const v = version.value;
  if (!v) { toast('先下载一个游戏版本', 'info'); store.currentView = 'game-download'; detailOpen.value = false; return; }
  const key = `${file.fileId}:${file.fileName}`;
  if (downloading.value[key]) return;
  downloading.value[key] = true;
  try {
    const sourceVal = file.source || detail.value?.source;
    const projectId = file.projectId || detail.value?.projectId;
    const payload: CommunityFile = { ...file, source: sourceVal, projectId };
    await communityDownload(payload, { versionId: v.id, kind: kind.value, folder: v.folder });
    toast(`已下载 ${file.fileName}`, 'success');
    store.fsRefreshTick++;
  } catch (e) { toast('下载失败：' + errText(e), 'error'); }
  finally { downloading.value[key] = false; }
}

function externalUrl() {
  const d = detail.value; if (!d) return '';
  return d.source === 'modrinth'
    ? `https://modrinth.com/project/${d.slug}`
    : `https://www.curseforge.com/minecraft/search?search=${encodeURIComponent(d.title)}`;
}
function openExternal() {
  const url = externalUrl();
  if (url) void openUrl(url).catch(() => undefined);
}

onMounted(() => {
  observer = new IntersectionObserver(
    (entries) => {
      if (entries.some((entry) => entry.isIntersecting) && canLoadMore()) void search(true);
    },
    { rootMargin: '320px 0px' }
  );
  void rearmAutoLoad();
  void search();
});
onBeforeUnmount(() => {
  searchSeq++;
  detailSeq++;
  observer?.disconnect();
  observer = null;
});
</script>

<template>
  <section class="pg pg--content">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">社区资源</h1>
      </div>
      <div class="pg-actions">
        <span class="pg-chip" v-if="version">当前版本：{{ version.id }}（{{ version.mcVersion }}）</span>
        <span class="pg-chip warn" v-else>还没有版本</span>
      </div>
    </header>

    <div class="pg-card cm-search-card">
      <div class="cm-search-row">
        <label class="pg-search grow">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg>
          <input v-model="keyword" placeholder="搜索模组、整合包、光影…" aria-label="搜索社区资源" @keyup.enter="resetAndSearch()" />
        </label>
        <button class="pg-btn primary" :disabled="loading" @click="resetAndSearch()">{{ loading ? '搜索中…' : '搜索' }}</button>
      </div>
      <div class="cm-filter-row">
        <div class="pg-tabs">
          <button v-for="k in KINDS" :key="k.key" type="button" :class="{ on: kind === k.key }" @click="pickKind(k.key)">{{ k.label }}</button>
        </div>
        <SelectMenu v-model="source" class="pg-select sm" aria-label="来源" :options="SOURCE_OPTIONS" @change="resetAndSearch()" />
        <SelectMenu v-model="sort" class="pg-select sm" aria-label="排序" :options="SORT_OPTIONS" @change="resetAndSearch()" />
        <label class="cm-check" v-if="version"><input type="checkbox" v-model="filterVersion" @change="resetAndSearch()" /> 只筛当前版本</label>
      </div>
    </div>

    <div v-if="error && !items.length" class="pg-empty">
      <b>搜索没成功</b><span>{{ error }}</span>
      <button class="pg-btn" @click="resetAndSearch()">重试</button>
    </div>
    <div v-else-if="loading && !items.length" class="cm-grid" aria-busy="true" aria-label="正在搜索社区资源">
      <div v-for="i in 8" :key="i" class="pg-card cm-card cm-skeleton" aria-hidden="true">
        <span class="cm-ico-ph cm-sk-block"></span>
        <span class="cm-card-main">
          <b class="cm-sk-line w70"></b>
          <small class="cm-sk-line w40"></small>
          <span class="cm-sk-line w95"></span>
          <span class="cm-sk-line w60"></span>
          <span class="cm-card-foot"><em class="cm-sk-pill"></em><em class="cm-sk-pill"></em></span>
        </span>
      </div>
    </div>
    <div v-else-if="searched && !items.length" class="pg-empty">
      <b>没有找到结果</b><span>换个关键词，或取消版本筛选</span>
    </div>
    <div v-else class="cm-grid">
      <button v-for="it in items" :key="it.source + it.projectId" class="pg-card cm-card" type="button" @click="openDetail(it)">
        <img v-if="it.iconUrl" :src="it.iconUrl" alt="" loading="lazy" />
        <span v-else class="cm-ico-ph">{{ (it.title || '?').slice(0, 1) }}</span>
        <span class="cm-card-main">
          <b>{{ it.title }}</b>
          <small>{{ it.author }} · {{ it.source === 'modrinth' ? 'Modrinth' : 'CurseForge' }}</small>
          <span class="cm-desc">{{ it.description }}</span>
          <span class="cm-card-foot">
            <em>{{ fmtNum(it.downloads) }} 下载</em>
            <em v-for="c in (it.categories || []).slice(0, 3)" :key="c">{{ c }}</em>
          </span>
        </span>
      </button>
    </div>

    <div v-if="items.length && items.length < total && !error" class="cm-more">
      <span class="cm-more-state">{{ loadingMore ? '正在加载更多…' : '继续下滑自动加载更多' }}</span>
    </div>
    <button v-if="moreError" type="button" class="pg-btn cm-more-retry" @click="retryMore">加载更多失败，点击重试</button>
    <div ref="sentinel" class="cm-sentinel" aria-hidden="true"></div>

    <Teleport to="body">
      <Transition name="drawer">
      <div v-if="detailOpen && detail" class="cm-mask" @mousedown.self="detailOpen = false">
        <aside class="cm-drawer">
          <header class="cm-drawer-head">
            <img v-if="detail.iconUrl" :src="detail.iconUrl" alt="" />
            <div class="cm-drawer-title">
              <h2>{{ detail.title }}</h2>
              <p>{{ detail.author }} · {{ detail.source === 'modrinth' ? 'Modrinth' : 'CurseForge' }} · {{ fmtNum(detail.downloads) }} 下载</p>
            </div>
            <button class="pg-btn sm" @click="detailOpen = false">关闭</button>
          </header>
          <p class="cm-drawer-desc">{{ project?.description || detail.description }}</p>
          <div class="cm-drawer-actions">
            <label class="cm-check" v-if="version"><input type="checkbox" v-model="filterVersion" @change="refreshFiles" /> 只看 {{ version.mcVersion }}{{ version.loader ? ' · ' + version.loader : '' }}</label>
            <button class="pg-btn sm" @click="openExternal">打开网页</button>
          </div>
          <div v-if="filesLoading" class="pg-empty sm">正在读取文件列表…</div>
          <div v-else-if="filesError" class="pg-empty sm"><span>{{ filesError }}</span></div>
          <div v-else class="cm-files">
            <div v-for="f in files" :key="f.fileId + f.fileName" class="cm-file">
              <div class="cm-file-main">
                <b>{{ f.fileName }}</b>
                <span>
                  <em>{{ f.version }}</em>
                  <em v-if="f.releaseType !== 'release'">{{ f.releaseType === 'beta' ? 'Beta' : 'Alpha' }}</em>
                  <span>{{ fmtSize(f.size) }}</span>
                  <template v-if="fmtDate(f.date)"><i></i><span>{{ fmtDate(f.date) }}</span></template>
                </span>
                <small v-if="f.gameVersions?.length">{{ f.gameVersions.slice(0, 6).join(', ') }}{{ f.loaders?.length ? ' · ' + f.loaders.join(', ') : '' }}</small>
              </div>
              <button class="pg-btn sm primary" :disabled="!!downloading[`${f.fileId}:${f.fileName}`]" @click="download(f)">{{ downloading[`${f.fileId}:${f.fileName}`] ? '下载中' : '安装' }}</button>
            </div>
          </div>
        </aside>
      </div>
      </Transition>
    </Teleport>
  </section>
</template>