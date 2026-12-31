<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import {
  communityDownload, communityFiles, communityMcmod, communityProject, communitySearch, communitySuggest,
  copyText, errText, getVersionCatalog, openUrl
} from '../api';
import { cacheGet, cacheSet, cachedFetch } from '../netCache';
import SelectMenu from '../components/SelectMenu.vue';
import VersionCombo, { type VersionChoice } from '../components/VersionCombo.vue';
import { selectedInstance, store, toast } from '../store';
import type {
  CommunityFile, CommunityKind, CommunityModProject, CommunityResult, CommunitySearchPage, CommunitySource,
  CommunitySuggestion, LoaderName, RemoteVersion
} from '@shared/types';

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
const LOADER_OPTIONS = [
  { value: '', label: '全部加载器' },
  { value: 'fabric', label: 'Fabric' },
  { value: 'forge', label: 'Forge' },
  { value: 'neoforge', label: 'NeoForge' },
  { value: 'quilt', label: 'Quilt' }
];
const SORT_OPTIONS = [
  { value: 'relevance', label: '相关度' },
  { value: 'downloads', label: '最多下载' },
  { value: 'newest', label: '最新发布' },
  { value: 'updated', label: '最近更新' }
];
/** 分类标签（PCL PageDownloadMod 的 27 分类表，Tag 格式 "CF categoryId/Modrinth slug"） */
const CATEGORY_OPTIONS = [
  { value: '', label: '全部分类' },
  { value: '406/worldgen', label: '世界元素' },
  { value: '407/', label: '生物群系' },
  { value: '410/', label: '维度' },
  { value: '408/', label: '矿物与资源' },
  { value: '409/', label: '天然结构' },
  { value: '412/technology', label: '科技' },
  { value: '415/', label: '管道与物流' },
  { value: '4843/', label: '自动化' },
  { value: '417/', label: '能源' },
  { value: '4558/', label: '红石' },
  { value: '436/food', label: '食物与烹饪' },
  { value: '416/', label: '农业' },
  { value: '/game-mechanics', label: '游戏机制' },
  { value: '414/transportation', label: '运输' },
  { value: '420/storage', label: '仓储' },
  { value: '419/magic', label: '魔法' },
  { value: '422/adventure', label: '冒险' },
  { value: '424/decoration', label: '装饰' },
  { value: '411/mobs', label: '生物' },
  { value: '5191/utility', label: '实用' },
  { value: '434/equipment', label: '装备与工具' },
  { value: '9026/', label: '创造模式' },
  { value: '6814/optimization', label: '性能优化' },
  { value: '423/', label: '信息显示' },
  { value: '435/social', label: '服务器' },
  { value: '421/library', label: '支持库' }
];
const SEARCH_TTL = 10 * 60 * 1000;
const PROJECT_TTL = 30 * 60 * 1000;
const FILES_TTL = 8 * 60 * 1000;

const keyword = ref('');
const kind = ref<CommunityKind>('mod');
const source = ref<'all' | CommunitySource>('all');
const sort = ref<'relevance' | 'downloads' | 'newest' | 'updated'>('relevance');
const category = ref('');
const items = ref<CommunityResult[]>([]);
const total = ref(0);
const offset = ref(0);
const pageSize = 20;
const loading = ref(false);
const loadingMore = ref(false);
const error = ref('');
const moreError = ref('');
const warnings = ref<string[]>([]);
const warningBadge = computed(() =>
  warnings.value.some((w) => w.includes('离线词典') || w.includes('百科')) ? '检索增强' : '提示'
);
const searched = ref(false);
const sentinel = ref<HTMLElement | null>(null);
let searchSeq = 0;
let observer: IntersectionObserver | null = null;

// ---------------- PCL 式筛选条件 ----------------
const version = selectedInstance;
const usesLoader = computed(() => kind.value === 'mod' || kind.value === 'modpack');
const catalog = ref<RemoteVersion[]>([]);
function instanceVersion(): string {
  return version.value?.mcVersion || '';
}
function instanceLoader(): LoaderName | '' {
  const l = version.value?.loader;
  return l === 'fabric' || l === 'forge' || l === 'neoforge' || l === 'quilt' ? l : '';
}
const mcVersion = ref(instanceVersion());
const loader = ref<LoaderName | ''>(instanceLoader());
/** 自动继承的版本/加载器筛选在用户手动改过之前，切到整合包页时让位给全量检索 */
const versionTouched = ref(false);
const loaderTouched = ref(false);

