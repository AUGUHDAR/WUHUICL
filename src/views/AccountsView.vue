<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, reactive, ref } from 'vue';
import {
    addOfflineAccount,
    copyText,
    errText,
    getSelectedAccount,
    getSystemInfo,
    listYggdrasilProviders,
    loginYggdrasil,
    msBeginLogin,
    msCancelLogin,
    onMsLoginDone,
    openUrl,
    probeYggdrasilProvider,
    prepareYggdrasilRuntime,
    refreshAccount,
    removeAccount,
    removeYggdrasilProvider,
    saveYggdrasilProvider,
    selectYggdrasilProfile,
    selectAccount
} from '../api';
import { refreshAccounts, store, toast } from '../store';
import Avatar from '../components/Avatar.vue';
import AppModal from '../components/AppModal.vue';
import ConfirmModal from '../components/ConfirmModal.vue';
import TabPills from '../components/TabPills.vue';
import SelectMenu from '../components/SelectMenu.vue';
import EmptyState from '../components/EmptyState.vue';
import UiGlyph from '../components/UiGlyph.vue';
import { skinSiteIconUrl } from '../skinSiteIcons';
const credentialNotice = ref('');
const credentialsPersistent = ref<boolean | null>(null);
const securityNote = computed(() => {
    const password = '密码只用于本次认证请求，不会保存。';
    if (credentialsPersistent.value === true)
        return password + '登录令牌由当前系统的安全存储加密保存。';
    return password + (credentialNotice.value || '正在检查当前系统的安全存储状态。');
});
import type {
    Account,
    MsDeviceCodeInfo,
    YggdrasilLoginResult,
    YggdrasilProvider,
    YggdrasilProviderInput
} from '@shared/types';

const accountMode = ref<'microsoft' | 'offline' | 'yggdrasil'>('microsoft');
/** 添加方式三选一 → TabPills（UI_SYSTEM §5；原自绘 .account-type-tabs 整体胶囊删除） */
const accountModeItems = [
    { value: 'microsoft', label: 'Microsoft 正版登录' },
    { value: 'offline', label: '离线登录' },
    { value: 'yggdrasil', label: '外置 Yggdrasil 登录' }
];

// ---------------- 添加离线账号 ----------------
const newName = ref('');
const adding = ref(false);

const NAME_RE = /^[A-Za-z0-9_]{3,16}$/;
const nameError = computed(() => {
    if (!newName.value) return '';
    if (!NAME_RE.test(newName.value)) return '用户名需为 3-16 位字母、数字或下划线';
    return '';
});

async function onAddOffline() {
    const name = newName.value.trim();
    if (!NAME_RE.test(name)) {
        toast('用户名需为 3-16 位字母、数字或下划线', 'error');
        return;
    }
    adding.value = true;
    try {
        await addOfflineAccount(name);
        await refreshAccounts();
        newName.value = '';
        toast(`已添加离线账号 ${name}`, 'success');
    } catch (e) {
        toast('添加失败：' + errText(e), 'error');
    } finally {
        adding.value = false;
    }
}

// ---------------- 微软登录 ----------------
const ms = reactive({
    open: false,
    waiting: false,
    starting: false,
    autoCopied: false,
    info: null as MsDeviceCodeInfo | null
});

async function beginMsLogin() {
    if (ms.starting) return;
    ms.starting = true;
    try {
        ms.info = await msBeginLogin();
        ms.open = true;
        ms.waiting = true;
        // 设备代码出现的瞬间自动写入剪贴板，玩家到验证页直接粘贴即可
        ms.autoCopied = false;
        if (ms.info.userCode) {
            ms.autoCopied = await copyText(ms.info.userCode);
        }
    } catch (e) {
        toast('无法开始微软登录：' + errText(e), 'error');
    } finally {
        ms.starting = false;
    }
}

async function cancelMsLogin() {
    ms.open = false;
    ms.waiting = false;
    try {
        await msCancelLogin();
    } catch {
        /* 忽略取消时的异常 */
    }
}

async function copyCode() {
    if (!ms.info) return;
    const ok = await copyText(ms.info.userCode);
    toast(ok ? '已复制验证码' : '复制失败，请手动复制', ok ? 'success' : 'error');
}

/**
 * 重新打开授权页。
 *
 * 主路径在后端：`accounts:msBegin` 拿到设备码就直接拉起系统浏览器（PCL 行为）。
 * 这里只用于「用户把浏览器关了，想再打开一次」——同样必须走系统浏览器。
 */
function openVerifyPage() {
    if (ms.info?.verificationUri) void openUrl(ms.info.verificationUri);
}

let offMsDone: (() => void) | null = null;

// ---------------- 外置 Yggdrasil ----------------
const providers = ref<YggdrasilProvider[]>([]);
const yggLogin = reactive({
    providerId: '',
    identifier: '',
    password: '',
    error: '',
    busy: false
});
const profileModal = reactive({
    open: false,
    challengeId: '',
    providerName: '',
    profiles: [] as Array<{ id: string; name: string }>,
    selectedId: '',
    error: '',
    busy: false
});
const refreshingIds = ref(new Set<string>());
const removingProviderIds = ref(new Set<string>());
const checkingRuntime = ref(false);

async function loadProviders() {
    try {
        providers.value = await listYggdrasilProviders();
        if (!yggLogin.providerId || !providers.value.some((p) => p.id === yggLogin.providerId)) {
            yggLogin.providerId = providers.value[0]?.id ?? '';
        }
    } catch (e) {
        toast('读取外置登录提供商失败：' + errText(e), 'error');
    }
}

