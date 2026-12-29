<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import {
  fbIssueComment, fbIssueGet, fbIssueSubmit, fbIssuesList, fbLogin, fbLoginCancel, fbLogout, fbMeta,
  type FBIssueDetail, type FBIssueRow, type FBMeta
} from '../feedbackApi';
import { store, toast } from '../store';
import SelectMenu from '../components/SelectMenu.vue';
import { uiConfirm } from '../uiDialog';

const meta = ref<FBMeta | null>(null);
const issues = ref<FBIssueRow[]>([]);
const total = ref(0);
const page = ref(1);
const size = 15;
const loading = ref(false);
const error = ref('');
const tab = ref<'all' | 'mine' | 'submit'>('all');
const status = ref('');
const kindFilter = ref('');
const keyword = ref('');

const detail = ref<FBIssueDetail | null>(null);
const detailLoading = ref(false);
const detailCard = ref<HTMLElement | null>(null);
let detailReturnFocus: HTMLElement | null = null;
const comment = ref('');
const submitting = ref(false);
const loginCode = ref<{ code: string; verifyUrl: string } | null>(null);
const form = ref({ title: '', body: '', kind: 'bug', withLogs: true });
const busy = ref('');

const loggedIn = computed(() => !!meta.value?.loggedIn);
const kinds = computed(() => meta.value?.kinds || []);
const statuses = computed(() => meta.value?.statuses || []);
const kindOptions = computed(() => [
  { value: '', label: '全部类型' },
  ...kinds.value.map((k) => ({ value: k.key, label: k.name }))
]);
const statusOptions = computed(() => [
  { value: '', label: '全部状态' },
  ...statuses.value.map((s) => ({ value: s.key, label: s.name }))
]);
const pages = computed(() => Math.max(1, Math.ceil(total.value / size)));

function fmtTime(ms: number) {
  if (!ms) return '';
  return new Date(ms).toLocaleDateString('zh-CN');
}

async function loadMeta() {
  try { meta.value = await fbMeta(); if (!kinds.value.some((k) => k.key === form.value.kind) && kinds.value[0]) form.value.kind = kinds.value[0].key; }
  catch { meta.value = null; }
}
async function loadIssues() {
  loading.value = true; error.value = '';
  try {
    const r = await fbIssuesList({ kind: kindFilter.value || undefined, status: status.value || undefined, q: keyword.value.trim() || undefined, mine: tab.value === 'mine' || undefined, page: page.value, size });
    issues.value = r.issues || []; total.value = r.total || 0;
  } catch (e) { error.value = e instanceof Error ? e.message : String(e); issues.value = []; total.value = 0; }
  finally { loading.value = false; }
}
function search(reset = true) { if (reset) page.value = 1; void loadIssues(); }
function goPage(p: number) { page.value = Math.min(pages.value, Math.max(1, p)); void loadIssues(); }
function switchTab(t: 'all' | 'mine' | 'submit') {
  tab.value = t;
  if (t !== 'submit') search();
}

