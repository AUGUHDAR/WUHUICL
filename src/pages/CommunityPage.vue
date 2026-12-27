<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { communityDownload, communityFiles, communityProject, communitySearch, errText, openUrl } from '../api';
import { selectedInstance, store, toast } from '../store';
import type { CommunityFile, CommunityKind, CommunityModProject, CommunityResult, CommunitySource } from '@shared/types';

const KINDS: Array<{ key: CommunityKind; label: string }> = [
  { key: 'mod', label: '模组' },
  { key: 'modpack', label: '整合包' },
  { key: 'resourcepack', label: '资源包' },
  { key: 'shader', label: '光影' },
  { key: 'datapack', label: '数据包' }
];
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
const searched = ref(false);

const detailOpen = ref(false);
const detail = ref<CommunityResult | null>(null);
const project = ref<CommunityModProject | null>(null);
const files = ref<CommunityFile[]>([]);
const filesLoading = ref(false);
const filesError = ref('');
const downloading = ref<Record<string, boolean>>({});
const version = computed(() => selectedInstance.value || null);
const filterVersion = ref(true);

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

async function search(append = false) {
  if (loading.value || loadingMore.value) return;
  const off = append ? offset.value : 0;
  if (append) loadingMore.value = true; else { loading.value = true; searched.value = true; error.value = ''; }
  try {
    const r = await communitySearch({
      keyword: keyword.value.trim(), kind: kind.value, source: source.value,
      sort: sort.value, offset: off, limit: pageSize,
      mcVersion: filterVersion.value && version.value?.mcVersion ? version.value.mcVersion : undefined,
      loader: filterVersion.value && version.value?.loader ? version.value.loader : undefined
    });
    const list = r?.items || [];
    items.value = append ? [...items.value, ...list] : list;
    total.value = r?.total ?? items.value.length;
    offset.value = off + list.length;
    if (r?.warnings?.length && !append && !list.length) error.value = r.warnings.join('；');
  } catch (e) { if (!append) { items.value = []; total.value = 0; } error.value = errText(e); }
  finally { loading.value = false; loadingMore.value = false; }
}

function pickKind(k: CommunityKind) { if (kind.value !== k) { kind.value = k; void search(); } }

async function openDetail(item: CommunityResult) {
  detail.value = item; project.value = null; files.value = []; filesError.value = '';
  detailOpen.value = true;
  filesLoading.value = true;
  try {
    const [proj, list] = await Promise.all([
      communityProject(item.source, item.projectId).catch(() => null),
      communityFiles(item.source, item.projectId, {
        kind: kind.value,
        ...(filterVersion.value && version.value?.mcVersion ? { mcVersion: version.value.mcVersion } : {}),
        ...(filterVersion.value && version.value?.loader && kind.value === 'mod' ? { loader: version.value.loader } : {})
      })
    ]);
    if (detail.value?.projectId !== item.projectId) return;
    project.value = proj;
    files.value = list || [];
    if (!files.value.length) filesError.value = '没有匹配当前版本与加载器的文件，取消筛选后再试';
  } catch (e) { filesError.value = errText(e); }
  finally { filesLoading.value = false; }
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

onMounted(() => void search());
</script>

<template>
  <section class="pg">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">社区资源</h1>
        <p class="pg-sub">搜索 Modrinth 与 CurseForge，直接装进当前版本</p>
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
          <input v-model="keyword" placeholder="搜索模组、整合包、光影…" aria-label="搜索社区资源" @keyup.enter="search()" />
        </label>
        <button class="pg-btn primary" :disabled="loading" @click="search()">{{ loading ? '搜索中…' : '搜索' }}</button>
      </div>
      <div class="cm-filter-row">
        <div class="pg-tabs">
          <button v-for="k in KINDS" :key="k.key" type="button" :class="{ on: kind === k.key }" @click="pickKind(k.key)">{{ k.label }}</button>
        </div>
        <select v-model="source" class="pg-select sm" aria-label="来源" @change="search()">
          <option value="all">全部来源</option><option value="modrinth">Modrinth</option><option value="curseforge">CurseForge</option>
        </select>
        <select v-model="sort" class="pg-select sm" aria-label="排序" @change="search()">
          <option value="relevance">相关度</option><option value="downloads">最多下载</option><option value="newest">最新发布</option><option value="updated">最近更新</option>
        </select>
        <label class="cm-check" v-if="version"><input type="checkbox" v-model="filterVersion" @change="search()" /> 只筛当前版本</label>
      </div>
    </div>

    <div v-if="error && !items.length" class="pg-empty">
      <b>搜索没成功</b><span>{{ error }}</span>
      <button class="pg-btn" @click="search()">重试</button>
    </div>
    <div v-else-if="loading && !items.length" class="pg-empty sm">正在搜索…</div>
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

    <div v-if="items.length && items.length < total" class="cm-more">
      <button class="pg-btn" :disabled="loadingMore" @click="search(true)">{{ loadingMore ? '加载中…' : `加载更多（还有 ${total - items.length} 项）` }}</button>
    </div>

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