const identifierInput = ref<HTMLInputElement | null>(null);
/** 提供商下拉选项（SelectMenu，横向 G 收编） */
const providerOptions = computed(() =>
    providers.value.map((p) => ({
        value: p.id,
        label: p.name,
        description: p.insecure ? 'HTTP 不安全' : p.apiRoot
    }))
);
const selectedProvider = computed(
    () => providers.value.find((p) => p.id === yggLogin.providerId) ?? null
);
const selectedProviderRegisterUrl = computed(() => selectedProvider.value?.registerUrl ?? '');
const selectedProviderHomepage = computed(() => {
    // 元数据 homepage 优先；老配置没有时退回 apiRoot 去掉 /api/yggdrasil 尾巴
    const meta = selectedProvider.value?.homepageUrl ?? '';
    if (meta) return meta;
    const root = selectedProvider.value?.apiRoot ?? '';
    return root.replace(/\/api\/yggdrasil\/?$/, '') || '';
});

function openExternal(url: string) {
    if (!url) return;
    // 走系统浏览器：window.open 在 WebView2 里会开内嵌窗口或被拦掉
    void openUrl(url);
}

/** LittleSkin 内置预设辅助（保留给文档注释：无需手动添加，列表自带） */

function providerIconUrl(provider: YggdrasilProvider): string | undefined {
    return skinSiteIconUrl(provider.apiRoot, provider.name) ?? undefined;
}

// ---------------- 拖拽卡片直登弹窗（拖入 → 填账号密码 → 登录入库一步完成） ----------------
const dragLogin = reactive({
    open: false,
    busy: false,
    identifier: '',
    password: '',
    error: '',
    provider: null as YggdrasilProvider | null
});
const dragIdentifierInput = ref<HTMLInputElement | null>(null);
const providerAddInput = ref<HTMLInputElement | null>(null);

/** 拖入皮肤站卡片后由 App.vue 调用：已保存的提供商直接弹登录，新的先探测保存再弹登录 */
function openDragLogin(provider: YggdrasilProvider) {
    Object.assign(dragLogin, {
        open: true,
        busy: false,
        identifier: '',
        password: '',
        error: '',
        provider
    });
    yggLogin.providerId = provider.id;
    void nextTick(() => dragIdentifierInput.value?.focus());
}

async function onDragLogin() {
    if (dragLogin.busy || !dragLogin.provider) return;
    dragLogin.error = '';
    if (!dragLogin.identifier.trim() || !dragLogin.password) {
        dragLogin.error = '请输入账号和密码';
        return;
    }
    dragLogin.busy = true;
    try {
        await finishYggLogin(
            await loginYggdrasil(dragLogin.provider.id, dragLogin.identifier, dragLogin.password)
        );
        dragLogin.open = false;
        dragLogin.password = '';
    } catch (e) {
        dragLogin.error = `登录失败：${errText(e)}`;
        toast(dragLogin.error, 'error');
    } finally {
        dragLogin.busy = false;
    }
}

/**
 * 添加提供商的统一入口（拖入卡片 / 手动粘贴同一管道）：
 * 探测 → 静默保存 → 直登"登录 <站名>"弹窗。失败只 toast，不开第二个界面。
 */
async function addProviderAndLogin(input: YggdrasilProviderInput) {
    try {
        const candidate = await probeYggdrasilProvider(input, false);
        let known = providers.value.find((p) => p.id === candidate.id);
        if (!known) {
            const list = await saveYggdrasilProvider(candidate, false);
            providers.value = list;
            known = list.find((p) => p.id === candidate.id);
        }
        if (known) openDragLogin(known);
    } catch (e) {
        const message = errText(e).replace(/^Error invoking remote method '[^']+':\s*/, '');
        toast(
            message.includes('INSECURE_YGGDRASIL')
                ? '该皮肤站使用明文 HTTP，为保护账号密码未自动添加；如有需要请自行评估后使用其他启动器'
                : `识别皮肤站失败：${message}`,
            'error'
        );
    }
}

/** 粗判剪贴板文本是否像皮肤站地址/配置（精确校验交给后端探测） */
function looksLikeProviderSource(text: string): boolean {
    const v = text.trim();
    if (!v) return false;
    return (
        /^authlib-injector:yggdrasil-server:/i.test(v) ||
        /^https?:\/\//i.test(v) ||
        /^\{[\s\S]*\}$/i.test(v) ||
        /^[\w.-]+\.[a-z]{2,}(?:[/:][^\s]*)?$/i.test(v)
    );
}

/** 手动"添加提供商"：展开输入行；预填剪贴板里的皮肤站地址（如有） */
const providerAddOpen = ref(false);
const providerAddText = ref('');
const providerAddBusy = ref(false);
async function toggleAddProvider() {
    providerAddOpen.value = !providerAddOpen.value;
    if (providerAddOpen.value && !providerAddText.value) {
        try {
            const text = String(await window.kamucl.invoke('app:readClipboard') ?? '');
            if (looksLikeProviderSource(text)) providerAddText.value = text.trim();
        } catch {
            /* 剪贴板不可读就留空手填 */
        }
    }
    if (providerAddOpen.value) void nextTick(() => providerAddInput.value?.focus());
}
async function submitAddProvider() {
    const text = providerAddText.value.trim();
    if (!text || providerAddBusy.value) return;
    if (!looksLikeProviderSource(text)) {
        toast('这不是有效的皮肤站地址；请输入 API 地址（如 littleskin.cn/api/yggdrasil）', 'error');
        return;
    }
    providerAddBusy.value = true;
    try {
        await addProviderAndLogin({ kind: 'text', value: text });
        providerAddOpen.value = false;
        providerAddText.value = '';
    } finally {
        providerAddBusy.value = false;
    }
}

