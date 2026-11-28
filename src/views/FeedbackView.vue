<script setup lang="ts">
// FeedbackView.vue — 「反馈与建议」：公开板 + 匿名私信 + 提交。
// 数据走 feedbackApi（Rust feedback.rs → wuhuicl.voxdev.top）。
// 结构对齐现有视图：page-head / card / tag / btn / empty / AppModal，颜色只用主题令牌。
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { toast } from '../store';
import { managedImageUrl } from '../managedAssets';
import SelectMenu from '../components/SelectMenu.vue';
import AppModal from '../components/AppModal.vue';
import ConfirmModal from '../components/ConfirmModal.vue';
import TabPills from '../components/TabPills.vue';
import EmptyState from '../components/EmptyState.vue';
import ContentSkeleton from '../components/ContentSkeleton.vue';
import UiGlyph from '../components/UiGlyph.vue';
import {
    fbAttachment,
    fbPickFiles,
    fbIssueComment,
    fbIssueDelete,
    fbIssueGet,
    fbIssueRetract,
    fbIssuesList,
    fbLogin,
    fbLoginCancel,
    fbLogout,
    fbMeta,
    fbTicketDelete,
    fbTicketDetail,
    fbTicketReply,
    fbTicketRetract,
    fbTicketSubmit,
    fbTicketViewed,
    fbTicketsList,
    fbTicketsPoll,
    fbIssueSubmit,
    fbLogsPreview,
    fbProfile,
    fbSetNick,
    fbSetAvatar,
    fbOpenWeb,
    type FBComment,
    type FBProfile,
    type FBIssueDetail,
    type FBIssueRow,
    type FBTicketDetail,
    type FBTicketLocal
} from '../feedbackApi';

type Tab = 'board' | 'tickets';
const tab = ref<Tab>('board');

// ---------------- 元信息 / 登录 ----------------
const meta = ref<Awaited<ReturnType<typeof fbMeta>> | null>(null);
// 账号档案：UID 是服务端按入站顺序分配的数字号，昵称/头像覆盖都记在服务端账号上。
const profile = ref<FBProfile | null>(null);
const loggedIn = computed(() => !!meta.value?.loggedIn);
const loginBusy = ref(false);
/** 配对码：网页配对页要求用户核对，必须真的显示出来 */
const pairCode = ref('');

async function refreshMeta() {
    try {
        meta.value = await fbMeta();
        // 已登录时顺带取账号档案（UID / 昵称 / 头像版本）；失败不打扰，只是顶栏退回字母头像。
        if (meta.value?.loggedIn) {
            try {
                profile.value = await fbProfile();
            } catch {
                profile.value = null;
            }
        } else {
            profile.value = null;
        }
    } catch (e) {
        toast(`反馈服务暂不可达：${e}`, 'error');
    }
}
async function doLogin() {
    if (loginBusy.value) return;
    loginBusy.value = true;
    pairCode.value = '';
    try {
        const r = await fbLogin();
        pairCode.value = r.code;
        toast('已在浏览器打开授权页，核对配对码后完成登录', 'info');
    } catch (e) {
        loginBusy.value = false;
        pairCode.value = '';
        toast(`登录失败：${e}`, 'error');
    }
}
/** 放弃本次登录：中止后台轮询，立刻回到可操作状态。 */
async function cancelLogin() {
    try {
        await fbLoginCancel();
    } catch {
        /* 取消失败也让前端恢复可操作 */
    }
    loginBusy.value = false;
    pairCode.value = '';
    toast('已取消登录', 'info');
}
async function doLogout() {
    await fbLogout();
    await refreshMeta();
    toast('已退出登录', 'info');
    loadList();
}

// ---------------- 公开板 ----------------
const issues = ref<FBIssueRow[]>([]);
const total = ref(0);
const page = ref(1);
/** 页大小随请求一起下发，并回读服务端实际采用值——两处口径必须同源，否则页数会算错。 */
const SIZE = 20;
const pageSize = ref(SIZE);
const totalPages = computed(() => Math.max(1, Math.ceil(total.value / pageSize.value)));
const filterKind = ref('');
const filterStatus = ref('');
const keyword = ref('');
const mineOnly = ref(false);
const mineFilterLabel = computed(() => {
    if (mineOnly.value) return '查看全部反馈';
    return loggedIn.value ? '只看我的' : '登录后只看我的';
});
const listLoading = ref(false);
const listError = ref('');
const detail = ref<FBIssueDetail | null>(null);
const detailError = ref<{ num: number; message: string } | null>(null);

const kindOptions = computed(() => [
    { value: '', label: '全部类型' },
    ...(meta.value?.kinds || []).map((k) => ({ value: k.key, label: k.name }))
]);
const statusOptions = computed(() => [
    { value: '', label: '全部状态' },
    ...(meta.value?.statuses || []).map((s) => ({ value: s.key, label: s.name }))
]);

async function loadList() {
    listLoading.value = true;
    listError.value = '';
    detailError.value = null;
    try {
        const r = await fbIssuesList({
            kind: filterKind.value,
            status: filterStatus.value,
            q: keyword.value.trim(),
            page: page.value,
            size: SIZE,
            mine: mineOnly.value
        });
        issues.value = r.issues || [];
        total.value = r.total || 0;
        if (r.size) pageSize.value = r.size;
    } catch (e) {
        listError.value = String(e);
        toast(`加载失败：${e}`, 'error');
    } finally {
        listLoading.value = false;
    }
}
function refilter() {
    page.value = 1;
    loadList();
}
function toggleMineFilter() {
    if (!loggedIn.value) {
        showLoginHint.value = true;
        return;
    }
    mineOnly.value = !mineOnly.value;
    refilter();
}
function turnPage(d: number) {
    page.value = Math.max(1, page.value + d);
    loadList();
}
/** 该条反馈是不是我自己提交的（而非只是我评论过）。 */
function isMineIssue(it: FBIssueRow): boolean {
    const uid = meta.value?.identity?.uid;
    return !!uid && it.authorUid === uid;
}

async function openIssue(num: number) {
    detail.value = null;
    detailError.value = null;
    commentErr.value = '';
    try {
        detail.value = await fbIssueGet(num);
    } catch (e) {
        detailError.value = { num, message: String(e) };
        toast(`打开失败：${e}`, 'error');
    }
}
function closeIssue() {
    detail.value = null;
    detailError.value = null;
    loadList();
}

// 评论
const commentText = ref('');
const commentBusy = ref(false);
const commentErr = ref('');
async function sendComment() {
    if (!detail.value) return;
    const text = commentText.value.trim();
    if (!text) return;
    commentBusy.value = true;
    commentErr.value = '';
    try {
        await fbIssueComment({ num: detail.value.num, text });
        commentText.value = '';
        detail.value = await fbIssueGet(detail.value.num);
    } catch (e) {
        commentErr.value = `评论失败：${e}。内容已保留，请重试。`;
        toast(`评论失败：${e}`, 'error');
    } finally {
        commentBusy.value = false;
    }
}
async function retractComment(c: FBComment) {
    if (!detail.value) return;
    pendingConfirm.value = {
        title: '撤回评论',
        message: '撤回后这条评论不再展示，记录仍保留。',
        run: async () => {
            if (!detail.value) return;
            await fbIssueRetract(detail.value.num, c.id);
            detail.value = await fbIssueGet(detail.value.num);
        }
    };
}
// ---------------- 二次确认（复用 ConfirmModal，不再用原生 confirm）----------------
/** 危险操作的统一确认：title/message + 实际执行体。失败原因就地显示，不吞掉。 */
const pendingConfirm = ref<{ title: string; message: string; run: () => Promise<void> } | null>(null);
const confirmBusy = ref(false);
const confirmError = ref('');
async function runPendingConfirm() {
    const p = pendingConfirm.value;
    if (!p) return;
    confirmBusy.value = true;
    confirmError.value = '';
    try {
        await p.run();
        pendingConfirm.value = null;
    } catch (e) {
        // 失败留在弹层里给原因和重试机会，而不是关掉后只闪一句 toast
        confirmError.value = String(e);
    } finally {
        confirmBusy.value = false;
    }
}

async function deleteIssue() {
    if (!detail.value) return;
    const num = detail.value.num;
    pendingConfirm.value = {
        title: '撤回这条反馈',
        message: '撤回后不再展示在列表里，但记录会保留，管理员仍可查阅。',
        run: async () => {
            await fbIssueDelete(num);
            toast('已撤回（记录保留，管理员仍可查阅）', 'success');
            closeIssue();
        }
    };
}