/** 版本筛选（可输入 + 下拉）：全部 / 当前实例 / 已安装 / 正式版 / 旧版本 / 快照，按 PCL 习惯把当前版本放最前 */
const VERSION_OPTIONS = computed<VersionChoice[]>(() => {
  const opts: VersionChoice[] = [{ value: '', label: '全部版本' }];
  const seen = new Set<string>();
  const push = (value: string, badge?: string, tone?: VersionChoice['tone']) => {
    const v = (value || '').trim();
    if (!v || seen.has(v)) return;
    seen.add(v);
    opts.push({ value: v, label: v, badge, tone });
  };
  const cur = version.value;
  if (cur?.mcVersion) push(cur.mcVersion, '当前实例', 'current');
  for (const it of store.installed || []) {
    if (it.mcVersion && it.mcVersion !== cur?.mcVersion) push(it.mcVersion, '已安装', 'installed');
  }
  for (const v of catalog.value) {
    if (v.type === 'release') push(v.id, '正式版', 'release');
  }
  for (const v of catalog.value) {
    if (v.type === 'old_beta' || v.type === 'old_alpha') push(v.id, '旧版本', 'old');
  }
  for (const v of catalog.value.filter((x) => x.type === 'snapshot').slice(0, 12)) {
    push(v.id, '快照', 'snapshot');
  }
  return opts;
});

async function loadCatalog() {
  const hit = cacheGet<RemoteVersion[]>('versions:catalog', 30 * 60_000);
  if (hit?.value?.length) {
    catalog.value = [...hit.value].sort((a, b) => (b.releaseTime || '').localeCompare(a.releaseTime || ''));
    if (hit.fresh) return;
  }
  try {
    const r = await getVersionCatalog();
    const list = [...(r.versions || [])].sort((a, b) => (b.releaseTime || '').localeCompare(a.releaseTime || ''));
    catalog.value = list;
    cacheSet('versions:catalog', list, true);
  } catch {
    /* 目录拿不到时仍保留当前实例/已安装版本，筛选可用 */
  }
}

// ---------------- 项目详情弹窗 ----------------
const detailOpen = ref(false);
const detail = ref<CommunityResult | null>(null);
const project = ref<CommunityModProject | null>(null);
const files = ref<CommunityFile[]>([]);
const filesLoading = ref(false);
const filesError = ref('');
const filesEmpty = ref(false);
const downloading = ref<Record<string, boolean>>({});
const detailVersion = ref('');
const detailLoader = ref<LoaderName | ''>('');
const detailCloseEl = ref<HTMLButtonElement | null>(null);
let detailReturnFocus: HTMLElement | null = null;
let projectSeq = 0;
let fileSeq = 0;

const detailAuthor = computed(() => project.value?.author || detail.value?.author || '未知作者');
const detailDesc = computed(() => project.value?.description || detail.value?.description || '这个项目还没有填写简介。');
const detailCategories = computed(() => {
  const list = project.value?.categories?.length ? project.value.categories : detail.value?.categories;
  return list || [];
});
const detailUpdated = computed(() => project.value?.updatedAt || detail.value?.updatedAt || '');
const detailDownloads = computed(() => project.value?.downloads ?? detail.value?.downloads ?? 0);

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
/** 文件名与 version 相同时不重复显示一遍（Balm / Fabric API 等常见） */
function showFileVersion(f: CommunityFile) {
  const a = (f.version || '').trim().toLowerCase();
  const b = (f.fileName || '').trim().toLowerCase();
  return !!a && a !== b;
}
function releaseLabel(rt: CommunityFile['releaseType']) {
  return rt === 'beta' ? 'Beta' : 'Alpha';
}

function fileFilterParams() {
  return {
    kind: kind.value,
    ...(detailVersion.value ? { mcVersion: detailVersion.value } : {}),
    ...(usesLoader.value && detailLoader.value ? { loader: detailLoader.value } : {})
  };
}

