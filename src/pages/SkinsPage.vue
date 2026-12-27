<script setup lang="ts">
import { uiConfirm, uiPrompt } from '../uiDialog';
import { computed, onMounted, ref, watch } from 'vue';
import {
  applyOfflineSkin, changeCape, deleteSkinHistory, errText, getSkinHistory, getSkinProfile,
  previewSkin, renameSkinHistory, resetOfflineSkin, selectFiles, uploadSkin, uploadSkinFromHistory
} from '../api';
import SkinViewer3D from '../components/SkinViewer3D.vue';
import SkinEditor from '../components/SkinEditor.vue';
import { store, toast } from '../store';
import type { ProfileSkins, SkinHistoryEntry, SkinVariant } from '@shared/types';

const profile = ref<ProfileSkins | null>(null);
const history = ref<SkinHistoryEntry[]>([]);
const loading = ref(false);
const error = ref('');
const busy = ref('');
const variant = ref<SkinVariant>('classic');
const previewSrc = ref('');
const editing = ref(false);

const account = computed(() => store.selectedAccount);
const skin = computed(() => profile.value?.skins?.[0] ?? null);
const skinSrc = computed(() => previewSrc.value || skin.value?.dataUrl || '');
const activeCape = computed(() => profile.value?.capes?.find((c) => c.active)?.dataUrl || '');
const capes = computed(() => profile.value?.capes || []);

async function loadProfile(refresh = false) {
  if (!account.value) { profile.value = null; history.value = []; return; }
  loading.value = true; error.value = '';
  try {
    const p = await getSkinProfile(refresh, account.value.id);
    profile.value = p;
    if (p.skins?.[0]?.variant) variant.value = p.skins[0].variant as SkinVariant;
    history.value = (await getSkinHistory(account.value.id).catch(() => [])) || [];
  } catch (e) { error.value = errText(e); }
  finally { loading.value = false; }
}

async function uploadNew() {
  if (!account.value) { toast('先添加并选择一个账号', 'info'); store.currentView = 'accounts'; return; }
  if (busy.value) return;
  const files = await selectFiles(['Minecraft 皮肤|*.png']).catch(() => [] as string[]);
  const file = files[0];
  if (!file) return;
  try {
    const prev = await previewSkin(file).catch(() => null);
    if (prev?.dataUrl) previewSrc.value = prev.dataUrl;
  } catch { /* 预览失败不阻止上传 */ }
  busy.value = 'upload';
  try {
    const p = account.value.type === 'offline'
      ? await applyOfflineSkin(file, variant.value, account.value.id)
      : await uploadSkin(file, variant.value);
    profile.value = p;
    previewSrc.value = '';
    history.value = (await getSkinHistory(account.value.id).catch(() => [])) || [];
    toast('皮肤已更新', 'success');
  } catch (e) { previewSrc.value = ''; toast('换肤失败：' + errText(e), 'error'); }
  finally { busy.value = ''; }
}

async function useHistory(item: SkinHistoryEntry) {
  if (!account.value || busy.value) return;
  busy.value = item.id;
  try {
    const p = await uploadSkinFromHistory(item.id, account.value.id);
    profile.value = p;
    toast('已换回这套皮肤', 'success');
  } catch (e) { toast('换回失败：' + errText(e), 'error'); }
  finally { busy.value = ''; }
}

async function removeHistory(item: SkinHistoryEntry) {
  if (!account.value) return;
  if (!(await uiConfirm({ title: `删除历史皮肤「${item.name || '未命名'}」？`, confirmText: '删除', danger: true }))) return;
  try { history.value = await deleteSkinHistory(item.id, account.value.id); }
  catch (e) { toast('删除失败：' + errText(e), 'error'); }
}

async function renameHistory(item: SkinHistoryEntry) {
  if (!account.value) return;
  const next = await uiPrompt({ title: '重命名历史皮肤', label: '皮肤名称', value: item.name || '', confirmText: '保存' });
  if (!next || !next.trim()) return;
  try { history.value = await renameSkinHistory(item.id, next.trim(), account.value.id); }
  catch (e) { toast('重命名失败：' + errText(e), 'error'); }
}

async function pickCape(id: string | null) {
  if (!account.value || busy.value) return;
  busy.value = 'cape:' + (id || 'none');
  try {
    profile.value = await changeCape(id);
    toast(id ? '披风已切换' : '已卸下披风', 'success');
  } catch (e) { toast('切换披风失败：' + errText(e), 'error'); }
  finally { busy.value = ''; }
}

async function resetOffline() {
  if (!account.value || account.value.type !== 'offline') return;
  busy.value = 'reset';
  try { profile.value = await resetOfflineSkin(account.value.id); previewSrc.value = ''; toast('已恢复默认皮肤', 'success'); }
  catch (e) { toast('恢复失败：' + errText(e), 'error'); }
  finally { busy.value = ''; }
}

