<script setup lang="ts">
import { uiConfirm, uiPrompt } from '../uiDialog';
import { computed, onMounted, onUnmounted, ref } from 'vue';
import {
  addOfflineAccount, errText, listYggdrasilProviders, loginYggdrasil, msBeginLogin, msCancelLogin,
  onMsLoginDone, openUrl, probeYggdrasilProvider, refreshAccount, removeAccount, removeYggdrasilProvider,
  saveYggdrasilProvider, selectAccount, selectYggdrasilProfile
} from '../api';
import { refreshAccounts, store, toast } from '../store';
import Avatar from '../components/Avatar.vue';
import SelectMenu from '../components/SelectMenu.vue';
import type { Account, MsDeviceCodeInfo, YggdrasilLoginResult, YggdrasilProvider, YggdrasilProfileChoice } from '@shared/types';

type Tab = 'offline' | 'microsoft' | 'yggdrasil';
const tab = ref<Tab>('microsoft');
const offlineName = ref('');
const busy = ref('');

const ms = ref<MsDeviceCodeInfo | null>(null);
const msCopied = ref(false);

const providers = ref<YggdrasilProvider[]>([]);
const providerId = ref('');
const providerOptions = computed(() =>
  providers.value.length
    ? providers.value.map((p) => ({ value: p.id, label: p.name }))
    : [{ value: '', label: '还没有皮肤站' }]
);
const identifier = ref('');
const password = ref('');
const addProviderOpen = ref(false);
const providerInput = ref('');
const profiles = ref<YggdrasilProfileChoice[] | null>(null);
const challengeId = ref('');

const accounts = computed(() => store.accounts);
const typeLabel: Record<string, string> = { offline: '离线', microsoft: '微软正版', yggdrasil: '外置登录' };
let offMs: (() => void) | null = null;

function guard<T>(key: string, fn: () => Promise<T>) {
  if (busy.value) return;
  busy.value = key;
  return fn().finally(() => { busy.value = ''; });
}

async function addOffline() {
  const name = offlineName.value.trim();
  if (!name) { toast('输入一个游戏名', 'info'); return; }
  await guard('offline', async () => {
    try { await addOfflineAccount(name); await refreshAccounts(); offlineName.value = ''; toast('离线账号已添加', 'success'); }
    catch (e) { toast('添加失败：' + errText(e), 'error'); }
  });
}

async function beginMs() {
  await guard('ms', async () => {
    try { ms.value = await msBeginLogin(); msCopied.value = false; }
    catch (e) { toast('发起登录失败：' + errText(e), 'error'); }
  });
}
async function cancelMs() {
  try { await msCancelLogin(); } catch { /* ignore */ }
  ms.value = null;
}
async function copyCode() {
  if (!ms.value) return;
  try { await navigator.clipboard.writeText(ms.value.userCode); msCopied.value = true; }
  catch { toast(ms.value.userCode, 'info'); }
}
async function openVerify() {
  if (!ms.value) return;
  try { await openUrl(ms.value.verificationUri); } catch (e) { toast(errText(e), 'error'); }
}

async function loadProviders() {
  try {
    providers.value = (await listYggdrasilProviders()) || [];
    if (!providers.value.some((p) => p.id === providerId.value)) providerId.value = providers.value[0]?.id || '';
  } catch { providers.value = []; }
}

async function addProvider() {
  const input = providerInput.value.trim();
  if (!input) return;
  await guard('add-provider', async () => {
    try {
      const candidate = await probeYggdrasilProvider({ kind: 'text', value: input }, false);
      providers.value = await saveYggdrasilProvider(candidate, false);
      providerId.value = providers.value[providers.value.length - 1]?.id || providers.value[0]?.id || '';
      providerInput.value = ''; addProviderOpen.value = false;
      toast('皮肤站已添加', 'success');
    } catch (e) { toast('添加皮肤站失败：' + errText(e), 'error'); }
  });
}
async function removeProvider(p: YggdrasilProvider) {
  if (!(await uiConfirm({ title: `移除皮肤站「${p.name}」？`, message: '只从列表移除这个皮肤站，不会影响已登录的账号。', confirmText: '移除', danger: true }))) return;
  try { providers.value = await removeYggdrasilProvider(p.id); if (providerId.value === p.id) providerId.value = providers.value[0]?.id || ''; }
  catch (e) { toast('移除失败：' + errText(e), 'error'); }
}