/** 后台刷新 / 自动翻页：必须带当前批次的序号，旧分类的晚到响应直接丢弃 */
async function search(append = false) {
  if (append && (loading.value || loadingMore.value)) return;
  const seq = append ? searchSeq : ++searchSeq;
  const off = append ? offset.value : 0;
  const params = {
    keyword: keyword.value.trim(),
    kind: kind.value,
    source: source.value,
    sort: sort.value,
    category: kind.value === 'mod' && category.value ? category.value : undefined,
    offset: off,
    limit: pageSize,
    mcVersion: mcVersion.value || undefined,
    loader: usesLoader.value && loader.value ? loader.value : undefined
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
      warnings.value = hit.value?.warnings || [];
      if (hit.fresh) {
        loading.value = false;
        void rearmAutoLoad();
        return;
      }
    } else {
      items.value = [];
      total.value = 0;
      offset.value = 0;
      warnings.value = [];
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
    const nextWarnings = r?.warnings || [];
    warnings.value = append ? [...new Set([...warnings.value, ...nextWarnings])] : nextWarnings;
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
  warnings.value = [];
  loadingMore.value = false;
  loading.value = true;
  searched.value = false;
  void search();
}
function pickKind(k: CommunityKind) {
  if (kind.value === k) return;
  kind.value = k;
  closeSuggest();
  clearSearchTimers();
  if (k !== 'mod') category.value = '';
  if (k === 'modpack') {
    if (!versionTouched.value) mcVersion.value = '';
    if (!loaderTouched.value) loader.value = '';
  } else if (usesLoader.value) {
    if (!versionTouched.value) mcVersion.value = instanceVersion();
    if (!loaderTouched.value) loader.value = instanceLoader();
  } else if (!loader.value) {
    loader.value = '';
  }
  resetAndSearch();
}
function onVersionChange() {
  versionTouched.value = true;
  resetAndSearch();
}
function onLoaderChange() {
  loaderTouched.value = true;
  resetAndSearch();
}
/** PCL「重置条件」：清空名称/来源/排序/分类；模组回到当前实例版本与加载器，整合包不限版本与加载器 */
function resetFilters() {
  keyword.value = '';
  source.value = 'all';
  sort.value = 'relevance';
  category.value = '';
  versionTouched.value = false;
  loaderTouched.value = false;
  if (kind.value === 'modpack') {
    mcVersion.value = '';
    loader.value = '';
  } else {
    mcVersion.value = instanceVersion();
    loader.value = usesLoader.value ? instanceLoader() : '';
  }
  closeSuggest();
  clearSearchTimers();
  resetAndSearch();
}
/** 空态快捷：不限版本/加载器再搜一次（清理可见筛选，不让用户手动逐个清） */
function relaxFiltersAndSearch() {
  mcVersion.value = '';
  loader.value = '';
  versionTouched.value = true;
  loaderTouched.value = true;
  resetAndSearch();
}

// ---------------- 检索增强：离线百科词典联想 + 中文输入即搜（纯本地，零网络） ----------------
const suggestions = ref<CommunitySuggestion[]>([]);
const suggestOpen = ref(false);
const suggestActive = ref(-1);
const composing = ref(false);
let suggestTimer: ReturnType<typeof setTimeout> | undefined;
let liveTimer: ReturnType<typeof setTimeout> | undefined;
let suggestSeq = 0;

function closeSuggest() {
  suggestOpen.value = false;
  suggestActive.value = -1;
}
function clearSearchTimers() {
  if (suggestTimer) { clearTimeout(suggestTimer); suggestTimer = undefined; }
  if (liveTimer) { clearTimeout(liveTimer); liveTimer = undefined; }
}
function onKeywordInput() {
  if (composing.value) return;
  closeSuggest();
  clearSearchTimers();
  const kw = keyword.value.trim();
  const dictKind = kind.value === 'mod' || kind.value === 'modpack' ? kind.value : null;
  if (!kw) {
    suggestSeq++;
    suggestions.value = [];
    return;
  }
  if (dictKind) {
    const seq = ++suggestSeq;
    suggestTimer = setTimeout(async () => {
      try {
        const r = await communitySuggest(kw, dictKind);
        if (seq !== suggestSeq) return;
        suggestions.value = r?.suggestions || [];
        suggestOpen.value = suggestions.value.length > 0;
        suggestActive.value = -1;
      } catch {
        if (seq === suggestSeq) {
          suggestions.value = [];
          closeSuggest();
        }
      }
    }, 180);
  } else {
    suggestSeq++;
    suggestions.value = [];
  }
  // 输入即搜：中文关键词停顿 420ms 后自动搜索；英文仍走回车，避免打爆远端配额。
  // 即使上一次查询还在加载也要发起——searchSeq 会让旧响应自动作废，不能因为 loading 而吞掉用户这次输入。
  if (/[\u3400-\u4dbf\u4e00-\u9fff]/u.test(kw)) {
    liveTimer = setTimeout(() => {
      resetAndSearch();
    }, 420);
  }
}
function onCompositionStart() {
  composing.value = true;
}
function onCompositionEnd() {
  composing.value = false;
  onKeywordInput();
}
function pickSuggestion(s: CommunitySuggestion) {
  keyword.value = s.label || s.sublabel;
  clearSearchTimers();
  suggestSeq++;
  suggestions.value = [];
  closeSuggest();
  resetAndSearch();
}
function runSearch() {
  clearSearchTimers();
  suggestSeq++;
  suggestions.value = [];
  closeSuggest();
  resetAndSearch();
}
function onKeywordKeydown(e: KeyboardEvent) {
  if (e.isComposing) return;
  const open = suggestOpen.value && suggestions.value.length > 0;
  if (open) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      suggestActive.value = (suggestActive.value + 1) % suggestions.value.length;
      return;
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      suggestActive.value = (suggestActive.value - 1 + suggestions.value.length) % suggestions.value.length;
      return;
    }
    if (e.key === 'Escape') {
      e.preventDefault();
      closeSuggest();
      return;
    }
    if (e.key === 'Enter' && suggestActive.value >= 0 && suggestions.value[suggestActive.value]) {
      e.preventDefault();
      pickSuggestion(suggestions.value[suggestActive.value]);
      return;
    }
  }
  if (e.key === 'Enter') {
    e.preventDefault();
    runSearch();
  } else if (e.key === 'Escape') {
    closeSuggest();
  }
}
function onKeywordBlur() {
  closeSuggest();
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

async function refreshFiles() {
  const item = detail.value;
  if (!item) return;
  const seq = ++fileSeq;
  files.value = [];
  filesError.value = '';
  filesEmpty.value = false;
  filesLoading.value = true;
  const filter = fileFilterParams();
  const filesKey = `community:files:${item.source}:${item.projectId}:${JSON.stringify(filter)}`;
  try {
    const list = await cachedFetch(filesKey, FILES_TTL, () => communityFiles(item.source, item.projectId, filter), { persist: true })
      .then((r) => r.value);
    if (seq !== fileSeq || detail.value?.projectId !== item.projectId) return;
    files.value = list || [];
    if (!files.value.length) {
      filesEmpty.value = true;
      filesError.value = '没有匹配当前版本与加载器的文件，清除筛选后再试';
    }
  } catch (e) {
    if (seq !== fileSeq || detail.value?.projectId !== item.projectId) return;
    filesError.value = errText(e);
  } finally {
    if (seq === fileSeq && detail.value?.projectId === item.projectId) filesLoading.value = false;
  }
}

function clearDetailFilters() {
  detailVersion.value = '';
  detailLoader.value = '';
  void refreshFiles();
}

async function openDetail(item: CommunityResult, event?: MouseEvent) {
  detailReturnFocus = (event?.currentTarget as HTMLElement | null) || null;
  const pseq = ++projectSeq;
  detail.value = item;
  project.value = null;
  detailVersion.value = mcVersion.value;
  detailLoader.value = usesLoader.value ? loader.value : '';
  detailOpen.value = true;
  void nextTick(() => detailCloseEl.value?.focus({ preventScroll: true }));
  const projectKey = `community:project:${item.source}:${item.projectId}`;
  cachedFetch(projectKey, PROJECT_TTL, () => communityProject(item.source, item.projectId), { persist: true })
    .then((r) => {
      if (pseq === projectSeq && detail.value?.projectId === item.projectId) project.value = r.value;
    })
    .catch(() => null);
  await refreshFiles();
}

function closeDetail() {
  if (!detailOpen.value) return;
  detailOpen.value = false;
  fileSeq++;
  projectSeq++;
  const target = detailReturnFocus;
  detailReturnFocus = null;
  void nextTick(() => target?.focus?.({ preventScroll: true }));
}

async function download(file: CommunityFile) {
  const v = version.value;
  if (!v) { toast('先下载一个游戏版本', 'info'); store.currentView = 'game-download'; closeDetail(); return; }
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
  if (project.value?.webpage) return project.value.webpage;
  return d.source === 'modrinth'
    ? `https://modrinth.com/project/${d.slug || d.projectId}`
    : `https://www.curseforge.com/minecraft/search?search=${encodeURIComponent(d.title)}`;
}
function openExternal() {
  const url = externalUrl();
  if (url) void openUrl(url).catch(() => undefined);
}
const mcmodBusy = ref(false);
async function openMcmod() {
  const d = detail.value;
  if (!d || mcmodBusy.value) return;
  if (d.mcmodId) {
    void openUrl(`https://www.mcmod.cn/class/${d.mcmodId}.html`).catch(() => undefined);
    return;
  }
  const kw = (d.originalTitle || d.title || '').trim();
  if (!kw) return;
  const searchUrl = `https://search.mcmod.cn/s?key=${encodeURIComponent(kw)}`;
  mcmodBusy.value = true;
  try {
    const r = await communityMcmod(kw);
    const hits = r?.hits || [];
    const want = kw.toLowerCase();
    const hit =
      hits.find((h) => (h.en || '').trim().toLowerCase() === want) ||
      hits.find((h) => (h.zh || '').trim().toLowerCase() === want) ||
      hits[0];
    if (hit?.url) {
      await openUrl(hit.url);
      return;
    }
  } catch {
    // 百科实时查询失败：回退到搜索页
  } finally {
    mcmodBusy.value = false;
  }
  void openUrl(searchUrl).catch(() => undefined);
}
async function copyName() {
  const ok = await copyText(detail.value?.title || '').catch(() => false);
  toast(ok ? '已复制项目名称' : '复制失败，请手动选择文字复制', ok ? 'success' : 'error');
}

function onDetailKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && detailOpen.value) closeDetail();
}

