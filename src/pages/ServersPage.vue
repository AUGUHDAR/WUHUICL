<script setup lang="ts">
import { uiConfirm, uiPrompt } from '../uiDialog';
import { computed, onMounted, ref } from 'vue';
import {
  addServer, bindServer, editServer, errText, favoriteServer, listServers, pingServer,
  prepareServerLaunch, removeServer, syncServersFromDat
} from '../api';
import { launchInstance } from '../launchActions';
import { launchStateForInstance } from '@shared/launchTracking';
import { activeInstalled, store, toast, versionIconUrl } from '../store';
import { loaderLabelOf } from '../modernUi';
import SelectMenu from '../components/SelectMenu.vue';
import type { InstalledVersion, ServerEntry, ServerPingResult } from '@shared/types';

const servers = ref<ServerEntry[]>([]);
const loading = ref(false);
const error = ref('');
const name = ref('');
const address = ref('');
const adding = ref(false);
const query = ref('');
const pings = ref<Record<string, ServerPingResult>>({});
const pingCache = new Map<string, ServerPingResult>();
const pinging = ref<Record<string, boolean>>({});
const launching = ref('');
const editingId = ref('');
const editName = ref('');
const editAddress = ref('');
const selectedVersionId = ref('');
const versionOptions = computed(() =>
  activeInstalled.value.map((v) => ({ value: v.id, label: v.id }))
);

const version = computed(() => activeInstalled.value.find((v) => v.id === selectedVersionId.value) || activeInstalled.value[0] || null);
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  const list = servers.value.filter((s) => !q || `${s.name} ${s.address} ${s.versionId || ''}`.toLowerCase().includes(q));
  return [...list].sort((a, b) => Number(!!b.favorite) - Number(!!a.favorite));
});

async function load() {
  loading.value = true; error.value = '';
  try {
    servers.value = (await listServers()) || [];
    const cached: Record<string, ServerPingResult> = {};
    for (const s of servers.value) {
      const hit = pingCache.get(`${s.address}|${s.versionId || ''}`);
      if (hit) cached[s.id] = hit;
    }
    pings.value = cached;
    if (!selectedVersionId.value) selectedVersionId.value = version.value?.id || '';
    void autoPing();
  } catch (e) { error.value = errText(e); }
  finally { loading.value = false; }
}

/** 进页面就后台预取所有服务器状态与 favicon，不再等玩家手动点「测速」。 */
async function autoPing() {
  const list = [...servers.value];
  let cursor = 0;
  const worker = async () => {
    while (cursor < list.length) {
      const s = list[cursor++];
      if (!s || pinging.value[s.id]) continue;
      pinging.value[s.id] = true;
      try {
        const result = await pingServer(s.address);
        pingCache.set(`${s.address}|${s.versionId || ''}`, result);
        pings.value = { ...pings.value, [s.id]: result };
      } catch { /* 单个服务器离线不弹错 */ }
      finally { pinging.value[s.id] = false; }
    }
  };
  await Promise.all(Array.from({ length: Math.min(4, list.length) }, worker));
}

async function add() {
  if (!name.value.trim() || !address.value.trim()) { toast('填写名称和地址', 'info'); return; }
  adding.value = true;
  try {
    servers.value = await addServer(name.value.trim(), address.value.trim());
    name.value = ''; address.value = ''; toast('服务器已添加', 'success');
    void autoPing();
  } catch (e) { toast('添加失败：' + errText(e), 'error'); }
  finally { adding.value = false; }
}