async function onRemoveProvider(provider: YggdrasilProvider) {
    if (removingProviderIds.value.has(provider.id)) return;
    removingProviderIds.value.add(provider.id);
    try {
        providers.value = await removeYggdrasilProvider(provider.id);
        if (yggLogin.providerId === provider.id) yggLogin.providerId = providers.value[0]?.id ?? '';
        toast(`已删除提供商 ${provider.name}`, 'success');
    } catch (e) {
        toast('删除提供商失败：' + errText(e), 'error');
    } finally {
        removingProviderIds.value.delete(provider.id);
    }
}

async function checkYggdrasilRuntime() {
    if (checkingRuntime.value) return;
    checkingRuntime.value = true;
    try {
        const runtime = await prepareYggdrasilRuntime();
        toast(
            `authlib-injector ${runtime.version}（构建 ${runtime.buildNumber}）校验通过 · ${runtime.sha256.slice(0, 12)}…`,
            'success'
        );
    } catch (e) {
        toast('外置登录运行组件准备失败：' + errText(e), 'error');
    } finally {
        checkingRuntime.value = false;
    }
}

async function finishYggLogin(result: YggdrasilLoginResult) {
    if (result.status === 'select-profile') {
        Object.assign(profileModal, {
            open: true,
            challengeId: result.challengeId,
            providerName: result.providerName,
            profiles: result.profiles,
            selectedId: result.profiles[0]?.id ?? '',
            error: '',
            busy: false
        });
        return;
    }
    yggLogin.password = '';
    await refreshAccounts();
    toast(`外置登录成功，欢迎 ${result.account.username}`, 'success');
}

async function onYggLogin() {
    if (yggLogin.busy) return;
    yggLogin.error = '';
    if (!yggLogin.providerId) {
        yggLogin.error = '请先添加并选择认证提供商';
        return;
    }
    if (!yggLogin.identifier.trim() || !yggLogin.password) {
        yggLogin.error = '请输入账号和密码';
        return;
    }
    yggLogin.busy = true;
    try {
        await finishYggLogin(
            await loginYggdrasil(yggLogin.providerId, yggLogin.identifier, yggLogin.password)
        );
    } catch (e) {
        yggLogin.error = '外置登录失败：' + errText(e);
        toast(yggLogin.error, 'error');
    } finally {
        yggLogin.busy = false;
    }
}

async function confirmProfile() {
    if (!profileModal.selectedId || profileModal.busy) return;
    profileModal.error = '';
    profileModal.busy = true;
    try {
        const account = await selectYggdrasilProfile(
            profileModal.challengeId,
            profileModal.selectedId
        );
        profileModal.open = false;
        yggLogin.password = '';
        await refreshAccounts();
        toast(`已选择角色 ${account.username}`, 'success');
    } catch (e) {
        profileModal.error = '角色选择失败：' + errText(e);
        toast(profileModal.error, 'error');
    } finally {
        profileModal.busy = false;
    }
}

async function onRefreshAccount(account: Account) {
    if (refreshingIds.value.has(account.id)) return;
    refreshingIds.value.add(account.id);
    try {
        await refreshAccount(account.id);
        await refreshAccounts();
        toast(`${account.username} 的会话有效`, 'success');
    } catch (e) {
        toast('会话刷新失败：' + errText(e), 'error');
    } finally {
        refreshingIds.value.delete(account.id);
    }
}

function accountTypeLabel(account: Account): string {
    if (account.type === 'microsoft') return '微软正版';
    if (account.type === 'yggdrasil') return `外置 · ${account.providerName ?? '未知提供商'}`;
    return '离线';
}

onMounted(() => {
    void getSystemInfo()
        .then((info) => {
            credentialsPersistent.value = info.credentialStorage?.persistent ?? null;
            credentialNotice.value =
                info.credentialStorage?.message ?? '无法确认当前系统的安全存储状态。';
        })
        .catch(() => {
            credentialNotice.value = '无法获取当前系统的安全存储状态。';
        });
    void loadProviders();
    store.yggdrasilImportHandler = addProviderAndLogin;
    if (store.pendingYggdrasilImport) {
        const pending = store.pendingYggdrasilImport;
        store.pendingYggdrasilImport = null;
        void addProviderAndLogin(pending);
    }
    offMsDone = onMsLoginDone(async (result) => {
        if (!ms.open) return;
        ms.open = false;
        ms.waiting = false;
        ms.info = null;
        const account = result?.account ?? null;
        if (account) {
            await refreshAccounts();
            toast(`登录成功，欢迎 ${account.username}`, 'success');
        } else if (result?.error) {
            // 具体失败步骤与原因（设备码/轮询/XBL/XSTS/MC 登录/拥有权/档案），可被查日志诊断
            toast(`微软登录失败：${result.error}`, 'error');
        } else {
            toast('微软登录已取消', 'info');
        }
    });
});

onUnmounted(() => {
    offMsDone?.();
    store.yggdrasilImportHandler = null;
    yggLogin.password = '';
});

// ---------------- 账号卡片 ----------------
const removingIds = ref(new Set<string>());
const selectingIds = ref(new Set<string>());

async function onSelect(acc: Account) {
    if (store.selectedAccount?.id === acc.id || selectingIds.value.has(acc.id)) return;
    selectingIds.value.add(acc.id);
    try {
        store.selectedAccount = await selectAccount(acc.id);
    } catch (e) {
        toast('切换账号失败：' + errText(e), 'error');
    } finally {
        selectingIds.value.delete(acc.id);
    }
}