onMounted(() => {
  observer = new IntersectionObserver(
    (entries) => {
      if (entries.some((entry) => entry.isIntersecting) && canLoadMore()) void search(true);
    },
    { rootMargin: '320px 0px' }
  );
  void rearmAutoLoad();
  void loadCatalog();
  void search();
  window.addEventListener('keydown', onDetailKeydown);
});
onBeforeUnmount(() => {
  searchSeq++;
  projectSeq++;
  fileSeq++;
  suggestSeq++;
  clearSearchTimers();
  observer?.disconnect();
  observer = null;
  window.removeEventListener('keydown', onDetailKeydown);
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
      <div class="cm-filter-grid">
        <div class="cm-field cm-field-keyword">
          <span>名称</span>
          <div class="pg-search">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg>
            <input
              v-model="keyword"
              placeholder="输入中文名、别名或英文名（支持模糊联想）…"
              aria-label="搜索社区资源"
              role="combobox"
              aria-autocomplete="list"
              :aria-expanded="suggestOpen && suggestions.length > 0"
              aria-controls="cm-suggest-list"
              autocomplete="off"
              spellcheck="false"
              @input="onKeywordInput"
              @keydown="onKeywordKeydown"
              @blur="onKeywordBlur"
              @compositionstart="onCompositionStart"
              @compositionend="onCompositionEnd"
            />
          </div>
          <Transition name="cm-suggest">
            <div
              v-if="suggestOpen && suggestions.length"
              id="cm-suggest-list"
              class="cm-suggest"
              role="listbox"
              aria-label="搜索联想"
            >
              <button
                v-for="(s, i) in suggestions"
                :key="`${s.label}|${s.sublabel}|${i}`"
                type="button"
                class="cm-suggest-item"
                :class="{ active: i === suggestActive }"
                role="option"
                :aria-selected="i === suggestActive"
                @mousedown.prevent="pickSuggestion(s)"
                @mouseenter="suggestActive = i"
              >
                <span class="cm-suggest-mark" aria-hidden="true">
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 5.5A2.5 2.5 0 0 1 6.5 3H20v15H6.5A2.5 2.5 0 0 0 4 20.5Z"/><path d="M4 20.5A2.5 2.5 0 0 0 6.5 23H20v-5"/></svg>
                </span>
                <span class="cm-suggest-text">
                  <b>{{ s.label }}</b>
                  <small v-if="s.sublabel">{{ s.sublabel }}</small>
                </span>
                <span v-if="s.mcmodId" class="cm-suggest-tag">百科</span>
              </button>
            </div>
          </Transition>
        </div>
        <div class="cm-field">
          <span>来源</span>
          <SelectMenu v-model="source" class="pg-select sm" aria-label="来源" :options="SOURCE_OPTIONS" @change="resetAndSearch()" />
        </div>
        <div class="cm-field">
          <span>版本</span>
          <VersionCombo
            v-model="mcVersion" small aria-label="筛选 Minecraft 版本"
            :options="VERSION_OPTIONS" placeholder="全部版本（输入可筛选）"
            @change="onVersionChange()"
          />
        </div>
        <div v-if="usesLoader" class="cm-field">
          <span>加载器</span>
          <SelectMenu v-model="loader" class="pg-select sm" aria-label="筛选加载器" :options="LOADER_OPTIONS" @change="onLoaderChange()" />
        </div>
        <div v-if="kind === 'mod'" class="cm-field cm-field-cat">
          <span>分类</span>
          <SelectMenu v-model="category" class="pg-select sm" aria-label="分类" :options="CATEGORY_OPTIONS" @change="resetAndSearch()" />
        </div>
        <div class="cm-field cm-field-sort">
          <span>排序</span>
          <SelectMenu v-model="sort" class="pg-select sm" aria-label="排序" :options="SORT_OPTIONS" @change="resetAndSearch()" />
        </div>
      </div>
      <div class="cm-filter-row">
        <div class="pg-tabs">
          <button v-for="k in KINDS" :key="k.key" type="button" :class="{ on: kind === k.key }" @click="pickKind(k.key)">{{ k.label }}</button>
        </div>
        <div class="cm-filter-actions">
          <button type="button" class="pg-btn sm" @click="resetFilters()">重置条件</button>
          <button type="button" class="pg-btn sm primary" :disabled="loading" @click="runSearch()">{{ loading ? '搜索中…' : '搜索' }}</button>
        </div>
      </div>
    </div>

    <div v-if="warnings.length && !(error && !items.length)" class="cm-search-hints" role="status">
      <span class="cm-search-hints-badge">{{ warningBadge }}</span>
      <div class="cm-search-hints-lines">
        <p v-for="(w, i) in warnings.slice(0, 3)" :key="i">{{ w }}</p>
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
      <b>没有找到结果</b><span>换个关键词，放宽版本 / 加载器筛选，或点「重置条件」</span>
      <div v-if="mcVersion || loader" class="cm-empty-actions">
        <button type="button" class="pg-btn sm" @click="relaxFiltersAndSearch()">不限版本与加载器重搜</button>
      </div>
    </div>
    <div v-else class="cm-grid">
      <button v-for="it in items" :key="it.source + it.projectId" class="pg-card cm-card" type="button" @click="openDetail(it, $event)">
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
      <Transition name="cm-modal">
        <div v-if="detailOpen && detail" class="cm-detail-mask" @mousedown.self="closeDetail">
          <section class="cm-detail" role="dialog" aria-modal="true" :aria-label="`${detail.title} 详情`">
            <header class="cm-detail-head">
              <img v-if="detail.iconUrl" class="cm-detail-icon" :src="detail.iconUrl" alt="" />
              <span v-else class="cm-detail-icon cm-ico-ph">{{ (detail.title || '?').slice(0, 1) }}</span>
              <div class="cm-detail-title">
                <h2>{{ detail.title }}</h2>
                <p>
                  <span>{{ detailAuthor }}</span><i></i>
                  <span>{{ detail.source === 'modrinth' ? 'Modrinth' : 'CurseForge' }}</span><i></i>
                  <span>{{ fmtNum(detailDownloads) }} 下载</span>
                  <template v-if="detailUpdated"><i></i><span>更新于 {{ fmtDate(detailUpdated) }}</span></template>
                </p>
              </div>
              <button
                ref="detailCloseEl" type="button" class="cm-detail-close" aria-label="关闭详情" title="关闭 (Esc)"
                @click="closeDetail"
              >
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg>
              </button>
            </header>

            <div class="cm-detail-scroll">
              <section class="cm-detail-info">
                <p>{{ detailDesc }}</p>
                <div v-if="detailCategories.length" class="cm-detail-tags">
                  <em v-for="c in detailCategories.slice(0, 8)" :key="c">{{ c }}</em>
                </div>
                <div class="cm-detail-actions">
                  <button type="button" class="pg-btn sm primary" @click="openExternal">
                    打开项目页
                    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 4h6v6M20 4 11 13M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/></svg>
                  </button>
                  <button type="button" class="pg-btn sm" :disabled="mcmodBusy" @click="openMcmod">{{ mcmodBusy ? '查询百科中…' : '转到 MC 百科' }}</button>
                  <button type="button" class="pg-btn sm" @click="copyName">复制名称</button>
                </div>
              </section>

              <section class="cm-detail-files-wrap">
                <div class="cm-detail-files-head">
                  <div class="cm-detail-files-title">
                    <h3>文件列表</h3>
                    <p>
                      {{ detailVersion || '全部版本' }}<template v-if="usesLoader && detailLoader"> · {{ detailLoader }}</template>
                      · {{ filesLoading ? '读取中…' : `${files.length} 个文件` }}
                    </p>
                  </div>
                  <div class="cm-detail-filters">
                    <VersionCombo
                      v-model="detailVersion" small aria-label="文件列表筛选 Minecraft 版本"
                      :options="VERSION_OPTIONS" :disabled="filesLoading" placeholder="全部版本（输入可筛选）"
                      @change="refreshFiles"
                    />
                    <SelectMenu
                      v-if="usesLoader" v-model="detailLoader" class="pg-select sm" aria-label="文件列表筛选加载器"
                      :options="LOADER_OPTIONS" :disabled="filesLoading" @change="refreshFiles"
                    />
                  </div>
                </div>

                <div v-if="filesLoading" class="cm-files" aria-busy="true" aria-label="正在读取文件列表">
                  <div v-for="i in 4" :key="i" class="cm-file cm-file-sk" aria-hidden="true">
                    <span class="cm-file-badge cm-sk-block"></span>
                    <div class="cm-file-main">
                      <b class="cm-sk-line w60"></b>
                      <span class="cm-sk-line w40"></span>
                      <span class="cm-sk-line w30"></span>
                    </div>
                    <span class="cm-sk-pill cm-sk-pill-btn"></span>
                  </div>
                </div>
                <div v-else-if="filesError && !filesEmpty" class="cm-detail-empty">
                  <b>文件列表没读出来</b>
                  <span>{{ filesError }}</span>
                  <div class="cm-detail-empty-actions">
                    <button type="button" class="pg-btn sm primary" @click="refreshFiles()">重试</button>
                    <button v-if="detailVersion || detailLoader" type="button" class="pg-btn sm" @click="clearDetailFilters()">清除筛选</button>
                  </div>
                </div>
                <div v-else-if="filesEmpty" class="cm-detail-empty">
                  <b>没有匹配的文件</b>
                  <span>{{ filesError || '当前筛选条件下没有可下载文件。' }}</span>
                  <div class="cm-detail-empty-actions">
                    <button type="button" class="pg-btn sm primary" @click="clearDetailFilters()">清除筛选</button>
                  </div>
                </div>
                <div v-else class="cm-files">
                  <article v-for="f in files" :key="f.fileId + f.fileName" class="cm-file">
                    <span class="cm-file-badge" aria-hidden="true">
                      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M7 3h7l4 4v14H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z"/><path d="M14 3v4h4M9 12h6M9 16h4"/></svg>
                    </span>
                    <div class="cm-file-main">
                      <b :title="f.fileName">{{ f.fileName }}</b>
                      <div class="cm-file-tags">
                        <span v-for="gv in (f.gameVersions || []).slice(0, 4)" :key="gv" class="cm-tag ver">{{ gv }}</span>
                        <span v-if="f.loaders?.length" class="cm-tag loader">{{ f.loaders.join(' / ') }}</span>
                        <span v-if="f.releaseType !== 'release'" class="cm-tag rel" :class="f.releaseType">{{ releaseLabel(f.releaseType) }}</span>
                        <span v-if="showFileVersion(f)" class="cm-tag" :title="f.version">{{ f.version }}</span>
                      </div>
                      <div class="cm-file-meta">
                        <span>{{ fmtSize(f.size) }}</span>
                        <i></i>
                        <span>{{ fmtDate(f.date) || '日期未知' }}</span>
                        <template v-if="(f.gameVersions?.length || 0) > 4"><i></i><span>等 {{ f.gameVersions!.length }} 个版本</span></template>
                      </div>
                    </div>
                    <button
                      type="button" class="pg-btn sm primary cm-install-btn"
                      :disabled="!!downloading[`${f.fileId}:${f.fileName}`]"
                      @click="download(f)"
                    >{{ downloading[`${f.fileId}:${f.fileName}`] ? '下载中' : '安装' }}</button>
                  </article>
                </div>
              </section>
            </div>
          </section>
        </div>
      </Transition>
    </Teleport>
  </section>
</template>