function startEdit(s: ServerEntry) { editingId.value = s.id; editName.value = s.name; editAddress.value = s.address; }
async function saveEdit(s: ServerEntry) {
  if (!editName.value.trim() || !editAddress.value.trim()) return;
  try {
    servers.value = await editServer(s.id, editName.value.trim(), editAddress.value.trim());
    editingId.value = ''; toast('已保存', 'success');
  } catch (e) { toast('保存失败：' + errText(e), 'error'); }
}
async function remove(s: ServerEntry) {
  if (!(await uiConfirm({ title: `删除服务器「${s.name}」？`, message: '只会删除启动器里保存的这条服务器记录。', confirmText: '删除', danger: true }))) return;
  try { servers.value = await removeServer(s.id); } catch (e) { toast('删除失败：' + errText(e), 'error'); }
}
async function toggleFav(s: ServerEntry) {
  try { servers.value = await favoriteServer(s.id, !s.favorite); } catch (e) { toast(errText(e), 'error'); }
}
async function ping(s: ServerEntry) {
  if (pinging.value[s.id]) return;
  pinging.value[s.id] = true;
  try {
    const result = await pingServer(s.address);
    pingCache.set(`${s.address}|${s.versionId || ''}`, result);
    pings.value = { ...pings.value, [s.id]: result };
  }
  catch (e) { toast('测速失败：' + errText(e), 'error'); }
  finally { pinging.value[s.id] = false; }
}
async function bind(s: ServerEntry) {
  const v = version.value;
  if (!v) { toast('先下载一个游戏版本', 'info'); return; }
  try { servers.value = await bindServer(s.id, v.id, v.folder); toast(`已绑定到 ${v.id}`, 'success'); }
  catch (e) { toast('绑定失败：' + errText(e), 'error'); }
}
async function syncDat() {
  const v = version.value;
  try {
    const r = await syncServersFromDat(v?.id, v?.folder);
    servers.value = r.list;
    toast(`已从 servers.dat 同步：新增 ${r.added}，更新 ${r.updated}`, 'success');
  } catch (e) { toast('同步失败：' + errText(e), 'error'); }
}
function targetFor(s: ServerEntry) {
  const v = activeInstalled.value.find((x) => x.id === s.versionId && (!s.folder || x.folder === s.folder)) || version.value;
  return v ? { v, folder: s.folder || v.folder || '' } : null;
}
function stateForServer(s: ServerEntry) {
  const target = targetFor(s);
  return target ? launchStateForInstance(store.launchStates, target.v.id, target.folder) : null;
}
function joinLabel(s: ServerEntry) {
  if (launching.value === s.id) return '启动中';
  const st = stateForServer(s);
  if (st?.status === 'running') return '运行中';
  if (st?.status === 'waiting-window') return '等待窗口';
  if (st?.status === 'launching') return store.progress?.stage === 'repair' ? '补全中' : '启动中';
  return '进入';
}
function joinDisabled(s: ServerEntry) {
  if (launching.value === s.id) return true;
  const st = stateForServer(s)?.status;
  return st === 'launching' || st === 'waiting-window';
}
async function join(s: ServerEntry) {
  if (launching.value === s.id) return;
  if (stateForServer(s)?.status === 'running') { toast('这个版本已经在运行了，可切换另一个版本多开', 'info'); return; }
  if (joinDisabled(s)) return;
  const target = targetFor(s);
  if (!store.selectedAccount) { toast('先选择账号', 'error'); store.currentView = 'accounts'; return; }
  if (!target) { toast('先下载一个游戏版本', 'info'); store.currentView = 'game-download'; return; }
  const { v, folder: boundFolder } = target;
  launching.value = s.id;
  try {
    const prep = await prepareServerLaunch(s.id, v.id, v.folder);
    const folder = prep.folder || boundFolder || '';
    await launchInstance({
      id: prep.versionId || v.id,
      folder,
      serverAddress: prep.directJoin ? prep.address : undefined,
      switchSelection: true
    });
  } catch (e) { toast('启动失败：' + errText(e), 'error'); }
  finally { launching.value = ''; }
}
function versionName(s: ServerEntry) {
  const v = activeInstalled.value.find((x) => x.id === s.versionId);
  return v ? v.id : s.versionId || '';
}

onMounted(() => void load());
</script>