function handleYggResult(r: YggdrasilLoginResult) {
  if (r.status === 'complete') {
    profiles.value = null; password.value = '';
    void refreshAccounts().then(() => toast('外置账号已登录', 'success'));
  } else {
    profiles.value = r.profiles; challengeId.value = r.challengeId;
  }
}
async function yggLogin() {
  if (!providerId.value || !identifier.value.trim() || !password.value) { toast('填写皮肤站、账号和密码', 'info'); return; }
  await guard('ygg', async () => {
    try { handleYggResult(await loginYggdrasil(providerId.value, identifier.value.trim(), password.value)); }
    catch (e) { toast('登录失败：' + errText(e), 'error'); }
  });
}
async function chooseProfile(p: YggdrasilProfileChoice) {
  await guard('ygg-profile', async () => {
    try { await selectYggdrasilProfile(challengeId.value, p.id); profiles.value = null; await refreshAccounts(); toast('已选择角色', 'success'); }
    catch (e) { toast('选择角色失败：' + errText(e), 'error'); }
  });
}

async function pick(a: Account) {
  await guard('select:' + a.id, async () => {
    try { store.selectedAccount = await selectAccount(a.id); toast(`已切换到 ${a.username}`, 'success'); }
    catch (e) { toast('切换失败：' + errText(e), 'error'); }
  });
}
async function refreshOne(a: Account) {
  await guard('refresh:' + a.id, async () => {
    try { await refreshAccount(a.id); await refreshAccounts(); toast('账号信息已刷新', 'success'); }
    catch (e) { toast('刷新失败：' + errText(e), 'error'); }
  });
}
async function removeOne(a: Account) {
  if (!(await uiConfirm({ title: `删除账号「${a.username}」？`, message: '删除后需要重新登录这个账号。', confirmText: '删除', danger: true }))) return;
  await guard('remove:' + a.id, async () => {
    try {
      store.accounts = await removeAccount(a.id);
      if (store.selectedAccount?.id === a.id) store.selectedAccount = await (await import('../api')).getSelectedAccount();
      toast('账号已删除', 'success');
    } catch (e) { toast('删除失败：' + errText(e), 'error'); }
  });
}

onMounted(() => {
  void loadProviders();
  offMs = onMsLoginDone(async (r) => {
    if (r.account) { ms.value = null; await refreshAccounts(); toast(`欢迎，${r.account.username}`, 'success'); }
    else if (r.error) toast('登录失败：' + r.error, 'error');
  });
});
onUnmounted(() => { offMs?.(); if (ms.value) void msCancelLogin().catch(() => undefined); });
</script>