/** 删除账号/提供商前先经 ConfirmModal 二次确认（破坏性操作） */
const removeTarget = ref<null | { kind: 'account'; acc: Account } | { kind: 'provider'; provider: YggdrasilProvider }>(null);
function requestRemove(acc: Account) {
    removeTarget.value = { kind: 'account', acc };
}
function requestRemoveProvider(provider: YggdrasilProvider) {
    removeTarget.value = { kind: 'provider', provider };
}
async function confirmRemove() {
    const t = removeTarget.value;
    if (!t) return;
    if (t.kind === 'account') await onRemove(t.acc);
    else await onRemoveProvider(t.provider);
    removeTarget.value = null;
}

async function onRemove(acc: Account) {
    if (removingIds.value.has(acc.id)) return;
    removingIds.value.add(acc.id);
    try {
        store.accounts = await removeAccount(acc.id);
        if (store.selectedAccount?.id === acc.id) {
            store.selectedAccount = await getSelectedAccount();
        }
        toast(`已删除账号 ${acc.username}`, 'success');
    } catch (e) {
        toast('删除失败：' + errText(e), 'error');
    } finally {
        removingIds.value.delete(acc.id);
    }
}
</script>

<template>
    <div class="page page--form">
        <!-- 返回 + 标题 -->
        <div class="acc-top">
            <button class="back-btn" @click="store.currentView = 'home'">
                <!-- 手绘返回箭头 → UiGlyph（横向 H 收编；重复手绘 SVG 收敛到统一矢量语言） -->
                <UiGlyph name="arrow-left" :size="15" />
                返回首页
            </button>
            <div class="page-head">
                <h1 class="page-title">账号</h1>
                <p class="page-sub">管理微软正版、离线与外置 Yggdrasil 账号</p>
            </div>
        </div>

        <div v-if="credentialNotice" class="status-strip credential-status" role="status">
            <UiGlyph name="check" :size="14" />
            <span>{{ credentialNotice }}</span>
        </div>
        <!-- 添加账号 -->
        <div class="card">
            <h3 class="section-title">添加账号</h3>
            <!-- 三种登录方式切换 → TabPills（横向 C 收编；每颗独立边框药丸，窄窗自动换行） -->
            <TabPills v-model="accountMode" :items="accountModeItems" aria-label="账号类型" />

            <div v-if="accountMode === 'microsoft'" class="account-mode-panel">
                <!-- 文字分组：说明只在需要时出现，且收进带背景的提示块，不再两三段小字散铺在卡片上
                     （UX 准则「小字最好要少，尽量给元素加上背景 UI」）。 -->
                <p class="muted mode-description">
                    通过微软设备代码完成正版授权，WUHUICL 不会接触你的微软密码。
                </p>
                <button class="btn btn-gold ms-btn" :disabled="ms.starting" @click="beginMsLogin">
                    <span v-if="ms.starting" class="spin"></span>
                    <svg v-else viewBox="0 0 24 24" width="15" height="15" fill="currentColor">
                        <path
                            d="M3 3h8.5v8.5H3zM12.5 3H21v8.5h-8.5zM3 12.5h8.5V21H3zM12.5 12.5H21V21h-8.5z"
                        />
                    </svg>
                    {{ ms.starting ? '正在获取登录码…' : '开始微软登录' }}
                </button>
                <!-- 安全说明降级为按钮下方的辅助条（有背景 UI，不与正文抢注意力） -->
                <p class="acc-note">
                    <UiGlyph name="check" :size="13" />
                    SSL 证书验证已启用：校验证书链、域名及有效期，异常时终止登录
                </p>
            </div>

            <div v-else-if="accountMode === 'offline'" class="account-mode-panel add-row">
                <label class="add-input-label" for="offline-account-name">离线账号用户名</label>
                <div class="add-input-wrap">
                    <input
                        id="offline-account-name"
                        v-model="newName"
                        class="input"
                        :class="{ 'input-error': nameError }"
                        :aria-invalid="!!nameError"
                        :aria-describedby="nameError ? 'offline-account-name-error' : undefined"
                        placeholder="离线账号用户名（3-16 位字母数字下划线）"
                        maxlength="16"
                        @keyup.enter="onAddOffline"
                    />
                    <p v-if="nameError" id="offline-account-name-error" class="field-error" role="alert">
                        {{ nameError }}
                    </p>
                </div>
                <button
                    class="btn btn-gold add-btn"
                    :disabled="adding || !newName || !!nameError"
                    @click="onAddOffline"
                >
                    {{ adding ? '添加中…' : '添加离线账号' }}
                </button>
            </div>

            <div v-else class="account-mode-panel ygg-panel">
                <div class="provider-head">
                    <div>
                        <strong>认证提供商</strong>
                        <p class="muted mode-description">
                            可输入 API Root，或把皮肤站卡片、URL、JSON/TXT 配置拖到窗口。
                        </p>
                    </div>
                    <div class="provider-head-actions">
                        <button
                            class="btn btn-ghost btn-sm"
                            :disabled="checkingRuntime"
                            @click="checkYggdrasilRuntime"
                        >
                            {{ checkingRuntime ? '校验中…' : '检查运行组件' }}
                        </button>
                        <button
                            class="btn btn-ghost btn-sm"
                            :class="{ open: providerAddOpen }"
                            @click="toggleAddProvider"
                        >
                            添加提供商
                        </button>
                    </div>
                </div>
                <div v-if="providerAddOpen" class="provider-add-row">
                    <input
                        ref="providerAddInput"
                        v-model="providerAddText"
                        class="input"
                        placeholder="输入皮肤站 API 地址，如 littleskin.cn/api/yggdrasil"
                        @keyup.enter="submitAddProvider"
                        @keyup.esc="providerAddOpen = false"
                    />
                    <button
                        class="btn btn-gold btn-sm"
                        :disabled="providerAddBusy || !providerAddText.trim()"
                        @click="submitAddProvider"
                    >
                        {{ providerAddBusy ? '识别中…' : '添加并登录' }}
                    </button>
                </div>
                <div v-if="providers.length" class="provider-list">
                    <div v-for="provider in providers" :key="provider.id" class="provider-item">
                        <img
                            v-if="providerIconUrl(provider)"
                            :src="providerIconUrl(provider)"
                            class="provider-logo"
                            :alt="provider.name"
                        />
                        <div>
                            <strong>{{ provider.name }}</strong>
                            <span v-if="provider.insecure" class="tag tag-danger">HTTP 不安全</span>
                            <p class="muted provider-url" :title="provider.apiRoot">
                                {{ provider.apiRoot }}
                            </p>
                        </div>
                        <button
                            v-if="!provider.builtin"
                            class="btn btn-danger btn-sm"
                            :disabled="removingProviderIds.has(provider.id)"
                            @click="requestRemoveProvider(provider)"
                        >
                            删除
                        </button>
                    </div>
                </div>
                <div v-else class="provider-empty">
                    LittleSkin 已内置，直接在下方输入账号密码登录；其他皮肤站可把卡片或 API
                    地址拖到窗口，或点"添加提供商"。
                </div>

                <div class="ygg-login-grid">
                    <!-- 原生 select → SelectMenu（横向 G 收编；label 换 div：label 包按钮会让点击行为歧义） -->
                    <div class="ygg-field">
                        <span>提供商</span>
                        <SelectMenu
                            v-model="yggLogin.providerId"
                            :options="providerOptions"
                            :disabled="!providers.length"
                            placeholder="请选择提供商"
                        />
                    </div>
                    <label>
                        <span>账号或邮箱</span>
                        <input
                            ref="identifierInput"
                            v-model="yggLogin.identifier"
                            class="input"
                            autocomplete="username"
                            :aria-invalid="!!yggLogin.error"
                            :aria-describedby="yggLogin.error ? 'ygg-login-error' : undefined"
                            @input="yggLogin.error = ''"
                        />
                    </label>
                    <label>
                        <span>密码</span>
                        <input
                            v-model="yggLogin.password"
                            class="input"
                            type="password"
                            autocomplete="current-password"
                            :aria-invalid="!!yggLogin.error"
                            :aria-describedby="yggLogin.error ? 'ygg-login-error' : undefined"
                            @input="yggLogin.error = ''"
                            @keyup.enter="onYggLogin"
                        />
                    </label>
                    <button
                        class="btn btn-gold ygg-login-btn"
                        :disabled="yggLogin.busy || !providers.length"
                        @click="onYggLogin"
                    >
                        {{ yggLogin.busy ? '正在认证…' : '登录' }}
                    </button>
                </div>
                <p v-if="yggLogin.error" id="ygg-login-error" class="field-error" role="alert">
                    {{ yggLogin.error }}
                </p>
                <div class="ygg-links">
                    <a
                        v-if="selectedProviderRegisterUrl"
                        :href="selectedProviderRegisterUrl"
                        target="_blank"
                        rel="noopener"
                        class="ygg-link"
                        @click.prevent="openExternal(selectedProviderRegisterUrl)"
                    >
                        在 {{ selectedProvider?.name ?? '皮肤站' }} 注册账号
                    </a>
                    <a
                        v-if="selectedProviderHomepage"
                        :href="selectedProviderHomepage"
                        target="_blank"
                        rel="noopener"
                        class="ygg-link"
                        @click.prevent="openExternal(selectedProviderHomepage)"
                    >
                        打开皮肤站主页
                    </a>
                </div>
                <p class="security-note">{{ securityNote }}</p>
            </div>
        </div>

        <!-- 账号列表 -->
        <div class="card">
            <h3 class="section-title">我的账号（{{ store.accounts.length }}）</h3>
            <!-- 空态 → EmptyState（横向 B 收编；说明这里放什么 + 指引怎么填） -->
            <EmptyState
                v-if="!store.accounts.length"
                title="还没有账号"
                description="先在上方添加一个离线账号，或登录微软正版账号吧。"
                class="list-empty"
                compact
            />
            <div v-else class="account-list">
                <div
                    v-for="acc in store.accounts"
                    :key="acc.id"
                    class="account-row"
                    :class="{ selected: store.selectedAccount?.id === acc.id }"
                    role="group"
                    tabindex="0"
                    :aria-label="`账号 ${acc.username}，按回车使用`"
                    :aria-current="store.selectedAccount?.id === acc.id ? 'true' : undefined"
                    @click="onSelect(acc)"
                    @keydown.enter.prevent="onSelect(acc)"
                    @keydown.space.prevent="onSelect(acc)"
                >
                    <Avatar :account="acc" :size="42" />
                    <div class="account-meta">
                        <div class="account-name">
                            {{ acc.username }}
                            <span
                                class="tag"
                                :class="
                                    acc.type === 'microsoft'
                                        ? 'tag-gold'
                                        : acc.type === 'yggdrasil'
                                          ? 'tag-cyan'
                                          : ''
                                "
                            >
                                {{ accountTypeLabel(acc) }}
                            </span>
                        </div>
                        <span class="muted uuid">{{ acc.uuid.slice(0, 8) }}</span>
                    </div>
                    <span v-if="store.selectedAccount?.id === acc.id" class="selected-badge"
                        >使用中</span
                    >
                    <span v-else-if="selectingIds.has(acc.id)" class="spin"></span>
                    <button
                        v-if="acc.type === 'yggdrasil'"
                        class="btn btn-ghost btn-sm"
                        :disabled="refreshingIds.has(acc.id)"
                        @click.stop="onRefreshAccount(acc)"
                    >
                        {{ refreshingIds.has(acc.id) ? '验证中…' : '验证会话' }}
                    </button>
                    <button
                        class="btn btn-danger btn-sm remove-btn"
                        :disabled="removingIds.has(acc.id)"
                        @click.stop="requestRemove(acc)"
                    >
                        {{ removingIds.has(acc.id) ? '删除中…' : '删除' }}
                    </button>
                </div>
            </div>
        </div>

        <!-- 微软登录模态框 -->
        <AppModal :open="ms.open" title="微软账号登录" @close="cancelMsLogin">
            <p class="muted ms-tip">
                请在浏览器中打开验证地址，输入下方代码完成授权。登录成功后本窗口会自动关闭。
            </p>

            <button class="user-code" title="点击复制" @click="copyCode">
                {{ ms.info?.userCode }}
            </button>
            <p v-if="ms.autoCopied" class="copy-hint copied">
                <svg
                    viewBox="0 0 24 24"
                    width="12"
                    height="12"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.7"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                >
                    <path d="M20 6 9 17l-5-5" />
                </svg>
                已自动复制到剪贴板，到验证页直接粘贴即可
            </p>
            <p v-else class="muted copy-hint">点击代码即可复制</p>

            <div class="ms-uri-row">
                <input class="input" :value="ms.info?.verificationUri" readonly />
                <button class="btn btn-gold" @click="openVerifyPage">打开验证页面</button>
            </div>

            <div v-if="ms.waiting" class="ms-waiting">
                <span class="spin"></span>
                <span class="muted">正在等待授权完成…</span>
            </div>

            <template #actions>
                <button class="btn btn-ghost" @click="cancelMsLogin">取消登录</button>
            </template>
        </AppModal>

        <!-- 多角色选择 -->
        <AppModal
            :open="profileModal.open"
            :title="`选择 ${profileModal.providerName} 角色`"
            :busy="profileModal.busy"
            @close="profileModal.open = false"
        >
            <p class="muted ms-tip">此账号拥有多个角色，请选择本次要保存并启动的角色。</p>
            <div class="profile-options">
                <label
                    v-for="profile in profileModal.profiles"
                    :key="profile.id"
                    :class="{ selected: profileModal.selectedId === profile.id }"
                >
                    <input
                        v-model="profileModal.selectedId"
                        type="radio"
                        :value="profile.id"
                        @change="profileModal.error = ''"
                    />
                    <span>{{ profile.name }}</span>
                    <code>{{ profile.id.slice(0, 8) }}</code>
                </label>
            </div>
            <p v-if="profileModal.error" class="field-error" role="alert">
                {{ profileModal.error }}
            </p>
            <template #actions>
                <button class="btn btn-ghost" :disabled="profileModal.busy" @click="profileModal.open = false">
                    取消
                </button>
                <button
                    class="btn btn-gold"
                    :disabled="profileModal.busy"
                    @click="confirmProfile"
                >
                    {{ profileModal.busy ? '正在选择…' : '使用此角色' }}
                </button>
            </template>
        </AppModal>

        <!-- 拖入皮肤站卡片直登 -->
        <AppModal
            :open="dragLogin.open && !!dragLogin.provider"
            :title="dragLogin.provider ? `登录 ${dragLogin.provider.name}` : '外置登录'"
            size="lg"
            :busy="dragLogin.busy"
            @close="dragLogin.open = false"
        >
            <div class="provider-preview drag-provider-info">
                <div>
                    <span>皮肤站</span>
                    <strong>{{ dragLogin.provider?.name }}</strong>
                </div>
                <div>
                    <span>API Root</span>
                    <code>{{ dragLogin.provider?.apiRoot }}</code>
                </div>
            </div>
            <form
                id="drag-login-form"
                class="drag-login-form"
                @submit.prevent="onDragLogin"
            >
                <label>
                    <span>账号或邮箱</span>
                    <input
                        ref="dragIdentifierInput"
                        v-model="dragLogin.identifier"
                        class="input"
                        autocomplete="username"
                        data-modal-initial-focus
                        :aria-invalid="!!dragLogin.error"
                        :aria-describedby="dragLogin.error ? 'drag-login-error' : undefined"
                        @input="dragLogin.error = ''"
                    />
                </label>
                <label>
                    <span>密码</span>
                    <input
                        v-model="dragLogin.password"
                        class="input"
                        type="password"
                        autocomplete="current-password"
                        :aria-invalid="!!dragLogin.error"
                        :aria-describedby="dragLogin.error ? 'drag-login-error' : undefined"
                        @input="dragLogin.error = ''"
                    />
                </label>
                <p v-if="dragLogin.error" id="drag-login-error" class="field-error" role="alert">
                    {{ dragLogin.error }}
                </p>
            </form>
            <template #actions>
                <button
                    type="button"
                    class="btn btn-ghost"
                    :disabled="dragLogin.busy"
                    @click="dragLogin.open = false"
                >
                    取消
                </button>
                <button
                    type="submit"
                    form="drag-login-form"
                    class="btn btn-gold"
                    :disabled="dragLogin.busy"
                >
                    {{ dragLogin.busy ? '正在登录…' : '登录' }}
                </button>
            </template>
        </AppModal>
    </div>
    <ConfirmModal
        :open="!!removeTarget"
        :title="removeTarget?.kind === 'account' ? '删除账号' : '删除外置登录提供商'"
        :message="
            removeTarget == null
                ? ''
                : removeTarget.kind === 'account'
                  ? `确定要删除账号「${removeTarget.acc.username}」吗？删除后可用同一方式重新添加。`
                  : `确定要删除提供商「${removeTarget.provider.name}」吗？使用该提供商登录的账号将无法再验证会话。`
        "
        confirm-text="删除"
        :busy="
            removeTarget
                ? removeTarget.kind === 'account'
                    ? removingIds.has(removeTarget.acc.id)
                    : removingProviderIds.has(removeTarget.provider.id)
                : false
        "
        @confirm="confirmRemove"
        @cancel="removeTarget = null"
    />