// 附件预览
const attView = ref<{ url: string; name: string; text?: string } | null>(null);
const attBusy = ref('');
async function openAttachment(kind: 'issue' | 'ticket', owner: string | number, fid: string, name: string) {
    attBusy.value = fid;
    try {
        const r = await fbAttachment(kind, String(owner), fid);
        const url = managedImageUrl(r.path);
        const ext = name.toLowerCase().split('.').pop() || '';
        if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp'].includes(ext)) {
            attView.value = { url, name };
        } else {
            // 文本类（日志/崩溃报告）：经 asset 协议读回内容，弹层内滚动展示
            let text = '';
            try {
                const resp = await fetch(url);
                const raw = await resp.text();
                text = raw.length > 200000 ? raw.slice(0, 200000) + '\n…（截断，完整内容见缓存文件）' : raw;
            } catch {
                text = '（无法读取文本内容）';
            }
            attView.value = { url, name, text };
        }
    } catch (e) {
        toast(`附件下载失败：${e}`, 'error');
    } finally {
        attBusy.value = '';
    }
}

// ---------------- 提交 ----------------
const showSubmit = ref(false);
const subKind = ref('');
const subTitle = ref('');
const subBody = ref('');
const subWithLogs = ref(true);
const subFiles = ref<string[]>([]);
const logsPreview = ref<{ name: string; size: number }[]>([]);
const submitBusy = ref(false);
const submitErr = ref('');
const subKindErr = ref('');
const subTitleErr = ref('');
const subBodyErr = ref('');
const subLogsErr = ref('');

function clearSubmitErrors() {
    submitErr.value = '';
    subKindErr.value = '';
    subTitleErr.value = '';
    subBodyErr.value = '';
    subLogsErr.value = '';
}

/**
 * 提交弹层的默认类型：挑一个"不强制附件、不限附件"的中性项，
 * 让用户打开弹层就能直接填标题正文，不必先点一次类型。
 * 早期默认空串，用户填完提交才被拦「请先选择反馈类型」，白失败一次。
 */
function defaultKind(): string {
    const kinds = meta.value?.kinds || [];
    const pref = kinds.find((k) => k.logMode === 'optional' && k.key === 'question');
    if (pref) return pref.key;
    const anyOptional = kinds.find((k) => k.logMode === 'optional');
    if (anyOptional) return anyOptional.key;
    return kinds[0]?.key || '';
}

function openSubmit() {
    if (!loggedIn.value) {
        showLoginHint.value = true;
        return;
    }
    showSubmit.value = true;
    subKind.value = defaultKind();
    subTitle.value = '';
    subBody.value = '';
    subWithLogs.value = true;
    subFiles.value = [];
    clearSubmitErrors();
    fbLogsPreview()
        .then((l) => (logsPreview.value = l))
        .catch(() => (logsPreview.value = []));
}
const currentKind = computed(() => meta.value?.kinds.find((k) => k.key === subKind.value) || null);
function pickKind(k: string) {
    subKind.value = k;
    subKindErr.value = '';
    subLogsErr.value = '';
    if (k === 'suggestion') subWithLogs.value = false;
}
async function addFile() {
    const paths = await fbPickFiles();
    for (const p of paths) {
        if (!subFiles.value.includes(p)) subFiles.value.push(p);
    }
    if (paths.length) subLogsErr.value = '';
}
/**
 * 拖入附件（UX 准则：拖拽 > 选择，同一入口两种来源）。
 * 拖放区自己吃掉 drop 事件，避免冒泡到 App 的全局导入流程把日志当整合包处理。
 */
const dropHover = ref(false);
function onAttDrop(e: DragEvent) {
    dropHover.value = false;
    e.preventDefault();
    e.stopPropagation();
    const files = Array.from(e.dataTransfer?.files ?? []);
    for (const f of files) {
        const p = window.kamucl.getFilePath(f);
        if (p && !subFiles.value.includes(p)) subFiles.value.push(p);
    }
    if (files.length) subLogsErr.value = '';
    if (!files.length) toast('没有识别到文件，可以改用「选择文件」', 'info');
}
function onAttDragOver(e: DragEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    dropHover.value = true;
}
function onAttDragLeave(e: DragEvent) {
    e.stopPropagation();
    // 只在自己身上离开才复位，进子元素不算
    if (e.target === e.currentTarget) dropHover.value = false;
}
async function doSubmit() {
    clearSubmitErrors();
    if (!subKind.value) {
        subKindErr.value = '请先选择反馈类型';
        return;
    }
    if (!subTitle.value.trim()) {
        subTitleErr.value = '请填写标题';
        return;
    }
    if (!subBody.value.trim()) {
        subBodyErr.value = '请填写详细描述';
        return;
    }
    const kd = currentKind.value;
    if (kd?.logMode === 'required' && !subWithLogs.value && subFiles.value.length === 0) {
        subLogsErr.value = `「${kd.name}」类型必须附带游戏日志`;
        return;
    }
    if (kd?.logMode === 'none' && (subFiles.value.length > 0 || subWithLogs.value)) {
        subLogsErr.value = `「${kd.name}」类型不需要附件`;
        return;
    }
    submitBusy.value = true;
    try {
        const r = await fbIssueSubmit({
            title: subTitle.value.trim(),
            body: subBody.value.trim(),
            kind: subKind.value,
            withLogs: subWithLogs.value,
            files: subFiles.value
        });
        showSubmit.value = false;
        toast(`已发布 #${r.num}`, 'success');
        page.value = 1;
        await loadList();
        openIssue(r.num);
    } catch (e) {
        submitErr.value = `发布失败：${e}。已保留填写内容，请检查后重试。`;
    } finally {
        submitBusy.value = false;
    }
}

// ---------------- 匿名私信 ----------------
const tickets = ref<FBTicketLocal[]>([]);
const ticketListLoading = ref(false);
const ticketListError = ref('');
const ticketDetail = ref<FBTicketDetail | null>(null);
const ticketDetailError = ref<{ id: string; message: string } | null>(null);
const ticketReplyText = ref('');
const ticketReplyLogs = ref(false);
const ticketReplyEmpty = computed(() => !ticketReplyText.value.trim() && !ticketReplyLogs.value);
const ticketReplyErr = ref('');
const ticketBusy = ref(false);
const showTicketNew = ref(false);
const tkTitle = ref('');
const tkDesc = ref('');
const tkDescErr = ref('');
const ticketSubmitErr = ref('');
const tkKind = ref('other');
const tkLogs = ref(false);
const tkReceipt = ref<{ id: string; secret: string } | null>(null);

const unreadTickets = computed(() => tickets.value.filter((t) => t.hasUnread && !t.deleted).length);

/** 板块切换 → TabPills（横向 C 收编）。未读私信以 count 角标呈现
 *  （TabPills 暂无红点 dot 变体，已登记总管建议扩展；count=未读数比纯红点信息量更高）。 */
const fbTabItems = computed(() => [
    { value: 'board' as Tab, label: '公开板' },
    {
        value: 'tickets' as Tab,
        label: '匿名私信',
        count: unreadTickets.value > 0 ? unreadTickets.value : undefined
    }
]);

async function loadTickets() {
    ticketListLoading.value = true;
    ticketListError.value = '';
    ticketDetailError.value = null;
    try {
        tickets.value = await fbTicketsList();
        const r = await fbTicketsPoll();
        tickets.value = await fbTicketsList();
        for (const row of r.tickets || []) {
            const t = tickets.value.find((x) => x.id === row.id);
            if (t) {
                t.hasUnread = row.hasUnread;
                t.replyCount = row.replyCount;
                t.lastTimeMs = (row.lastTime || 0) * 1000;
            }
        }
    } catch (e) {
        ticketListError.value = String(e);
    } finally {
        ticketListLoading.value = false;
    }
}
async function openTicket(id: string) {
    ticketBusy.value = true;
    ticketDetail.value = null;
    ticketDetailError.value = null;
    ticketReplyErr.value = '';
    try {
        ticketDetail.value = await fbTicketDetail(id);
        if (ticketDetail.value) {
            await fbTicketViewed(id);
            const t = tickets.value.find((x) => x.id === id);
            if (t) t.hasUnread = false;
        }
    } catch (e) {
        ticketDetailError.value = { id, message: String(e) };
        toast(`读取失败：${e}`, 'error');
    } finally {
        ticketBusy.value = false;
    }
}
async function sendTicketReply() {
    const d = ticketDetail.value;
    if (!d) return;
    const text = ticketReplyText.value.trim();
    if (!text && !ticketReplyLogs.value) return;
    ticketBusy.value = true;
    ticketReplyErr.value = '';
    try {
        await fbTicketReply({ id: d.id, text, withLogs: ticketReplyLogs.value });
        ticketReplyText.value = '';
        ticketReplyLogs.value = false;
        ticketDetail.value = await fbTicketDetail(d.id);
        toast('已发送', 'success');
    } catch (e) {
        ticketReplyErr.value = `发送失败：${e}。输入内容已保留，请重试。`;
        toast(`发送失败：${e}`, 'error');
    } finally {
        ticketBusy.value = false;
    }
}
async function retractTicketMsg(id: string, msg: string) {
    pendingConfirm.value = {
        title: '撤回追问',
        message: '撤回后这条追问不再展示给管理员，记录仍保留。',
        run: async () => {
            await fbTicketRetract(id, msg);
            ticketDetail.value = await fbTicketDetail(id);
        }
    };
}
async function deleteTicket(id: string) {
    pendingConfirm.value = {
        title: '删除本机记录',
        message: '只影响这台设备：服务端仍保留记录（单向删除），管理员彻底删除后这里也会同步清掉。单号与密钥将从本机移除，之后无法再查询这条私信。',
        run: async () => {
            await fbTicketDelete(id);
            tickets.value = await fbTicketsList();
            ticketDetail.value = null;
            toast('已删除本机记录', 'success');
        }
    };
}
/**
 * 公开板表单 → 匿名私信：把已填的内容带过去。
 * UX 准则里"降低试错成本"要求错了能改而不重填；原来切换会清空标题与正文。
 */