<template>
  <section class="pg pg--wide">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">服务器</h1>
        <p class="pg-sub">{{ servers.length }} 个服务器</p>
      </div>
      <div class="pg-actions">
        <SelectMenu v-if="activeInstalled.length" v-model="selectedVersionId" class="pg-select" aria-label="默认启动版本" :options="versionOptions" />
        <button class="pg-btn" @click="syncDat">同步 servers.dat</button>
      </div>
    </header>

    <div class="pg-card sv-add">
      <input v-model="name" class="pg-input" placeholder="服务器名称" maxlength="40" @keyup.enter="add" />
      <input v-model="address" class="pg-input grow" placeholder="地址，如 play.example.com 或 1.2.3.4:25565" @keyup.enter="add" />
      <button class="pg-btn primary" :disabled="adding" @click="add">{{ adding ? '添加中…' : '添加服务器' }}</button>
    </div>

    <div class="pg-card sv-card">
      <div class="res-toolbar">
        <label class="pg-search">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg>
          <input v-model="query" placeholder="搜索服务器" aria-label="搜索服务器" />
        </label>
      </div>
      <div v-if="error" class="dl-error">{{ error }} <button type="button" @click="load">重试</button></div>
      <div v-else-if="loading && !servers.length" class="pg-empty sm">读取服务器列表…</div>
      <div v-else-if="!filtered.length" class="pg-empty sm"><b>{{ query ? '没有匹配的服务器' : '还没有服务器' }}</b><span>{{ query ? '换个关键词' : '在上方输入名称和地址添加一个' }}</span></div>
      <div v-else class="sv-list">
        <div v-for="s in filtered" :key="s.id" class="sv-row">
          <button class="sv-fav" :class="{ on: s.favorite }" :title="s.favorite ? '取消收藏' : '收藏'" @click="toggleFav(s)">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="m12 3 2.8 5.7 6.2.9-4.5 4.4 1 6.2-5.5-2.9-5.5 2.9 1-6.2L3 9.6l6.2-.9Z"/></svg>
          </button>
          <img v-if="pings[s.id]?.favicon" class="sv-ico" :src="pings[s.id]!.favicon" alt="" />
          <span v-else class="sv-ico ph" :class="{ loading: !!pinging[s.id] }">
            <svg v-if="pinging[s.id] && !pings[s.id]" class="sv-ico-spin" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M12 3a9 9 0 1 0 9 9" /></svg>
            <template v-else>{{ s.name.slice(0, 1).toUpperCase() }}</template>
          </span>
          <div class="sv-main">
            <template v-if="editingId === s.id">
              <div class="sv-edit">
                <input v-model="editName" class="pg-input sm" placeholder="名称" />
                <input v-model="editAddress" class="pg-input sm grow" placeholder="地址" />
                <button class="pg-btn sm primary" @click="saveEdit(s)">保存</button>
                <button class="pg-btn sm" @click="editingId = ''">取消</button>
              </div>
            </template>
            <template v-else>
              <div class="sv-name">
                <b>{{ s.name }}</b>
                <em v-if="s.favorite">收藏</em>
                <em v-if="pings[s.id]" :class="pings[s.id]!.online ? 'ok' : 'off'">{{ pings[s.id]!.online ? `在线 ${pings[s.id]!.players} · ${pings[s.id]!.latencyMs}ms` : '离线' }}</em>
              </div>
              <small>{{ s.address }}<template v-if="s.versionId"> · {{ versionName(s) }}</template><template v-else> · 跟随当前版本</template></small>
              <small v-if="pings[s.id]?.motd" class="sv-motd">{{ pings[s.id]!.motd }}</small>
            </template>
          </div>
          <div class="sv-acts" v-if="editingId !== s.id">
            <button class="pg-btn sm" :disabled="!!pinging[s.id]" @click="ping(s)">{{ pinging[s.id] ? '测速中' : '测速' }}</button>
            <button class="pg-btn sm" :disabled="!version" :title="version ? `绑定到 ${version.id}` : '没有版本'" @click="bind(s)">绑定</button>
            <button class="pg-btn sm" @click="startEdit(s)">编辑</button>
            <button class="pg-btn sm danger" @click="remove(s)">删除</button>
            <button class="pg-btn sm primary" :disabled="joinDisabled(s)" @click="join(s)">{{ joinLabel(s) }}</button>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>