</template>

<style scoped>
/* 页面骨架与宽度由全局 .page.page--form 提供（UI_SYSTEM.md §4） */

.credential-status {
    margin-bottom: 0;
    color: var(--text-dim);
}
.credential-status svg {
    flex: none;
    color: var(--ok);
}

.acc-top {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
}
.back-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    align-self: flex-start;
    /* 用户实测：返回按钮「没有背景」，看起来像一行漂浮的文字。
       按 UX 准则「避免让文字光秃秃地立在那里」补成带边框+底的药丸，
       与全站其它返回入口同族（accent 只在 hover 时点亮）。 */
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--card-2);
    color: var(--text-dim);
    font-size: var(--text-sm);
    font-family: inherit;
    cursor: pointer;
    transition:
        background var(--motion-fast) var(--ease-out),
        border-color var(--motion-fast) var(--ease-out),
        color var(--motion-fast) var(--ease-out);
}
.back-btn:hover {
    border-color: color-mix(in srgb, var(--accent) 40%, var(--border));
    background: var(--hover);
    color: var(--accent-2);
}
.back-btn svg {
    width: 15px;
    height: 15px;
}

.section-title {
    font-size: var(--text-sm);
    font-weight: 700;
    margin: 0 0 var(--space-3);
    line-height: 1.5;
}