function toPrivate() {
    if (submitBusy.value) return;
    if (!tkTitle.value) tkTitle.value = subTitle.value;
    if (!tkDesc.value) tkDesc.value = subBody.value;
    if (subKind.value) tkKind.value = subKind.value;
    showSubmit.value = false;
    showLoginHint.value = false;
    tab.value = 'tickets';
    showTicketNew.value = true;
    clearSubmitErrors();
    ticketSubmitErr.value = '';
    tkDescErr.value = '';
}

function openTicketNew() {
    if (ticketBusy.value) return;
    showTicketNew.value = true;
    ticketSubmitErr.value = '';
    tkDescErr.value = '';
}

async function submitTicket() {
    ticketSubmitErr.value = '';
    tkDescErr.value = '';
    const desc = tkDesc.value.trim();
    if (!desc) {
        tkDescErr.value = '请填写私信内容';
        return;
    }
    ticketBusy.value = true;
    try {
        const r = await fbTicketSubmit({ title: tkTitle.value.trim(), description: desc, kind: tkKind.value, withLogs: tkLogs.value });
        tkReceipt.value = r;
        tkTitle.value = '';
        tkDesc.value = '';
        tkLogs.value = false;
        showTicketNew.value = false;
        ticketListError.value = '';
        try {
            tickets.value = await fbTicketsList();
        } catch (e) {
            ticketListError.value = String(e);
        }
    } catch (e) {
        ticketSubmitErr.value = `发送失败：${e}。已保留填写内容，请稍后重试。`;
        toast(`发送失败：${e}`, 'error');
    } finally {
        ticketBusy.value = false;
    }
}

// ---------------- 登录引导弹层 ----------------
const showLoginHint = ref(false);

/**
 * 切标签时刷新对应列表。只在 mounted 拉一次的话，去私信页转一圈回来
 * 仍是旧数据，新提交的反馈看不见（"不确定感"的典型来源）。
 */
function switchTab(next: Tab) {
    if (tab.value === next) return;
    tab.value = next;
    if (next === 'board') {
        detail.value = null;
        void loadList();
    } else {
        ticketDetail.value = null;
        showTicketNew.value = false;
        void loadTickets();
    }
}

// ---------------- 工具 ----------------
function fmtTime(sec: number): string {
    if (!sec) return '';
    const d = new Date(sec * 1000);
    const p = (n: number) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}
function fmtSize(b: number): string {
    if (b >= 1048576) return (b / 1048576).toFixed(1) + ' MB';
    if (b >= 1024) return (b / 1024).toFixed(1) + ' KB';
    return b + ' B';
}
function statusColor(key: string): string {
    return meta.value?.statuses.find((s) => s.key === key)?.color || 'var(--text-dim)';
}
function statusName(key: string): string {
    return meta.value?.statuses.find((s) => s.key === key)?.name || key;
}

onMounted(async () => {
    // 后台配对轮询的结果统一从这里回来（成功/失败/取消三态）。
    offLoginDone = window.kamucl.on('event:feedbackLoginDone', (raw) => {
        const p = (raw ?? {}) as { ok?: boolean; cancelled?: boolean; identity?: { name?: string }; error?: string };
        loginBusy.value = false;
        if (p.ok) {
            pairCode.value = '';
            void refreshMeta().then(() => {
                toast(`已登录：${p.identity?.name ?? ''}`, 'success');
                loadList();
            });
            return;
        }
        if (p.cancelled) return; // 用户主动取消，不额外打扰
        pairCode.value = '';
        toast(`登录失败：${p.error ?? '未知原因'}`, 'error');
    });
    await refreshMeta();
    await loadList();
    await loadTickets();
});
let offLoginDone: (() => void) | null = null;
onUnmounted(() => {
    offLoginDone?.();
    offLoginDone = null;
});

// ---------------- 账号设置（UID / 昵称 / 头像）----------------
// 与网页端同一套口径：账号主键是数字 UID，昵称与头像都是展示层覆盖，
// 改完由服务端按 UID 反查，历史内容自动跟着变（客户端无需回写任何记录）。
// 拖拽高亮状态：必须在任何使用它的函数之前声明（const 存在暂时性死区）。
const avatarDrag = ref(false);
const showAccount = ref(false);
const accNick = ref('');
const accBusy = ref(false);
const accErr = ref('');
const accHint = ref('');

/** 头像 URL：带版本号破缓存，换头像后立刻拿到新图。 */
const avatarSrc = computed(() => {
    const uid = profile.value?.uid;
    const base = fbBaseUrl();
    // 基址或 uid 缺失时返回空串：界面自动退回首字母，不会发一个必然失败的相对请求。
    if (!uid || !base) return '';
    const v = profile.value?.avatarVer || 0;
    return `${base}/api/user/avatar?uid=${uid}${v ? `&v=${v}` : ''}`;
});

/** 站点基址：由 Rust 侧经 meta.baseUrl 下发，前端不再重复写死域名。
 *  meta 尚未到达时返回空串，调用方拼绝对 URL 前会先判空（避免打成相对路径）。 */
function fbBaseUrl(): string {
    const base = (meta.value as { baseUrl?: string } | null)?.baseUrl;
    return base && base.trim() ? base.trim().replace(/\/$/, '') : '';
}

async function openAccount() {
    if (!loggedIn.value) {
        showLoginHint.value = true;
        return;
    }
    accErr.value = '';
    accHint.value = '';
    try {
        profile.value = await fbProfile();
    } catch (e) {
        accErr.value = `读取账号失败：${e}`;
    }
    accNick.value = profile.value?.nick || '';
    showAccount.value = true;
}

function closeAccount() {
    showAccount.value = false;
}

/** 保存昵称：空串 = 恢复登录账号的默认名。 */
async function saveNick() {
    if (accBusy.value) return;
    accErr.value = '';
    const maxLen = profile.value?.maxNickLen || 7;
    const nick = accNick.value.trim();
    if ([...nick].length > maxLen) {
        accErr.value = `名字最多 ${maxLen} 个字`;
        return;
    }
    accBusy.value = true;
    try {
        await fbSetNick(nick);
        await refreshMeta();
        toast(nick ? '昵称已更新' : '已恢复默认名字', 'success');
    } catch (e) {
        accErr.value = String(e);
    } finally {
        accBusy.value = false;
    }
}

/**
 * 上传头像：这里只做类型/体积预检并把 base64 交给服务端，
 * 统一裁成 256×256 由服务端负责（客户端不重复实现图像处理）。
 */
async function uploadAvatar(file: File) {
    accErr.value = '';
    accHint.value = '';
    if (!/^image\/(png|jpeg)$/.test(file.type)) {
        accErr.value = '只支持 PNG 或 JPEG 图片';
        return;
    }
    if (file.size > 2 * 1024 * 1024) {
        accErr.value = '图片太大，请选 2MB 以内的图片';
        return;
    }
    accHint.value = '上传中…';
    accBusy.value = true;
    try {
        const b64 = await readFileAsBase64(file);
        await fbSetAvatar(b64);
        await refreshMeta();
        accHint.value = '已更新';
        toast('头像已更新', 'success');
    } catch (e) {
        accHint.value = '';
        accErr.value = String(e);
    } finally {
        accBusy.value = false;
    }
}

function readFileAsBase64(file: File): Promise<string> {
    return new Promise((resolve, reject) => {
        const r = new FileReader();
        r.onload = () => {
            const s = String(r.result || '');
            const comma = s.indexOf(',');
            resolve(comma >= 0 ? s.slice(comma + 1) : s);
        };
        r.onerror = () => reject(new Error('读取图片失败，请重试'));
        r.readAsDataURL(file);
    });
}

function pickAvatarFile() {
    avatarInput.value?.click();
}

function onAvatarPicked(e: Event) {
    const el = e.target as HTMLInputElement;
    const f = el.files?.[0];
    el.value = '';
    if (f) void uploadAvatar(f);
}

const avatarInput = ref<HTMLInputElement | null>(null);

/** 头像区也接受拖拽（拖拽是最直接的交互，与网页端一致）。 */
function onAvatarDrop(e: DragEvent) {
    e.preventDefault();
    avatarDrag.value = false;
    const files = e.dataTransfer?.files;
    if (!files || !files.length) return;
    if (files.length > 1) toast('一次只能上传一张头像', 'error');
    void uploadAvatar(files[0]);
}
/** 用系统浏览器打开网页端；deep 为可选的 hash 深链（如 '#/mine'）。 */
async function openWeb(deep?: string | Event) {
    try {
        // 模板里 @click="openWeb" 会把事件对象传进来，非字符串一律按「打开首页」处理。
        await fbOpenWeb(typeof deep === 'string' ? deep : '');
    } catch (e) {
        toast(`打开网页端失败：${e}`, 'error');
    }
}
</script>