watch(() => account.value?.id, () => { previewSrc.value = ''; void loadProfile(); });
watch(variant, () => { if (!previewSrc.value) void loadProfile(); });
onMounted(() => {
  if (sessionStorage.getItem('wuhuicl.skins.edit') === '1') {
    sessionStorage.removeItem('wuhuicl.skins.edit');
    editing.value = true;
  }
  void loadProfile();
});
</script>

<template>
  <section class="pg pg--content sk-page">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">皮肤</h1>
        <p class="pg-sub">{{ account ? `当前账号：${account.username}` : '先选择一个账号再换肤' }}</p>
      </div>
      <div class="pg-actions">
        <div class="pg-tabs">
          <button type="button" :class="{ on: variant === 'classic' }" @click="variant = 'classic'">经典</button>
          <button type="button" :class="{ on: variant === 'slim' }" @click="variant = 'slim'">纤细</button>
        </div>
        <button v-if="account" class="pg-btn" :disabled="loading" @click="loadProfile(true)">刷新</button>
        <button v-if="!account" class="pg-btn primary" @click="store.currentView = 'accounts'">去登录账号</button>
      </div>
    </header>

    <div class="sk-layout">
      <div class="pg-card sk-stage" data-shared-target="skin-stage">
        <SkinViewer3D :src="skinSrc" :variant="variant" :cape="activeCape" :initial-zoom="0.9" />
        <div class="sk-stage-tools">
          <button class="pg-btn primary" :disabled="busy === 'upload'" @click="uploadNew">{{ busy === 'upload' ? '上传中…' : '上传皮肤' }}</button>
          <button class="pg-btn" :disabled="!account" @click="editing = true">编辑皮肤</button>
          <button v-if="account?.type === 'offline'" class="pg-btn" :disabled="busy === 'reset'" @click="resetOffline">恢复默认</button>
        </div>
        <span v-if="loading" class="sk-loading">读取皮肤中…</span>
      </div>

      <div class="sk-side">
        <div class="pg-card sk-info">
          <h2>当前形象</h2>
          <div v-if="error" class="dl-error">{{ error }}</div>
          <template v-else-if="account">
            <b>{{ profile?.username || account.username }}</b>
            <span>{{ account.type === 'offline' ? '离线账号 · 本地皮肤' : account.type === 'microsoft' ? '微软正版' : '外置登录' }} · {{ skin ? (skin.variant === 'slim' ? '纤细模型' : '经典模型') : '使用默认皮肤' }}</span>
            <div class="sk-cape-head"><span>披风</span><small>{{ activeCape ? '已装备' : '未装备' }}</small></div>
            <div class="sk-cape-row" role="group" aria-label="披风">
              <button type="button" class="sk-cape" :class="{ on: !activeCape }" :disabled="busy === 'cape:none'" @click="pickCape(null)">
                <span class="sk-cape-art no-cape" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 4h8v16l-4-2.5L8 20Z"/><path d="M4 4l16 16"/></svg></span>
                <span class="sk-cape-name">无披风</span>
              </button>
              <button v-for="c in capes" :key="c.id" type="button" class="sk-cape" :class="{ on: !!c.active }" :title="c.alias || c.id" :aria-label="`披风：${c.alias || c.id || '披风'}`" :disabled="busy === 'cape:' + c.id" @click="pickCape(c.id)">
                <span v-if="c.dataUrl" class="sk-cape-art" :style="{ backgroundImage: `url(${c.dataUrl})` }" aria-hidden="true"></span>
                <span v-else class="sk-cape-art no-cape" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 4h8v16l-4-2.5L8 20Z"/></svg></span>
                <span class="sk-cape-name">{{ c.alias || c.id || '披风' }}</span>
                <svg v-if="c.active" class="sk-cape-check" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12 4.5 4.5L19 7"/></svg>
              </button>
            </div>
          </template>
          <template v-else>
            <b>未选择账号</b>
            <span>登录后在这里上传皮肤、切换披风</span>
          </template>
        </div>

        <div class="pg-card sk-history">
          <div class="sk-history-head"><h2>历史皮肤</h2><em>{{ history.length }}</em></div>
          <div v-if="!history.length" class="pg-empty sm">{{ account ? '换过的皮肤会出现在这里，点一下即可换回' : '登录账号后可用' }}</div>
          <div v-else class="sk-history-grid">
            <div v-for="h in history" :key="h.id" class="sk-hist-item">
              <button type="button" class="sk-hist-img" :title="'换回 ' + (h.name || '')" :disabled="!!busy" @click="useHistory(h)">
                <img :src="h.dataUrl" alt="" />
              </button>
              <span class="sk-hist-name">{{ h.name || '未命名' }}</span>
              <div class="sk-hist-acts">
                <button type="button" @click="renameHistory(h)">改名</button>
                <button type="button" class="danger" @click="removeHistory(h)">删除</button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <SkinEditor v-if="editing" :current="skinSrc" :variant="variant" @close="editing = false" @uploaded="editing = false; loadProfile(true)" />
  </section>
</template>