/* 账号方式切换已收编 TabPills（UI_SYSTEM §5），自绘胶囊样式删除（新旧逻辑不并存） */
.account-mode-panel {
    margin-top: var(--space-4);
}
.mode-description {
    margin-bottom: var(--space-3);
    font-size: var(--text-xs);
    line-height: 1.6;
}
/* 安全说明条：小字落在自己的底色里，不再与正文小字连成一片散铺文字 */
.acc-note {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    margin: var(--space-3) 0 0;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-sm);
    background: var(--card-2);
    color: var(--text-dim);
    font-size: var(--text-xs);
    line-height: 1.5;
}
.acc-note :deep(svg) {
    flex: none;
    color: var(--accent);
}

/* 添加账号 */
.add-row {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
}
.add-input-label {
    display: flex;
    align-items: center;
    align-self: flex-start;
    min-height: var(--ctl-h);
    flex-shrink: 0;
    color: var(--text-dim);
    font-size: var(--text-xs);
    line-height: 1.5;
}
.add-input-wrap {
    flex: 1;
    min-width: 0;
}
.input-error {
    border-color: var(--danger);
}
.field-error {
    margin-top: var(--space-2);
    font-size: var(--text-xs);
    color: var(--danger);
}
.add-btn,
.ms-btn {
    flex-shrink: 0;
}
.ygg-panel {
    display: grid;
    gap: var(--space-4);
}
.provider-head,
.provider-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-3);
}
.provider-item > div:first-of-type {
    flex: 1;
    min-width: 0;
}
.provider-logo {
    width: 36px;
    height: 36px;
    flex-shrink: 0;
    border-radius: var(--radius-sm);
    object-fit: cover;
    background: var(--surface-solid);
}
.provider-head-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-2);
}
/* 「添加提供商」展开态：内描边指示（原内联 style hack 收进类，样式单一来源） */
.provider-head-actions .btn.open {
    box-shadow: inset 0 0 0 1px var(--accent);
}
.provider-add-row {
    display: flex;
    gap: var(--space-2);
}
.provider-add-row .input {
    flex: 1;
    min-width: 0;
}
.provider-head .mode-description {
    margin: var(--space-1) 0 0;
}
.provider-list {
    display: grid;
    gap: var(--space-2);
}
.provider-item {
    min-height: var(--row-h);
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card-2);
}
/* 行 hover 统一规则（GameView .installed-row「整组苏醒」定型，横向 F 补齐）：
   行已有 card-2 底，hover 用同色叠加避免盖掉底色；删除按钮整组苏醒
   （btn-danger 保留危险配色，仅边框提亮，避免行 hover 抹掉状态语义） */