<template>
    <section class="fb-page" data-ui="feedback:page">
        <header class="page-head fb-heading" data-ui="feedback:heading">
            <div>
                <h1>
                    反馈与建议
                    <small v-if="tab === 'board'">公开板 {{ total }} 条</small>
                    <small v-else>匿名私信 {{ tickets.filter((t) => !t.deleted).length }} 条</small>
                </h1>
                <p class="muted">Bug、崩溃、功能建议直达开发者；不方便实名的可以走匿名私信。</p>
            </div>
            <div class="actions">
                <!-- 板块切换 → TabPills（横向 C 收编）：每颗独立边框药丸，未读以 count 角标呈现 -->
                <TabPills
                    :model-value="tab"
                    :items="fbTabItems"
                    aria-label="反馈板块"
                    @update:model-value="switchTab($event as Tab)"
                />
                <!-- 网页端入口：不少玩家不知道这套反馈其实也有网页版（手机/iPad 上更好用）。 -->
                <button class="btn btn-ghost btn-sm" title="用系统浏览器打开反馈站网页版" @click="openWeb">
                    <!-- UiGlyph globe 图标已由图标收编补齐（此前 name="globe" 渲染的是 cube 兜底图形） -->
                    <UiGlyph name="globe" :size="13" /> 网页端
                </button>
                <template v-if="loggedIn">
                <!-- 登录后：账号入口（点开可看 UID、改昵称、换头像），与网页端行为一致 -->
                <button class="fb-userchip" title="账号设置" @click="openAccount">
                    <img v-if="profile?.hasAvatar" class="fb-userchip-av" :src="avatarSrc" alt="" />
                    <span v-else class="fb-userchip-av fb-userchip-fb">{{ (meta?.identity?.name || '?').slice(0, 1).toUpperCase() }}</span>
                    <span class="fb-userchip-name">{{ meta?.identity?.name }}</span>
                </button>
                <button class="btn btn-ghost btn-sm" @click="doLogout">退出</button>
                </template>
                <!-- 等待授权期间：把配对码摆出来供核对，并给取消出口 -->
                <template v-else-if="loginBusy">
                    <span class="fb-paircode">
                        配对码
                        <code v-if="pairCode">{{ pairCode }}</code>
                        <span v-else class="muted">获取中…</span>
                    </span>
                    <button class="btn btn-ghost btn-sm" @click="cancelLogin">取消登录</button>
                </template>
                <button v-else class="btn btn-gold btn-sm" :disabled="loginBusy" @click="doLogin">
                    <svg class="ms-svg" viewBox="0 0 23 23" aria-hidden="true"><rect x="1" y="1" width="10" height="10" fill="#f25022"/><rect x="12" y="1" width="10" height="10" fill="#7fba00"/><rect x="1" y="12" width="10" height="10" fill="#00a4ef"/><rect x="12" y="12" width="10" height="10" fill="#ffb900"/></svg>
                    微软登录
                </button>
            </div>
        </header>

        <!-- ============ 公开板 ============ -->
        <template v-if="tab === 'board'">
            <!-- 详情 -->
            <template v-if="detail">
                <div class="fb-detailbar">
                    <button class="btn btn-ghost btn-sm" @click="closeIssue"><UiGlyph name="arrow-left" :size="13" /> 返回列表</button>
                    <button v-if="detail.canDelete" class="btn btn-ghost btn-sm" @click="deleteIssue">
                        撤回这条反馈
                    </button>
                </div>
                <div class="card">
                    <h2 class="fb-detail-title"><span class="fb-num">#{{ detail.num }}</span>{{ detail.title }}</h2>
                    <div class="fb-metline">
                        <span class="tag" :style="{ background: detail.kindColor, color: '#fff' }">{{ detail.kindName }}</span>
                        <span class="tag" :style="{ color: statusColor(detail.status), borderColor: statusColor(detail.status) }">{{ statusName(detail.status) }}</span>
                        <span class="muted">{{ detail.author }} · {{ fmtTime(detail.time) }}</span>
                    </div>
                    <p class="fb-body">{{ detail.body }}</p>
                    <details v-if="detail.context" class="collapse">
                        <summary class="collapse-head"><span class="group-title">客户端环境信息</span></summary>
                        <div class="fb-ctx-body"><pre>{{ JSON.stringify(detail.context, null, 2) }}</pre></div>
                    </details>
                    <div v-if="detail.attachments?.length" class="fb-atts">
                        <button v-for="a in detail.attachments" :key="a.fid" class="tag" :disabled="attBusy === a.fid" @click="openAttachment('issue', detail.num, a.fid, a.name)">
                            <UiGlyph name="clip" :size="12" /> {{ a.name }} <small>{{ fmtSize(a.size) }}</small>
                        </button>
                    </div>
                </div>

                <div class="card">
                    <h3 class="fb-sec">评论（{{ detail.comments.length }}）</h3>
                    <div v-for="c in detail.comments" :key="c.id" class="fb-comment" :class="{ admin: c.from === 'admin' }">
                        <div class="fb-avatar">{{ (c.author || '?').slice(0, 1).toUpperCase() }}</div>
                        <div class="fb-comment-main">
                            <div class="fb-comment-head">
                                <strong>{{ c.author }}</strong>
                                <span v-if="c.from === 'admin'" class="tag tag-gold">官方</span>
                                <span class="muted">{{ fmtTime(c.time) }}</span>
                                <button v-if="c.mine" class="fb-linkbtn" @click="retractComment(c)">撤回</button>
                            </div>
                            <p>{{ c.text }}</p>
                            <div v-if="c.attachments?.length" class="fb-atts">
                                <button v-for="a in c.attachments" :key="a.fid" class="tag" @click="openAttachment('issue', detail.num, a.fid, a.name)"><UiGlyph name="clip" :size="12" /> {{ a.name }}</button>
                            </div>
                        </div>
                    </div>
                    <p v-if="!detail.comments.length" class="muted" style="padding: 8px 0">还没有评论。</p>
                    <div v-if="detail.canComment" class="fb-comment-form">
                        <textarea v-model="commentText" class="input" rows="2" maxlength="2000" placeholder="说点什么…支持补充复现步骤" aria-label="评论内容" @input="commentErr = ''"></textarea>
                        <p v-if="!commentText.trim() && !commentBusy" class="fb-field-hint">输入评论内容后即可发送。</p>
                        <p v-if="commentErr" class="fb-err" role="alert">{{ commentErr }}</p>
                        <button class="btn btn-gold btn-sm" :disabled="commentBusy || !commentText.trim()" @click="sendComment">
                            {{ commentBusy ? '发送中…' : '发表评论' }}
                        </button>
                    </div>
                    <button v-else class="btn btn-gold btn-sm" style="margin-top: 10px" @click="showLoginHint = true">
                        <svg class="ms-svg" viewBox="0 0 23 23"><rect x="1" y="1" width="10" height="10" fill="#f25022"/><rect x="12" y="1" width="10" height="10" fill="#7fba00"/><rect x="1" y="12" width="10" height="10" fill="#00a4ef"/><rect x="12" y="12" width="10" height="10" fill="#ffb900"/></svg>
                        登录后评论
                    </button>
                </div>
            </template>

            <!-- 列表 -->
            <template v-else>
                <div class="card fb-filtercard">
                    <div class="fb-filters">
                        <SelectMenu v-model="filterKind" :options="kindOptions" @update:model-value="refilter" />
                        <SelectMenu v-model="filterStatus" :options="statusOptions" @update:model-value="refilter" />
                        <input v-model="keyword" class="input" placeholder="搜索标题与内容…" @keyup.enter="refilter" />
                        <button class="btn btn-ghost btn-sm" @click="refilter">搜索</button>
                        <button class="btn btn-sm" :class="mineOnly ? 'btn-gold' : 'btn-ghost'" :title="!loggedIn ? '下一次点击先登录，再只看我提交或评论过的反馈' : mineOnly ? '下一次点击显示全部反馈' : '下一次点击只看我提交或评论过的反馈'" :aria-pressed="mineOnly" @click="toggleMineFilter">{{ mineFilterLabel }}</button>
                        <button class="btn btn-gold btn-sm" @click="openSubmit"><UiGlyph name="plus" :size="13" /> 提交反馈</button>
                    </div>
                </div>

                <div v-if="listError" class="card fb-inline-error" role="alert">
                    <div>
                        <strong>公开板加载失败</strong>
                        <p class="muted">{{ listError }}</p>
                        <p class="muted">请检查网络后重试；如已有加载内容，会继续保留。</p>
                    </div>
                    <div class="fb-error-actions">
                        <button class="btn btn-ghost btn-sm" :disabled="listLoading" @click="loadList">重试加载</button>
                    </div>
                </div>
                <div v-if="detailError" class="card fb-inline-error" role="alert">
                    <div>
                        <strong>反馈详情加载失败</strong>
                        <p class="muted">#{{ detailError.num }}：{{ detailError.message }}</p>
                        <p class="muted">可以重试打开，或从列表中选择其他反馈。</p>
                    </div>
                    <div class="fb-error-actions">
                        <button class="btn btn-ghost btn-sm" @click="openIssue(detailError.num)">重试打开</button>
                    </div>
                </div>
                <div v-if="listLoading && !issues.length" class="card fb-list-skeleton">
                    <ContentSkeleton variant="rows" :rows="6" label="正在读取公开板…" />
                </div>
                <div v-else-if="listLoading" class="status-strip" role="status">
                    <span class="spin spin-sm"></span>
                    <span>正在刷新，暂时保留上次的反馈列表…</span>
                </div>
                <template v-if="!listLoading || issues.length">
                    <!-- 空态 → EmptyState（横向 B 收编）：区分「无记录 / 无匹配」两种成因 + 对应出口 -->
                    <EmptyState
                        v-if="!issues.length && !listError && !detailError"
                        class="card fb-empty-card"
                        :title="mineOnly ? '还没有你的反馈记录' : filterKind || filterStatus || keyword ? '没有符合条件的反馈' : '还没有玩家反馈'"
                        :description="mineOnly ? '这里显示你提交的反馈，以及你参与过评论的讨论。可以提交第一条反馈，或查看全部反馈。' : filterKind || filterStatus || keyword ? '换个筛选或关键词试试，也可以清空筛选查看全部反馈。' : '这里会展示玩家提交的反馈与建议，现在就可以发出第一条。'"
                    >
                        <template v-if="mineOnly" #action>
                            <button class="btn btn-gold btn-sm" @click="openSubmit"><UiGlyph name="plus" :size="13" /> 提交反馈</button>
                            <button class="btn btn-ghost btn-sm" @click="mineOnly = false; filterKind = ''; filterStatus = ''; keyword = ''; refilter()">查看全部反馈</button>
                        </template>
                        <template v-else-if="filterKind || filterStatus || keyword" #action>
                            <button class="btn btn-ghost btn-sm" @click="filterKind = ''; filterStatus = ''; keyword = ''; refilter()">清空筛选</button>
                        </template>
                        <template v-else #action>
                            <button class="btn btn-gold btn-sm" @click="openSubmit"><UiGlyph name="plus" :size="13" /> {{ loggedIn ? '提交反馈' : '登录后提交反馈' }}</button>
                        </template>
                    </EmptyState>
                    <button v-for="it in issues" :key="it.num" class="card fb-row" @click="openIssue(it.num)">
                        <span class="fb-num">#{{ it.num }}</span>
                        <span class="fb-row-main">
                            <span class="fb-row-title">{{ it.title }}</span>
                            <span class="fb-row-meta">
                                <span class="tag" :style="{ background: it.kindColor, color: '#fff' }">{{ it.kindName }}</span>
                                <span class="tag" :style="{ color: it.statusColor, borderColor: it.statusColor }">{{ it.statusName }}</span>
                                <!-- 只看我的时标出身份：mine 的口径是"我发的 + 我评论过的"，
                                     不标清楚用户会困惑"这条不是我发的怎么在这"。 -->
                                <span v-if="mineOnly" class="tag" :class="isMineIssue(it) ? 'tag-gold' : ''">
                                    {{ isMineIssue(it) ? '我提交的' : '我参与过' }}
                                </span>
                                <span class="muted">{{ it.author }} · {{ fmtTime(it.time) }}</span>
                                <span v-if="it.comments" class="muted"><UiGlyph name="comment" :size="12" /> {{ it.comments }}</span>
                                <span v-if="it.attachments" class="muted"><UiGlyph name="clip" :size="12" /> {{ it.attachments }}</span>
                            </span>
                        </span>
                    </button>
                    <div v-if="total > pageSize" class="fb-pager">
                        <button class="btn btn-ghost btn-sm" :disabled="page <= 1" @click="turnPage(-1)">上一页</button>
                        <span class="muted">第 {{ page }} / {{ totalPages }} 页 · 共 {{ total }} 条</span>
                        <button class="btn btn-ghost btn-sm" :disabled="page >= totalPages" @click="turnPage(1)">下一页</button>
                    </div>
                </template>
            </template>
        </template>

        <!-- ============ 匿名私信 ============ -->
        <template v-if="tab === 'tickets'">
            <div v-if="tkReceipt" class="card fb-receipt">
                <h3>私信已送达管理员</h3>
                <p class="muted">请务必保存单号和密钥——查回复、追问都只认它们；换设备后只有凭这一对才能找回会话。</p>
                <div class="fb-receipt-row"><label>单号</label><code>{{ tkReceipt.id }}</code></div>
                <div class="fb-receipt-row"><label>密钥（只显示这一次）</label><code class="fb-secret">{{ tkReceipt.secret }}</code></div>
                <button class="btn btn-gold btn-sm" @click="tkReceipt = null">好的，已保存</button>
            </div>

            <template v-else-if="ticketDetail">
                <div class="fb-detailbar">
                    <button class="btn btn-ghost btn-sm" @click="ticketDetail = null"><UiGlyph name="arrow-left" :size="13" /> 返回私信列表</button>
                    <button class="btn btn-ghost btn-sm" @click="deleteTicket(ticketDetail.id)">
                        删除本机记录
                    </button>
                </div>
                <div class="card">
                    <h2 class="fb-detail-title"><span class="fb-num mono">{{ ticketDetail.id }}</span>{{ ticketDetail.title || '私信' }}</h2>
                    <div class="fb-metline">
                        <span class="muted">{{ fmtTime(ticketDetail.time) }}</span>
                        <span v-if="ticketDetail.publishedTo" class="tag tag-cyan">已转公开 #{{ ticketDetail.publishedTo }}</span>
                    </div>
                    <div class="fb-thread">
                        <div class="fb-msg player">
                            <div class="fb-comment-head"><strong>我</strong><span class="muted">{{ fmtTime(ticketDetail.time) }}</span></div>
                            <p class="fb-body" style="margin: 4px 0 0">{{ ticketDetail.description }}</p>
                            <div v-if="ticketDetail.attachments?.length" class="fb-atts">
                                <button v-for="a in ticketDetail.attachments" :key="a.fid" class="tag" @click="openAttachment('ticket', ticketDetail.id, a.fid, a.name)"><UiGlyph name="clip" :size="12" /> {{ a.name }} <small>{{ fmtSize(a.size) }}</small></button>
                            </div>
                        </div>
                        <div v-for="m in ticketDetail.messages" :key="m.id" class="fb-msg" :class="m.from">
                            <div class="fb-comment-head">
                                <strong>{{ m.from === 'admin' ? '管理员' : '我' }}</strong>
                                <span v-if="m.from === 'admin'" class="tag tag-gold">官方</span>
                                <span class="muted">{{ fmtTime(m.time) }}</span>
                                <button v-if="m.from === 'player'" class="fb-linkbtn" @click="retractTicketMsg(ticketDetail.id, m.id)">撤回</button>
                            </div>
                            <p>{{ m.text }}</p>
                            <div v-if="m.attachments?.length" class="fb-atts">
                                <button v-for="a in m.attachments" :key="a.fid" class="tag" @click="openAttachment('ticket', ticketDetail.id, a.fid, a.name)"><UiGlyph name="clip" :size="12" /> {{ a.name }}</button>
                            </div>
                        </div>
                    </div>
                    <div class="fb-comment-form">
                        <textarea
                            v-model="ticketReplyText"
                            class="input"
                            rows="2"
                            maxlength="2000"
                            placeholder="追加内容：补充说明、新版本是否复现…"
                            aria-label="回复内容"
                            :aria-describedby="ticketReplyEmpty ? 'fb-ticket-reply-hint' : undefined"
                            @input="ticketReplyErr = ''"
                        ></textarea>
                        <label class="fb-check"><input v-model="ticketReplyLogs" type="checkbox" @change="ticketReplyErr = ''" />附带当前实例日志</label>
                        <p v-if="ticketReplyEmpty && !ticketBusy" id="fb-ticket-reply-hint" class="fb-field-hint">请输入回复内容，或勾选「附带当前实例日志」后再发送。</p>
                        <p v-if="ticketReplyErr" class="fb-err" role="alert">{{ ticketReplyErr }}</p>
                        <button class="btn btn-gold btn-sm" :disabled="ticketBusy || ticketReplyEmpty" @click="sendTicketReply">{{ ticketBusy ? '发送中…' : '发送' }}</button>
                    </div>
                </div>
            </template>

            <template v-else>
                <div class="fb-detailbar">
                    <p class="muted" style="margin: 0; flex: 1">匿名私信不登录、不上公开板，直达管理员。适合敏感反馈（举报外挂/安全问题）。</p>
                    <button class="btn btn-gold btn-sm" @click="openTicketNew"><UiGlyph name="plus" :size="13" /> 新建私信</button>
                </div>
                <div v-if="ticketListError" class="card fb-inline-error" role="alert">
                    <div>
                        <strong>私信列表加载失败</strong>
                        <p class="muted">{{ ticketListError }}</p>
                        <p class="muted">请检查网络后重试；如已有加载内容，会继续保留。</p>
                    </div>
                    <div class="fb-error-actions">
                        <button class="btn btn-ghost btn-sm" :disabled="ticketBusy" @click="loadTickets">重试加载</button>
                    </div>
                </div>
                <div v-if="ticketDetailError" class="card fb-inline-error" role="alert">
                    <div>
                        <strong>私信读取失败</strong>
                        <p class="muted">{{ ticketDetailError.id.slice(0, 8) }}：{{ ticketDetailError.message }}</p>
                        <p class="muted">可以重试打开，或返回列表选择其他私信。</p>
                    </div>
                    <div class="fb-error-actions">
                        <button class="btn btn-ghost btn-sm" :disabled="ticketBusy" @click="openTicket(ticketDetailError.id)">重试打开</button>
                    </div>
                </div>
                <div v-if="ticketListLoading && !tickets.length" class="card fb-list-skeleton">
                    <ContentSkeleton variant="rows" :rows="5" label="正在读取私信…" />
                </div>
                <div v-else-if="ticketListLoading" class="status-strip" role="status">
                    <span class="spin spin-sm"></span>
                    <span>正在刷新，暂时保留上次的私信列表…</span>
                </div>
                <div v-if="showTicketNew" class="card">
                    <h3>新建匿名私信</h3>
                    <div class="fb-field" style="margin-top: 10px">
                        <label for="fb-ticket-title" class="fb-field-label">标题（可选）</label>
                        <input id="fb-ticket-title" v-model="tkTitle" class="input" maxlength="120" placeholder="用一句话概括要反馈的问题" />
                    </div>
                    <div class="fb-field">
                        <label for="fb-ticket-desc" class="fb-field-label">内容 <span class="fb-required" aria-hidden="true">*</span></label>
                        <textarea
                            id="fb-ticket-desc"
                            v-model="tkDesc"
                            class="input"
                            rows="5"
                            maxlength="10000"
                            placeholder="尽量写清楚：版本、复现步骤、期望结果。"
                            aria-required="true"
                            :aria-invalid="!!tkDescErr"
                            :aria-describedby="tkDescErr ? 'fb-ticket-desc-error' : undefined"
                            @input="tkDescErr = ''"
                        ></textarea>
                        <p v-if="tkDescErr" id="fb-ticket-desc-error" class="fb-err" role="alert">{{ tkDescErr }}</p>
                    </div>
                    <div class="fb-filters" style="margin-top: 8px">
                        <SelectMenu v-model="tkKind" :options="(meta?.kinds || []).map((k) => ({ value: k.key, label: k.name }))" />
                    </div>
                    <label class="fb-check"><input v-model="tkLogs" type="checkbox" />附带当前实例日志</label>
                    <p v-if="ticketSubmitErr" class="fb-err" role="alert">{{ ticketSubmitErr }}</p>
                    <div class="modal-actions" style="margin-top: 12px">
                        <button class="btn btn-ghost btn-sm" :disabled="ticketBusy" @click="showTicketNew = false">取消</button>
                        <button class="btn btn-gold btn-sm" :disabled="ticketBusy" @click="submitTicket">{{ ticketBusy ? '发送中…' : '发送' }}</button>
                    </div>
                </div>
                <EmptyState
                    v-if="!ticketListLoading && !ticketListError && !ticketDetailError && !tickets.filter((t) => !t.deleted).length && !showTicketNew"
                    class="card fb-empty-card"
                    title="这台设备还没有私信记录"
                    description="不方便实名、或内容敏感时走这里；新建私信即可发送给管理员。"
                >
                    <template #action>
                        <button class="btn btn-gold btn-sm" @click="openTicketNew"><UiGlyph name="plus" :size="13" /> 新建私信</button>
                    </template>
                </EmptyState>
                <!-- v-for 与 v-else-if 混写会让列表挂在空状态判断上，这里拆成独立分支 -->
                <template v-else-if="!showTicketNew && (!ticketListLoading || tickets.length)">
                    <button v-for="t in tickets.filter((x) => !x.deleted)" :key="t.id" class="card fb-row" @click="openTicket(t.id)">
                        <span class="fb-num mono">{{ t.id.slice(0, 8) }}</span>
                        <span class="fb-row-main">
                            <span class="fb-row-title">{{ t.title || '未命名私信' }}</span>
                            <span class="fb-row-meta"><span class="muted">{{ fmtTime(Math.round(t.lastTimeMs / 1000)) }}</span></span>
                        </span>
                        <span class="fb-row-right">
                            <span v-if="t.hasUnread" class="tag tag-danger">有新回复</span>
                            <span v-if="t.replyCount" class="muted"><UiGlyph name="comment" :size="12" /> {{ t.replyCount }}</span>
                        </span>
                    </button>
                </template>
            </template>
        </template>

        <!-- 账号设置弹层：UID / 昵称 / 头像 -->
        <AppModal :open="showAccount" title="账号设置" :busy="accBusy" @close="closeAccount">
            <p class="muted" style="margin: 4px 0 12px">
                默认使用登录账号的名字与头像。名字最多 {{ profile?.maxNickLen || 7 }} 个字；头像会统一缩放到 256×256。
            </p>

            <div class="fb-acc-id">
                <span class="muted">UID</span>
                <code class="fb-acc-uid">{{ profile?.uid ?? '—' }}</code>
                <span class="muted" style="margin-left: auto">{{ profile?.name }}</span>
            </div>

            <div class="fb-acc-avatar-row">
                <div
                    class="fb-acc-avatar"
                    :class="{ dragging: avatarDrag }"
                    :style="profile?.hasAvatar ? { backgroundImage: `url('${avatarSrc}')` } : {}"
                    title="点击选择，或把图片拖到这里"
                    @click="pickAvatarFile"
                    @dragenter.prevent="avatarDrag = true"
                    @dragover.prevent
                    @dragleave.prevent="avatarDrag = false"
                    @drop.prevent="onAvatarDrop"
                >
                    <span v-if="!profile?.hasAvatar">{{ (profile?.name || '?').slice(0, 1).toUpperCase() }}</span>
                    <span v-else-if="avatarDrag" class="fb-acc-drop">松开上传</span>
                </div>
                <div class="fb-acc-avatar-side">
                    <button class="btn btn-ghost btn-sm" :disabled="accBusy" @click="pickAvatarFile">选择图片</button>
                    <div class="muted" style="font-size: var(--text-xs)">点击或拖入图片 · PNG / JPEG，最大 2MB</div>
                    <div v-if="accHint" class="muted" style="font-size: var(--text-xs)">{{ accHint }}</div>
                    <input ref="avatarInput" type="file" accept="image/png,image/jpeg" style="display: none" @change="onAvatarPicked" />
                </div>
            </div>

            <div class="fb-acc-nick">
                <label class="muted" style="font-size: var(--text-xs)">显示名</label>
                <input
                    v-model="accNick"
                    class="input"
                    :maxlength="profile?.maxNickLen || 7"
                    :placeholder="profile?.name ? `留空则使用「${profile.name}」` : '留空则使用默认名字'"
                />
                <div class="muted" style="font-size: var(--text-xs); margin-top: 4px">
                    最多 {{ profile?.maxNickLen || 7 }} 个字
                </div>
            </div>

            <p v-if="accErr" class="fb-err" role="alert">{{ accErr }}</p>
            <template #actions>
                <button class="btn btn-ghost btn-sm" data-modal-dismiss :disabled="accBusy" @click="closeAccount">取消</button>
                <button class="btn btn-gold btn-sm" :disabled="accBusy" @click="saveNick">保存</button>
            </template>
        </AppModal>

        <!-- 提交反馈弹层 -->
        <AppModal :open="showSubmit" title="提交反馈" size="lg" :busy="submitBusy" @close="showSubmit = false">
            <p class="muted" style="margin: 4px 0 10px">选一个类型。崩溃 / Bug 需要附上游戏日志，帮开发者快速定位。</p>
            <div class="fb-field">
                <span id="fb-submit-kind-label" class="fb-field-label">反馈类型</span>
                <div class="fb-kind-pills" role="group" aria-labelledby="fb-submit-kind-label" :aria-describedby="subKindErr ? 'fb-submit-kind-error' : undefined">
                    <button
                        v-for="k in meta?.kinds || []"
                        :key="k.key"
                        class="fb-kind-pill"
                        :class="{ sel: subKind === k.key }"
                        @click="pickKind(k.key)"
                    >
                        <span class="fb-kind-dot" :style="{ background: k.color }"></span>{{ k.name }}
                    </button>
                </div>
                <p v-if="subKindErr" id="fb-submit-kind-error" class="fb-err" role="alert">{{ subKindErr }}</p>
            </div>
            <p v-if="currentKind?.logMode === 'required'" class="fb-hint">该类型必须附带日志：当前实例的崩溃报告与 latest.log 会自动带上（见下方预览）。</p>
            <p v-else-if="currentKind?.logMode === 'none'" class="fb-hint">建议类不需要日志，描述清楚想要什么就好。</p>
            <div class="fb-field">
                <label for="fb-submit-title" class="fb-field-label">标题 <span class="fb-required" aria-hidden="true">*</span></label>
                <input
                    id="fb-submit-title"
                    v-model="subTitle"
                    class="input"
                    maxlength="120"
                    placeholder="一句话说清问题"
                    aria-required="true"
                    :aria-invalid="!!subTitleErr"
                    :aria-describedby="subTitleErr ? 'fb-submit-title-error' : undefined"
                    @input="subTitleErr = ''"
                />
                <p v-if="subTitleErr" id="fb-submit-title-error" class="fb-err" role="alert">{{ subTitleErr }}</p>
            </div>
            <div class="fb-field">
                <label for="fb-submit-body" class="fb-field-label">详细描述 <span class="fb-required" aria-hidden="true">*</span></label>
                <textarea
                    id="fb-submit-body"
                    v-model="subBody"
                    class="input"
                    rows="5"
                    maxlength="10000"
                    placeholder="发生了什么？期望是什么？怎么复现？越具体越好修。"
                    aria-required="true"
                    :aria-invalid="!!subBodyErr"
                    :aria-describedby="subBodyErr ? 'fb-submit-body-error' : undefined"
                    @input="subBodyErr = ''"
                ></textarea>
                <p v-if="subBodyErr" id="fb-submit-body-error" class="fb-err" role="alert">{{ subBodyErr }}</p>
            </div>
            <template v-if="currentKind && currentKind.logMode !== 'none'">
                <label class="fb-check"><input v-model="subWithLogs" type="checkbox" @change="subLogsErr = ''" />附带当前实例日志</label>
                <p v-if="subLogsErr" class="fb-err" role="alert">{{ subLogsErr }}</p>
                <div v-if="subWithLogs" class="fb-logpreview">
                    <span v-for="l in logsPreview" :key="l.name" class="muted"><UiGlyph name="file" :size="12" /> {{ l.name }}（{{ fmtSize(l.size) }}）</span>
                    <span v-if="!logsPreview.length" class="muted">未找到日志文件（先打开一个实例再试）</span>
                </div>
                <div class="fb-files">
                    <span v-for="(f, i) in subFiles" :key="f" class="tag">{{ String(f).split(/[\\/]/).pop() }}<button class="fb-linkbtn" aria-label="移除该附件" @click="subFiles.splice(i, 1); subLogsErr = ''"><UiGlyph name="close" :size="11" /></button></span>
                    <button
                        class="fb-drop"
                        :class="{ sel: dropHover }"
                        @click="addFile"
                        @dragover="onAttDragOver"
                        @dragleave="onAttDragLeave"
                        @drop="onAttDrop"
                    >
                        <UiGlyph name="plus" :size="12" /> 添加附件（可点选，也可把文件拖到这里）
                    </button>
                </div>
            </template>
            <p v-else-if="subLogsErr" class="fb-err" role="alert">{{ subLogsErr }}</p>
            <p v-if="submitErr" class="fb-err" role="alert">{{ submitErr }}</p>
            <template #actions>
                <button class="btn btn-ghost btn-sm" :disabled="submitBusy" @click="toPrivate">改发匿名私信</button>
                <button class="btn btn-ghost btn-sm" data-modal-dismiss :disabled="submitBusy" @click="showSubmit = false">取消</button>
                <button class="btn btn-gold btn-sm" :disabled="submitBusy" @click="doSubmit">{{ submitBusy ? '提交中…' : '发布到公开板' }}</button>
            </template>
        </AppModal>

        <!-- 登录引导弹层 -->
        <AppModal :open="showLoginHint" title="登录后参与社区" size="sm" @close="showLoginHint = false">
            <p class="muted fb-login-copy">公开板的提交与评论需要微软账号（有邮箱即可，不需要正版 Minecraft 账号）。也可以改为<strong>匿名私信</strong>，只发给管理员。</p>
            <template #actions>
                <div class="fb-login-actions">
                    <button
                        v-if="!loginBusy"
                        class="btn btn-gold"
                        @click="showLoginHint = false; doLogin()"
                    >
                        <svg class="ms-svg" viewBox="0 0 23 23"><rect x="1" y="1" width="10" height="10" fill="#f25022"/><rect x="12" y="1" width="10" height="10" fill="#7fba00"/><rect x="1" y="12" width="10" height="10" fill="#00a4ef"/><rect x="12" y="12" width="10" height="10" fill="#ffb900"/></svg>
                        微软账号登录
                    </button>
                    <!-- 已发起：显示配对码，让用户在网页上逐位核对后再批准 -->
                    <div v-else class="fb-paircode" style="justify-content: center">
                        配对码
                        <code v-if="pairCode">{{ pairCode }}</code>
                        <span v-else class="muted">获取中…</span>
                    </div>
                    <button v-if="loginBusy" class="btn btn-ghost" data-modal-dismiss @click="showLoginHint = false; cancelLogin()">取消登录</button>
                    <button v-else class="btn btn-ghost" data-modal-dismiss @click="showLoginHint = false">取消</button>
                    <button class="btn btn-ghost" @click="toPrivate">改为匿名私信</button>
                </div>
            </template>
        </AppModal>

        <!-- 危险操作二次确认：统一走项目既有 ConfirmModal（不再用原生 confirm） -->
        <ConfirmModal
            :open="!!pendingConfirm"
            :title="pendingConfirm?.title ?? ''"
            :message="pendingConfirm?.message ?? ''"
            :busy="confirmBusy"
            :error="confirmError"
            confirm-text="确认"
            @confirm="runPendingConfirm"
            @cancel="pendingConfirm = null; confirmError = ''"
        />

        <!-- 附件预览弹层 -->
        <AppModal :open="!!attView" :title="attView?.name ?? '附件预览'" size="xl" @close="attView = null">
            <img v-if="attView?.text === undefined" :src="attView?.url" style="max-width: 100%; border-radius: var(--radius-md)" />
            <pre v-else class="fb-textview">{{ attView?.text }}</pre>
            <template #actions>
                <button class="btn btn-ghost btn-sm" data-modal-dismiss @click="attView = null">关闭</button>
            </template>
        </AppModal>
    </section>