async function beginLogin() {
  busy.value = 'login';
  try { loginCode.value = await fbLogin(); }
  catch (e) { toast('发起登录失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
  finally { busy.value = ''; }
}
async function cancelLogin() { try { await fbLoginCancel(); } catch { /* ignore */ } loginCode.value = null; }
async function logout() {
  const ok = await uiConfirm({
    title: '退出反馈账号？',
    message: '退出后需要重新登录才能提交反馈或查看「我的反馈」。',
    confirmText: '退出登录',
    danger: true
  });
  if (!ok) return;
  try { await fbLogout(); await loadMeta(); toast('已退出反馈账号', 'success'); } catch (e) { toast(String(e), 'error'); }
}

async function openDetail(num: number) {
  detailReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  detailLoading.value = true;
  detail.value = null;
  try {
    detail.value = await fbIssueGet(num);
    comment.value = '';
    await nextTick();
    detailCard.value?.focus({ preventScroll: true });
  }
  catch (e) { toast('读取详情失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
  finally { detailLoading.value = false; }
}
function closeDetail() {
  detail.value = null;
  detailLoading.value = false;
  const target = detailReturnFocus;
  detailReturnFocus = null;
  void nextTick(() => target?.focus?.({ preventScroll: true }));
}
function onDetailKey(e: KeyboardEvent) {
  if (e.key === 'Escape' && (detail.value || detailLoading.value)) {
    e.preventDefault();
    e.stopPropagation();
    closeDetail();
  }
}
async function sendComment() {
  if (!detail.value || !comment.value.trim()) return;
  busy.value = 'comment';
  try {
    await fbIssueComment({ num: detail.value.num, text: comment.value.trim() });
    comment.value = '';
    detail.value = await fbIssueGet(detail.value.num);
    void loadIssues();
  } catch (e) { toast('发送失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
  finally { busy.value = ''; }
}
async function submitIssue() {
  if (!loggedIn.value) { toast('先登录反馈账号', 'info'); return; }
  if (!form.value.title.trim() || !form.value.body.trim()) { toast('填写标题和描述', 'info'); return; }
  submitting.value = true;
  try {
    const r = await fbIssueSubmit({ title: form.value.title.trim(), body: form.value.body.trim(), kind: form.value.kind, withLogs: form.value.withLogs, files: [] });
    toast(`已提交 #${r.num}`, 'success');
    form.value.title = ''; form.value.body = '';
    tab.value = 'all'; search();
  } catch (e) { toast('提交失败：' + (e instanceof Error ? e.message : String(e)), 'error'); }
  finally { submitting.value = false; }
}

onMounted(() => { void loadMeta(); void loadIssues(); window.addEventListener('keydown', onDetailKey); });
onBeforeUnmount(() => window.removeEventListener('keydown', onDetailKey));
</script>

<template>
  <section class="pg pg--form">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">反馈与建议</h1>
        <p class="pg-sub" v-if="meta?.identity">{{ meta.identity.name }}<template v-if="meta?.tickets"> · {{ meta.tickets }} 条工单</template></p>
      </div>
      <div class="pg-actions">
        <template v-if="loggedIn">
          <button class="pg-btn primary" @click="switchTab('submit')">提交反馈</button>
          <button class="pg-btn" @click="logout">退出</button>
        </template>
        <template v-else-if="loginCode">
          <span class="pg-chip">配对码 {{ loginCode.code }}</span>
          <button class="pg-btn" @click="cancelLogin">取消</button>
        </template>
        <button v-else class="pg-btn primary" :disabled="busy === 'login'" @click="beginLogin">登录反馈账号</button>
      </div>
    </header>

    <template v-if="tab === 'submit'">
      <div class="pg-card fb-form">
        <h2>提交反馈</h2>
        <div class="pg-field">
          <label>类型</label>
          <div class="pg-tabs">
            <button v-for="k in kinds" :key="k.key" type="button" :class="{ on: form.kind === k.key }" @click="form.kind = k.key">{{ k.name }}</button>
          </div>
        </div>
        <div class="pg-field"><label>标题</label><input v-model="form.title" class="pg-input" maxlength="120" placeholder="一句话说清问题" /></div>
        <div class="pg-field"><label>详细描述</label><textarea v-model="form.body" class="pg-input" rows="8" placeholder="复现步骤、期望结果、实际发生了什么"></textarea></div>
        <label class="cm-check"><input type="checkbox" v-model="form.withLogs" /> 附带启动器日志（更快定位）</label>
        <div class="pg-actions">
          <button class="pg-btn" @click="switchTab('all')">取消</button>
          <button class="pg-btn primary" :disabled="submitting" @click="submitIssue">{{ submitting ? '提交中…' : '提交' }}</button>
        </div>
      </div>
    </template>

    <template v-else>
      <div class="pg-card fb-toolbar">
        <div class="pg-tabs">
          <button type="button" :class="{ on: tab === 'all' }" @click="switchTab('all')">全部反馈</button>
          <button type="button" :class="{ on: tab === 'mine' }" @click="switchTab('mine')">我的反馈</button>
        </div>
        <div class="fb-tools">
          <SelectMenu v-model="kindFilter" class="pg-select sm" aria-label="反馈类型" :options="kindOptions" @change="search()" />
          <SelectMenu v-model="status" class="pg-select sm" aria-label="反馈状态" :options="statusOptions" @change="search()" />
          <label class="pg-search"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.2-3.2"/></svg><input v-model="keyword" placeholder="搜索标题" @keyup.enter="search()" /></label>
        </div>
      </div>

      <div v-if="error" class="pg-empty"><b>读取反馈列表失败</b><span>{{ error }}</span><button class="pg-btn" @click="loadIssues">重试</button></div>
      <div v-else-if="loading && !issues.length" class="pg-empty sm">读取中…</div>
      <div v-else-if="!issues.length" class="pg-empty"><b>还没有反馈</b><span>{{ tab === 'mine' ? '你还没有提交过反馈' : '第一个反馈等你来写' }}</span></div>
      <div v-else class="pg-card fb-list">
        <button v-for="it in issues" :key="it.num" class="fb-row" type="button" @click="openDetail(it.num)">
          <span class="fb-kind" :style="{ color: it.kindColor, background: it.kindColor + '1a' }">{{ it.kindName }}</span>
          <span class="fb-main"><b>#{{ it.num }} {{ it.title }}</b><small>{{ it.author }} · {{ fmtTime(it.time) }} · {{ it.comments }} 条评论</small></span>
          <span class="fb-status" :style="{ color: it.statusColor, background: it.statusColor + '1a' }">{{ it.statusName }}</span>
        </button>
        <div class="cm-more" v-if="pages > 1">
          <button class="pg-btn sm" :disabled="page <= 1" @click="goPage(page - 1)">上一页</button>
          <span class="pg-chip">{{ page }} / {{ pages }}</span>
          <button class="pg-btn sm" :disabled="page >= pages" @click="goPage(page + 1)">下一页</button>
        </div>
      </div>
    </template>

    <Teleport to="body">
      <Transition name="cm-modal">
        <div v-if="detail || detailLoading" class="cm-detail-mask" @mousedown.self="closeDetail">
          <section
            ref="detailCard"
            class="cm-detail fb-detail"
            role="dialog"
            aria-modal="true"
            aria-labelledby="fb-detail-title"
            tabindex="-1"
          >
            <header class="cm-detail-head">
              <div class="cm-detail-title">
                <h2 id="fb-detail-title">{{ detail ? `#${detail.num} ${detail.title}` : '反馈详情' }}</h2>
                <p v-if="detail">
                  <span>{{ detail.author }}</span><i></i>
                  <span>{{ fmtTime(detail.time) }}</span><i></i>
                  <span>{{ statuses.find(s => s.key === detail!.status)?.name || detail.status }}</span>
                </p>
              </div>
              <button type="button" class="cm-detail-close" title="关闭" aria-label="关闭" @click="closeDetail">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18" /></svg>
              </button>
            </header>
            <div v-if="detail" class="cm-detail-scroll fb-detail-scroll">
              <div class="fb-detail-body">{{ detail.body }}</div>
              <div class="fb-detail-comments-head">
                <h3>评论</h3>
                <span>{{ detail.comments.length }} 条</span>
              </div>
              <div class="fb-comments">
                <div v-for="c in detail.comments" :key="c.id" class="fb-comment"><b>{{ c.author }}</b><small>{{ fmtTime(c.time) }}</small><p>{{ c.text }}</p></div>
                <div v-if="!detail.comments.length" class="st-hint">还没有评论</div>
              </div>
              <div class="fb-reply" v-if="detail.canComment">
                <textarea v-model="comment" class="pg-input" rows="3" placeholder="写评论…"></textarea>
                <button class="pg-btn primary sm" :disabled="busy === 'comment' || !comment.trim()" @click="sendComment">发送</button>
              </div>
              <p v-else class="st-hint">当前不能评论（未登录或该反馈已关闭）。</p>
            </div>
            <div v-else class="cm-detail-scroll">
              <div class="pg-empty sm">读取详情…</div>
            </div>
          </section>
        </div>
      </Transition>
    </Teleport>
  </section>
</template>

<style scoped>
.fb-detail { width: min(780px, 100%); height: min(720px, 100%); }
.fb-detail-scroll { gap: 12px; }
.fb-detail-comments-head { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; margin-top: 2px; }
.fb-detail-comments-head h3 { margin: 0; font-size: 13px; font-weight: 720; color: var(--m-text, #171b19); }
.fb-detail-comments-head span { font-size: 12px; color: var(--m-text-dim, #5c6660); }
.fb-detail .fb-reply { margin-top: 4px; padding-top: 12px; border-top: 1px solid rgba(23, 27, 25, .07); }
.fb-detail .fb-detail-body { margin-top: 0; }
@media (max-width: 720px) {
  .fb-detail { width: 100%; height: 100%; }
}
</style>