<template>
  <section class="pg pg--form">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">账号</h1>
        <p class="pg-sub">{{ accounts.length }} 个账号</p>
      </div>
    </header>

    <div class="ac-layout">
      <div class="pg-card ac-list-card">
        <div class="ac-list-head"><h2>已有账号</h2><em>{{ accounts.length }}</em></div>
        <div v-if="!accounts.length" class="pg-empty sm"><b>还没有账号</b><span>在右侧添加离线账号或登录正版</span></div>
        <div v-else class="ac-list">
          <div v-for="a in accounts" :key="a.id" class="ac-row" :class="{ on: store.selectedAccount?.id === a.id }" @click="pick(a)">
            <Avatar class="ac-av" :size="36" :account="a" />
            <div class="ac-main">
              <div class="ac-name"><b>{{ a.username }}</b><em :class="a.type">{{ typeLabel[a.type] || a.type }}</em><span v-if="store.selectedAccount?.id === a.id">当前</span></div>
              <small>{{ a.providerName || a.uuid }}</small>
            </div>
            <div class="ac-acts" @click.stop>
              <button class="pg-btn sm" :disabled="!!busy" @click="refreshOne(a)">刷新</button>
              <button class="pg-btn sm danger" :disabled="!!busy" @click="removeOne(a)">删除</button>
            </div>
          </div>
        </div>
      </div>

      <div class="pg-card ac-add-card">
        <div class="pg-tabs ac-tabs">
          <button type="button" :class="{ on: tab === 'microsoft' }" @click="tab = 'microsoft'">微软正版</button>
          <button type="button" :class="{ on: tab === 'offline' }" @click="tab = 'offline'">离线</button>
          <button type="button" :class="{ on: tab === 'yggdrasil' }" @click="tab = 'yggdrasil'">外置登录</button>
        </div>

        <div v-if="tab === 'offline'" class="ac-pane">
          <h3>离线账号</h3>
          <p class="ac-hint">只在本机使用，不改任何正版资产；登录服务器时需服务器开启离线验证。</p>
          <div class="ac-form-row">
            <input v-model="offlineName" class="pg-input" placeholder="游戏名，3-16 个字符" maxlength="16" @keyup.enter="addOffline" />
            <button class="pg-btn primary" :disabled="busy === 'offline'" @click="addOffline">添加账号</button>
          </div>
        </div>

        <div v-else-if="tab === 'microsoft'" class="ac-pane">
          <h3>微软正版登录</h3>
          <p class="ac-hint">用浏览器打开微软页面，输入一次性代码授权；登录成功后自动回到这里。</p>
          <template v-if="ms">
            <div class="ac-code-row">
              <code>{{ ms.userCode }}</code>
              <button class="pg-btn sm" @click="copyCode">{{ msCopied ? '已复制' : '复制代码' }}</button>
              <button class="pg-btn sm primary" @click="openVerify">打开登录页</button>
            </div>
            <p class="ac-hint">{{ ms.message }}</p>
            <button class="pg-btn" @click="cancelMs">取消登录</button>
          </template>
          <template v-else>
            <button class="pg-btn primary" :disabled="busy === 'ms'" @click="beginMs">{{ busy === 'ms' ? '正在获取代码…' : '开始微软登录' }}</button>
          </template>
        </div>

        <div v-else class="ac-pane">
          <h3>外置登录（皮肤站）</h3>
          <p class="ac-hint">填写 authlib-injector 皮肤站地址或配置文件，登录后选角色。</p>
          <div class="pg-field">
            <label>皮肤站</label>
            <div class="ac-form-row">
              <SelectMenu v-model="providerId" class="pg-select" aria-label="皮肤站" :disabled="!providers.length" :options="providerOptions" />
              <button class="pg-btn sm" @click="addProviderOpen = !addProviderOpen">{{ addProviderOpen ? '收起' : '添加皮肤站' }}</button>
              <button v-if="providerId" class="pg-btn sm danger" @click="removeProvider(providers.find(p => p.id === providerId)!)">移除</button>
            </div>
          </div>
          <div v-if="addProviderOpen" class="ac-provider-add">
            <input v-model="providerInput" class="pg-input" placeholder="粘贴皮肤站 API 根地址或 authlib-injector 地址" />
            <button class="pg-btn sm primary" :disabled="busy === 'add-provider'" @click="addProvider">保存</button>
          </div>
          <template v-if="profiles">
            <div class="ac-profiles">
              <span class="ac-hint">选择要登录的角色：</span>
              <button v-for="p in profiles" :key="p.id" class="pg-btn" :disabled="!!busy" @click="chooseProfile(p)">{{ p.name }}</button>
            </div>
          </template>
          <template v-else>
            <div class="pg-field"><label>账号 / 邮箱</label><input v-model="identifier" class="pg-input" autocomplete="username" /></div>
            <div class="pg-field"><label>密码</label><input v-model="password" class="pg-input" type="password" autocomplete="current-password" @keyup.enter="yggLogin" /></div>
            <button class="pg-btn primary" :disabled="busy === 'ygg' || !providers.length" @click="yggLogin">{{ busy === 'ygg' ? '登录中…' : '登录' }}</button>
          </template>
        </div>
      </div>
    </div>
  </section>
</template>