</template>

<style scoped>
/* 布局用页面前缀类；颜色/字号/圆角/间距一律消费 styles.css 令牌。
   微软四格图标是品牌标识，色值例外。 */
.fb-page {
    width: 100%;
    max-width: 1120px;
    margin: 0 auto;
    display: grid;
    gap: var(--card-gap);
    min-width: 0;
}
.fb-heading {
    display: flex;
    flex-direction: row;
    text-align: left;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
}
.fb-heading h1 {
    margin: 0 0 8px;
    font-size: var(--text-title);
}
.fb-heading h1 small {
    font-size: var(--text-sm);
    font-weight: 400;
    color: var(--text-dim);
}
.fb-heading p {
    margin: 4px 0;
}
.actions {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
}
/* 板块切换已收编 TabPills（UI_SYSTEM §5），自绘胶囊与红点样式删除（新旧逻辑不并存） */
/* 配对码需要一眼看清、方便与网页上显示的码逐位核对 */
.fb-paircode {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-xs);
    color: var(--text-dim);
}
.fb-paircode code {
    font-family: var(--font-mono);
    font-size: var(--text-md);
    letter-spacing: 2px;
    color: var(--text);
    background: var(--card-2);
    padding: 2px 8px;
    border-radius: var(--radius-sm);
}
.ms-svg {
    width: 14px;
    height: 14px;
    vertical-align: -2px;
}
.fb-detailbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
}
.fb-detail-title {
    font-size: var(--text-xl);
    font-weight: 700;
    color: var(--text);
    margin: 0 0 8px;
    display: flex;
    gap: 10px;
    align-items: baseline;
}
.fb-num {
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    color: var(--text-dim);
}
.fb-num.mono {
    font-size: var(--text-md);
}
.fb-metline {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
    margin-bottom: 12px;
}
.fb-body {
    white-space: pre-wrap;
    word-break: break-word;
    font-size: var(--text-md);
    color: var(--text);
    margin: 0 0 10px;
}
.fb-ctx-body pre {
    font-size: var(--text-xs);
    background: var(--card-2);
    padding: var(--space-2);
    border-radius: var(--radius-sm);
    overflow: auto;
    margin: 0;
}
.fb-sec {
    font-size: var(--text-md);
    color: var(--text);
    margin: 0 0 8px;
}
.fb-atts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 8px 0;
}
.fb-atts .tag {
    cursor: pointer;
}
.fb-atts .tag:hover {
    border-color: var(--accent);
}
.fb-comment {
    display: flex;
    gap: var(--space-3);
    padding: var(--space-3) 0;
    border-top: 1px solid var(--border);
}
.fb-comment:first-of-type {
    border-top: none;
}
.fb-avatar {
    width: 34px;
    height: 34px;
    flex-shrink: 0;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent-2);
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    font-size: var(--text-sm);
}
.fb-comment.admin .fb-avatar {
    background: var(--ok-soft);
    color: var(--ok);
}
.fb-comment-main {
    flex: 1;
    min-width: 0;
}
.fb-comment-main p {
    white-space: pre-wrap;
    word-break: break-word;
    font-size: var(--text-sm);
    color: var(--text);
    margin: 4px 0 0;
}
.fb-comment-head {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: var(--text-xs);
    color: var(--text-dim);
}
.fb-comment-head strong {
    color: var(--text);
}
.fb-linkbtn {
    background: none;
    border: none;
    color: var(--accent-2);
    font-size: var(--text-xs);
    cursor: pointer;
    padding: 0;
}
.fb-linkbtn:hover {
    text-decoration: underline;
}
.fb-comment-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding-top: var(--space-3);
    border-top: 1px solid var(--border);
    margin-top: var(--space-2);
}
.fb-thread {
    display: flex;
    flex-direction: column;
}
.fb-msg {
    padding: var(--space-3) 0;
    border-top: 1px solid var(--border);
}
.fb-msg:first-child {
    border-top: none;
}
.fb-msg p {
    white-space: pre-wrap;
    word-break: break-word;
    margin: 4px 0 0;
    font-size: var(--text-sm);
    color: var(--text);
}
.fb-msg.admin {
    background: var(--accent-soft);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    margin: 4px 0;
    border-top: none;
}
.fb-filtercard {
    padding: var(--space-3) var(--card-pad);
}
/* EmptyState 挂 card 类做背景 UI：EmptyState 自带内边距，卡片 padding 归零避免双层 */
.fb-empty-card {
    padding: 0;
}
.fb-list-skeleton {
    padding: var(--space-3) var(--card-pad);
}
.fb-list-skeleton :deep(.skeleton-row) {
    height: 64px;
}
.fb-empty-card :deep(.empty-state-action) {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-2);
}
.fb-filters {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
}
/* 类型/状态两个筛选下拉并排等宽（横竖排并用），窄窗自动换行 */
.fb-filters :deep(.select-menu-btn) {
    flex: 1 1 200px;
    width: auto;
    min-width: 160px;
}
.fb-filters .input {
    flex: 1;
    min-width: 180px;
}
.fb-row {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    text-align: left;
    cursor: pointer;
    width: 100%;
    padding: var(--space-3) var(--card-pad);
    transition: border-color var(--motion-fast), background var(--motion-fast);
}
/* 行 hover 统一规则（GameView .installed-row「整组苏醒」定型，横向 F）：
   卡片行用 card 底同色叠加 var(--hover)，去掉位移与 accent 边框（行 hover 不点亮主操作）；
   行内无按钮组，无苏醒对象 */