.provider-item:hover,
.provider-item:focus-within {
    background: linear-gradient(var(--hover), var(--hover)), var(--card-2);
}
.provider-item:hover .btn-danger:not(:disabled),
.provider-item:focus-within .btn-danger:not(:disabled) {
    border-color: var(--border-strong);
}
.provider-item strong {
    margin-right: var(--space-2);
    font-size: var(--text-sm);
}
.provider-url {
    max-width: 520px;
    margin-top: var(--space-1);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font:
        var(--text-xs) 'Cascadia Code',
        Consolas,
        monospace;
}
.provider-empty {
    padding: var(--space-3);
    border: 1px dashed var(--border);
    border-radius: var(--radius-sm);
    color: var(--text-dim);
    font-size: var(--text-xs);
    text-align: center;
}
.ygg-login-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-3);
}
.ygg-login-grid label {
    display: grid;
    gap: var(--space-2);
    color: var(--text-dim);
    font-size: var(--text-xs);
}
/* 提供商字段（原 label>select 结构改 div+SelectMenu）：独占整行，字段排版与 label 一致 */
.ygg-login-grid .ygg-field {
    grid-column: 1 / -1;
    display: grid;
    gap: var(--space-2);
    color: var(--text-dim);
    font-size: var(--text-xs);
}
.ygg-login-btn {
    align-self: end;
    min-height: var(--ctl-h);
}
.security-note {
    color: var(--ok);
    font-size: var(--text-xs);
}
.drag-provider-info {
    margin: 0 0 var(--space-3);
}
.drag-login-form {
    display: grid;
    gap: var(--space-3);
}
.drag-login-form label {
    display: grid;
    gap: var(--space-1);
    font-size: var(--text-xs);
    color: var(--text-dim);
}
.ygg-links {
    display: flex;
    gap: var(--space-4);
    flex-wrap: wrap;
}
.ygg-link {
    color: var(--accent-2);
    font-size: var(--text-xs);
    text-decoration: none;
}
.ygg-link:hover {
    text-decoration: underline;
}