.fb-row:hover,
.fb-row:focus-within {
    background-color: var(--surface-content);
    background-image: linear-gradient(var(--hover), var(--hover));
}
.fb-row-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
}
.fb-row-title {
    font-size: var(--text-md);
    font-weight: 600;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.fb-row-meta {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
    font-size: var(--text-xs);
}
.fb-row-right {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 4px;
}
.fb-pager {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    padding: var(--space-2) 0;
}
/* 反馈类型：一行胶囊。类型只是提交时的一个字段，
   早前做成三列大卡网格（每张还要占两行文字），弹层被类型区吃掉大半高度。 */
.fb-kind-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
}
.fb-kind-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 11px;
    font-size: var(--text-xs);
    color: var(--text-dim);
    background: var(--card-2);
    border: 1px solid var(--border);
    border-radius: 999px;
    cursor: pointer;
    transition: border-color var(--motion-fast), color var(--motion-fast), background var(--motion-fast);
}
.fb-kind-pill:hover {
    color: var(--text);
    border-color: var(--border-strong, var(--border));
}
.fb-kind-pill.sel {
    color: var(--accent);
    background: var(--accent-soft);
    border-color: var(--accent);
    font-weight: 600;
}
.fb-kind-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
}

/* ---- 账号设置（UID / 昵称 / 头像）---- */
/* 顶栏用户入口：头像 + 名字，点开进账号设置 */
.fb-userchip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 10px 3px 3px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--card);
    color: var(--text);
    font-size: var(--text-xs);
    cursor: pointer;
    max-width: 160px;
    transition: border-color var(--motion-fast), background var(--motion-fast);
}
.fb-userchip:hover {
    border-color: var(--accent);
    background: var(--card-2);
}
.fb-userchip-av {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    flex-shrink: 0;
    object-fit: cover;
    background: var(--accent-soft);
}
.fb-userchip-fb {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--accent);
    font-weight: 700;
}
.fb-userchip-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}