/* 账号列表 */
.list-empty {
    padding: var(--space-6) var(--space-4);
}
.account-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
}
.account-row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--row-h);
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card-2);
    cursor: pointer;
    transition:
        border-color var(--motion-fast) var(--ease-out),
        background var(--motion-fast) var(--ease-out);
}
/* 行 hover 统一规则（GameView .installed-row「整组苏醒」定型）：行背景 var(--hover) 同色叠加，
 * 不做位移；「验证会话」按钮整组苏醒，删除按钮（danger）仅边框提亮保留状态语义；
 * 选中态（accent-soft + accent 边）优先级更高，hover 不覆盖选中底色 */
.account-row:hover:not(.selected),
.account-row:focus-within:not(.selected) {
    background: linear-gradient(var(--hover), var(--hover)), var(--card-2);
}
.account-row:hover .btn-ghost:not(:disabled),
.account-row:focus-within .btn-ghost:not(:disabled) {
    background: var(--card-2);
    border-color: var(--border-strong);
    color: var(--text);
}
.account-row:hover .btn-danger:not(:disabled),
.account-row:focus-within .btn-danger:not(:disabled) {
    border-color: var(--border-strong);
}
.account-row.selected {
    border-color: var(--accent);
    background: var(--accent-soft);
}
.avatar {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: var(--text-lg);
    font-weight: 800;
    color: var(--on-accent);
    background: var(--accent-grad);
    flex-shrink: 0;
}
.account-meta {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    flex: 1;
}
.account-name {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-weight: 600;
    overflow: hidden;
    white-space: nowrap;
}
.uuid {
    font-size: var(--text-xs);
    font-family: 'Cascadia Code', Consolas, monospace;
}
.selected-badge {
    display: inline-flex;
    align-items: center;
    font-size: var(--text-xs);
    color: var(--accent);
    flex-shrink: 0;
}
.remove-btn {
    flex-shrink: 0;
}

/* 微软登录模态框 */
:global(.modal[aria-label='微软账号登录']) {
    text-align: center;
}
:global(
    .modal[aria-label='微软账号登录'] > .modal-title,
    .modal[aria-label$=' 角色'] > .modal-title,
    .modal--lg[aria-label^='登录 '] > .modal-title
) {
    font-size: var(--text-lg);
    font-weight: 700;
    margin: 0 0 var(--space-3);
}
.ms-tip {
    font-size: var(--text-sm);
    line-height: 1.6;
}
.user-code {
    margin: var(--space-4) auto var(--space-2);
    padding: var(--space-4) var(--space-5);
    border: 1px dashed var(--accent);
    border-radius: var(--radius-md);
    background: var(--accent-soft);
    color: var(--accent-2);
    font-family: 'Cascadia Code', Consolas, monospace;
    font-size: var(--text-2xl);
    font-weight: 700;
    letter-spacing: 4px;
    cursor: pointer;
    transition: background var(--motion-fast) var(--ease-out);
}
.user-code:hover {
    background: color-mix(in srgb, var(--accent) 22%, transparent);
}
.copy-hint {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-1);
    font-size: var(--text-xs);
    margin-bottom: var(--space-4);
}
.copy-hint.copied {
    color: var(--ok);
}
.ms-uri-row {
    display: flex;
    gap: var(--space-3);
}
.ms-uri-row .input {
    flex: 1;
    min-width: 0;
    font-size: var(--text-sm);
}
.ms-uri-row .btn {
    flex-shrink: 0;
}
.ms-waiting {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    margin-top: var(--space-4);
}
.modal-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-3);
    margin-top: var(--space-5);
}
.provider-preview {
    display: grid;
    gap: var(--space-2);
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card-2);
}
.provider-preview > div {
    display: grid;
    grid-template-columns: 108px minmax(0, 1fr);
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-xs);
}
.provider-preview span {
    color: var(--text-dim);
}
.provider-preview code,
.profile-options code {
    overflow-wrap: anywhere;
    color: var(--text);
    font:
        var(--text-xs) 'Cascadia Code',
        Consolas,
        monospace;
}
.profile-options {
    display: grid;
    gap: var(--space-2);
    margin-top: var(--space-4);
}
.profile-options label {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--row-h);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card-2);
    cursor: pointer;
}
.profile-options label.selected {
    border-color: var(--accent);
    background: var(--accent-soft);
}

@media (max-width: 680px) {
    .ygg-login-grid {
        grid-template-columns: 1fr;
    }
    .ygg-login-grid .ygg-field {
        grid-column: auto;
    }
    .add-row {
        flex-direction: column;
    }
    .add-input-label {
        min-height: 0;
    }
    .add-btn {
        width: 100%;
    }
}
</style>