.fb-acc-id {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    margin-bottom: 12px;
    background: var(--card-2);
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
}
.fb-acc-uid {
    font-family: var(--font-mono);
    font-size: var(--text-sm, 14px);
    color: var(--accent);
    font-weight: 700;
}

.fb-acc-avatar-row {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 14px;
}
/* 预览框兼作放置区：拖拽是最直接的交互，点击也保留 */
.fb-acc-avatar {
    width: 82px;
    height: 82px;
    border-radius: 50%;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--accent-soft) center / cover no-repeat;
    color: var(--accent);
    font-size: 28px;
    font-weight: 700;
    cursor: pointer;
    position: relative;
    overflow: hidden;
    outline: 2px dashed transparent;
    outline-offset: 3px;
    transition: outline-color var(--motion-fast), transform var(--motion-fast);
}
.fb-acc-avatar:hover {
    outline-color: var(--accent);
}
.fb-acc-avatar.dragging {
    outline-color: var(--accent);
    transform: scale(1.03);
}
.fb-acc-drop {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.45);
    color: #fff;
    font-size: var(--text-xs);
    font-weight: 600;
}
.fb-acc-avatar-side {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
}
.fb-acc-nick {
    display: flex;
    flex-direction: column;
    gap: 4px;
}
.fb-hint {
    margin: 8px 0 0;
    padding: 8px 12px;
    font-size: var(--text-xs);
    background: var(--accent-soft);
    border-left: 3px solid var(--accent);
    border-radius: var(--radius-sm);
    color: var(--text);
}
.fb-check {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-xs);
    color: var(--text-dim);
    margin-top: var(--space-2);
    cursor: pointer;
}
.fb-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 8px;
}
.fb-field-label {
    font-size: var(--text-xs);
    color: var(--text-dim);
}
.fb-required {
    color: var(--danger);
}
.fb-field .fb-err {
    margin: 0;
}
.fb-field-hint {
    margin: 0;
    font-size: var(--text-xs);
    color: var(--text-dim);
}
.fb-inline-error {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-3) var(--card-pad);
}
.fb-inline-error p {
    margin: 2px 0 0;
}
.fb-error-actions {
    display: flex;
    flex-shrink: 0;
    gap: var(--space-2);
}
.fb-login-copy {
    text-align: center;
}
.fb-login-actions {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 100%;
}
.fb-logpreview {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    font-size: var(--text-xs);
    padding: 2px 0 0 22px;
}
.fb-files {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    margin-top: var(--space-2);
}
/* 拖放区：悬停/拖入时明确高亮，符合"悬浮反馈"要求 */
.fb-drop {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    font-size: var(--text-xs);
    color: var(--text-dim);
    background: var(--card-2);
    border: 1px dashed var(--border);
    border-radius: var(--radius-sm);
    cursor: pointer;
    transition: border-color var(--motion-fast), color var(--motion-fast), background var(--motion-fast);
}
.fb-drop:hover {
    color: var(--text);
    border-color: var(--accent);
}
.fb-drop.sel {
    color: var(--accent-2);
    background: var(--accent-soft);
    border-color: var(--accent);
}
.fb-err {
    color: var(--danger);
    font-size: var(--text-xs);
    margin: var(--space-2) 0 0;
}
.fb-receipt {
    text-align: center;
}
.fb-receipt-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    justify-content: center;
    margin: var(--space-2) 0;
}
.fb-receipt-row label {
    font-size: var(--text-xs);
    color: var(--text-dim);
}
.fb-receipt-row code {
    background: var(--card-2);
    padding: 4px 10px;
    border-radius: var(--radius-sm);
    font-family: var(--font-mono);
    font-size: var(--text-sm);
    color: var(--text);
    word-break: break-all;
}
.fb-secret {
    font-size: var(--text-xs) !important;
}
.fb-textview {
    max-height: 60vh;
    overflow: auto;
    background: var(--card-2);
    border-radius: var(--radius-sm);
    padding: var(--space-3);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    line-height: 1.6;
    white-space: pre-wrap;
    word-break: break-all;
    color: var(--text);
    margin: 0;
}
@media (max-width: 660px) {
    .fb-kind-pill {
        padding: 5px 9px;
    }
    .fb-inline-error {
        align-items: stretch;
        flex-direction: column;
    }
}
</style>
