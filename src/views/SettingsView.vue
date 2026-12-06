<script setup lang="ts">
import {
    computed,
    defineAsyncComponent,
    h,
    nextTick,
    onBeforeUnmount,
    onMounted,
    onUnmounted,
    ref,
    watch
} from 'vue';
import UpdateDialogShell from '../components/UpdateDialogShell.vue';
const ThirdPartyNotices = defineAsyncComponent(() => import('../components/ThirdPartyNotices.vue'));
import {
    addCustomJava,
    applyLocalUpdate,
    applyPendingUpdate,
    cancelJavaScan,
    checkUpdate,
    errText,
    getPendingUpdate,
    getSettings,
    getSystemInfo,
    getUpdateState,
    hideJava,
    installPlugin,
    listJava,
    listPlugins,
    listUpdateReleases,
    onProgress,
    openPluginsDir,
    pickAddJava,
    pickLocalUpdateFile,
    refreshJava,
    removePlugin,
    restoreUpdateBackup,
    selectDir,
    setDownloadFolder,
    setPluginEnabled
} from '../api';
import { store, toast } from '../store';
import AppearanceThemeCard from '../components/AppearanceThemeCard.vue';
import BrandFaceCard from '../components/BrandFaceCard.vue';
import UpdateSources from '../components/UpdateSources.vue';
import { autoMemoryMB } from '@shared/memory';
import MemoryOrganizer from '../components/MemoryOrganizer.vue';
import type {
    LocalUpdateCheck,
    PluginInfo,
    ReleaseInfo,
    Settings,
    UpdateStateInfo
} from '@shared/types';
import {
    DEFAULT_TOPBAR_MOTTO,
    MAX_TOPBAR_MOTTO_LENGTH,
    topbarMottoText
} from '@shared/types';
import { QQ_GROUP_NUMBER } from '@shared/branding';
import { useMotion } from '../motion';
const { systemReduced } = useMotion();
import { usePlatformUpdate } from '../composables/usePlatformUpdate';
const { systemInstaller, installAction, updateReadyMessage } = usePlatformUpdate();
const systemMotionHelp =
    window.kamucl.platform === 'darwin'
        ? '若需要动画，请在系统设置 → 辅助功能 → 显示中关闭“减少动态效果”。'
        : window.kamucl.platform === 'win32'
          ? '若需要动画，请在 Windows 设置 → 辅助功能 → 视觉效果开启动画效果。'
          : '若需要动画，请检查本机桌面的辅助功能或动画设置。';
import HomeLayoutEditor from '../components/HomeLayoutEditor.vue';
import SelectMenu from '../components/SelectMenu.vue';
import EmptyState from '../components/EmptyState.vue';
import UiGlyph from '../components/UiGlyph.vue';
import {
    settingsCatalog,
    settingsCategories,
    settingsScopes,
    scopeOfCategory,
    searchSettings,
    type SettingsCategory,
    type SettingsScope
} from '@shared/settingsCatalog';
import { updateSettings } from '../settingsUpdates';
import { refreshInstalled } from '../store';

const page = ref<HTMLElement | null>(null);
/** 精确输入框自动聚焦 */
const vFocus = { mounted: (el: HTMLElement) => el.focus() };
const settingsQuery = ref('');
const searchMatches = computed(() => searchSettings(settingsQuery.value));
const savedCategory = sessionStorage.getItem('kamucl.settings.category');
const category = ref<SettingsCategory>(
    settingsCategories.find((c) => c.id === savedCategory)?.id ?? 'appearance'
);
const scope = computed(() => scopeOfCategory(category.value));
const visibleCategories = computed(() => settingsCategories.filter((c) => c.scope === scope.value));
const lastCategories: Record<SettingsScope, SettingsCategory> = {
    launcher: 'appearance',
    game: 'game'
};
lastCategories[scope.value] = category.value;
function selectScope(id: SettingsScope) {
    void selectCategory(lastCategories[id]);
}
const positions = new Map<string, number>();
let navigation = 0;
function scroller() {
    return page.value?.querySelector<HTMLElement>('.settings-body');
}
async function selectCategory(id: SettingsCategory) {
    const ticket = ++navigation;
    const scroll = scroller();
    positions.set(category.value, scroll?.scrollTop ?? 0);
    category.value = id;
    lastCategories[scopeOfCategory(id)] = id;
    settingsQuery.value = '';
    sessionStorage.setItem('kamucl.settings.category', id);
    await nextTick();
    if (ticket === navigation && scroll)
        scroll.scrollTop = Math.min(
            positions.get(id) ?? 0,
            Math.max(0, scroll.scrollHeight - scroll.clientHeight)
        );
}
async function jumpSetting(id: string) {
    const item = settingsCatalog.find((item) => item.id === id);
    if (!item) return;
    await selectCategory(item.category);
    const target = page.value?.querySelector<HTMLElement>('[data-section="' + id + '"]');
    if (!target) return;
    if (target.tagName === 'DETAILS') (target as HTMLDetailsElement).open = true;
    // Reveal only the path to the result, never expand every advanced setting below it.
    for (
        let parent = target.parentElement;
        parent && parent !== scroller();
        parent = parent.parentElement
    ) {
        if (parent.tagName === 'DETAILS') (parent as HTMLDetailsElement).open = true;
    }
    await nextTick();
    target.setAttribute('tabindex', '-1');
    const body = scroller();
    if (body)
        body.scrollTop +=
            target.getBoundingClientRect().top - body.getBoundingClientRect().top - 12;
    target.focus({ preventScroll: true });
}
async function revealSection() {
    if (!store.settings || !store.settingsSection) return;
    const id = store.settingsSection;
    store.settingsSection = '';
    await jumpSetting(id);
}
onMounted(revealSection);
watch([() => store.settingsSection, () => !!store.settings], revealSection, { flush: 'post' });

// ---------------- 保存 ----------------
const settingPending = ref<Record<string, number>>({});
const settingErrors = ref<Record<string, string>>({});
const settingTickets = new Map<string, number>();
const isSettingBusy = (key: string) => (settingPending.value[key] ?? 0) > 0;
const SettingFeedback = (props: { busy?: boolean; error?: string }) => {
    if (props.error)
        return h('span', { class: 'group-error setting-feedback', role: 'alert' }, props.error);
    if (props.busy)
        return h('span', { class: 'muted setting-feedback', role: 'status' }, '保存中…');
    return null;
};
async function save(patch: Partial<Settings>) {
    const key = Object.keys(patch)[0];
    if (!key) return;
    const ticket = (settingTickets.get(key) ?? 0) + 1;
    settingTickets.set(key, ticket);
    settingPending.value = {
        ...settingPending.value,
        [key]: (settingPending.value[key] ?? 0) + 1
    };
    settingErrors.value = { ...settingErrors.value, [key]: '' };
    try {
        await updateSettings(patch);
    } catch (e) {
        if (settingTickets.get(key) === ticket)
            settingErrors.value = {
                ...settingErrors.value,
                [key]: '保存失败：' + errText(e)
            };
    } finally {
        settingPending.value = {
            ...settingPending.value,
            [key]: Math.max(0, (settingPending.value[key] ?? 1) - 1)
        };
    }
}

async function changeWindowFit(event: Event) {
    const input = event.target as HTMLInputElement;
    if (isSettingBusy('uiWindowAutoFit')) {
        input.checked = store.settings?.uiWindowAutoFit === true;
        return;
    }
    await save({ uiWindowAutoFit: input.checked });
    input.checked = store.settings?.uiWindowAutoFit === true;
}

// ---------------- 顶栏标语 ----------------
/** 输入框本地草稿：保存是异步的，直接绑设置会让光标位置抖动 */
const mottoInput = ref<HTMLInputElement>();
const mottoDraft = ref(store.settings?.topbarMotto ?? '');
/** 只在焦点不在输入框时回填，避免用户打字途中被远端回包覆盖 */
watch(
    () => store.settings?.topbarMotto,
    (value) => {
        if (document.activeElement !== mottoInput.value) mottoDraft.value = value ?? '';
    },
    { immediate: true }
);
const mottoPlaceholder = DEFAULT_TOPBAR_MOTTO;
const mottoTooLong = computed(() => [...mottoDraft.value.trim()].length > MAX_TOPBAR_MOTTO_LENGTH);
/** 存储口径：留空或与默认句相同时写空串，交给前端回落默认文案 */
function commitMotto() {
    const text = topbarMottoText(mottoDraft.value);
    const stored = text === DEFAULT_TOPBAR_MOTTO ? '' : text;
    mottoDraft.value = stored;
    void save({ topbarMotto: stored });
}
function resetMotto() {
    mottoDraft.value = '';
    void save({ topbarMotto: '' });
}
/** 输入时按上限硬截断：maxlength 对粘贴/输入法组合串不一定生效，这里兜一层 */
function onMottoInput(event: Event) {
    const input = event.target as HTMLInputElement;
    const clipped = [...input.value].slice(0, MAX_TOPBAR_MOTTO_LENGTH).join('');
    if (clipped !== input.value) input.value = clipped;
    mottoDraft.value = clipped;
}

const defaultDownloadFolder = computed(
    () =>
        store.settings?.folders.find((folder) => folder.isDefault)?.path ||
        store.settings?.activeFolder ||
        store.settings?.gameDir ||
        ''
);
const canRememberWindow = window.kamucl.platform === 'win32';
/** Acrylic 玻璃只有 Windows 有；这档开关在 macOS/Linux 上无意义，直接不显示 */
const isWindows = window.kamucl.platform === 'win32';
async function toggleWindowSize(event: Event) {
    const input = event.target as HTMLInputElement;
    if (!store.settings || isSettingBusy('rememberGameWindowSize')) {
        input.checked = store.settings?.rememberGameWindowSize === true;
        return;
    }
    await save({ rememberGameWindowSize: input.checked });
    input.checked = store.settings?.rememberGameWindowSize === true;
}
const downloadFolderBusy = ref(false);
const downloadFolderError = ref('');
async function applyDownloadFolder(folder: string) {
    if (!folder || downloadFolderBusy.value) return;
    downloadFolderBusy.value = true;
    downloadFolderError.value = '';
    let committed = false;
    try {
        const folders = await setDownloadFolder(folder);
        committed = true;
        const selected = folders.find((item) => item.isDefault)!.path;
        if (store.settings)
            store.settings = {
                ...store.settings,
                folders,
                activeFolder: selected,
                gameDir: selected
            };
        store.settings = await getSettings();
        store.resourceVersionId = '';
        await refreshInstalled();
        toast(
            '默认下载位置已更改；已有游戏目录和存档保留，正在下载的任务继续使用原位置',
            'success'
        );
    } catch (error) {
        downloadFolderError.value = committed
            ? '下载位置已保存，但列表暂未刷新。请重新打开页面重试：' + errText(error)
            : '更改失败：' + errText(error);
    } finally {
        downloadFolderBusy.value = false;
    }
}
async function chooseNewDownloadFolder() {
    if (downloadFolderBusy.value) return;
    downloadFolderBusy.value = true;
    downloadFolderError.value = '';
    try {
        const selected = await selectDir();
        downloadFolderBusy.value = false;
        if (selected) await applyDownloadFolder(selected);
    } catch (error) {
        downloadFolderError.value = '选择文件夹失败：' + errText(error);
    } finally {
        downloadFolderBusy.value = false;
    }
}

// ---------------- 缓存管理 ----------------
// 与 PCL 的 `Cache\` 目录同口径：只清理可重建的缓存，不碰存档/模组/配置。
interface CacheEntry {
    name: string;
    files: number;
    bytes: number;
    maxFiles: number;
    maxBytes: number;
    path: string;
}
const cacheEntries = ref<CacheEntry[]>([]);
const cacheTotal = ref(0);
const cacheBusy = ref(false);
const cacheLoading = ref(false);
const cacheClearingName = ref<string | null>(null);
const cacheError = ref('');
const CACHE_LABELS: Record<string, string> = {
    'mod-icons-v1': 'MOD 图标',
    'mod-fingerprints-v1': 'MOD 文件指纹',
    'projection-meta-v1.json': '投影列表元数据',
    'screenshot-cache': '截图缩略图',
    'map-tile-cache': '世界地图瓦片',
    'feedback-cache': '反馈附件'
};
function cacheLabel(name: string): string {
    return CACHE_LABELS[name] ?? name;
}
function formatBytes(n: number): string {
    if (!Number.isFinite(n) || n <= 0) return '0 B';
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
    if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
    return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`;
}
async function loadCacheStats() {
    if (cacheLoading.value) return;
    cacheLoading.value = true;
    cacheError.value = '';
    try {
        const stats = (await window.kamucl.invoke('cache:stats')) as {
            entries: CacheEntry[];
            totalBytes: number;
        };
        cacheEntries.value = stats.entries ?? [];
        cacheTotal.value = stats.totalBytes ?? 0;
    } catch (e) {
        cacheError.value = '读取缓存清单失败：' + errText(e);
    } finally {
        cacheLoading.value = false;
    }
}
async function clearCache(name = '') {
    if (cacheBusy.value || cacheLoading.value) return;
    cacheBusy.value = true;
    cacheClearingName.value = name;
    cacheError.value = '';
    try {
        const result = (await window.kamucl.invoke('cache:clear', name)) as {
            freedBytes: number;
        };
        toast(
            name
                ? `已清理「${cacheLabel(name)}」，释放 ${formatBytes(result.freedBytes)}`
                : `已清理全部缓存，释放 ${formatBytes(result.freedBytes)}`,
            'success'
        );
        await loadCacheStats();
    } catch (e) {
        cacheError.value = '清理缓存失败：' + errText(e);
    } finally {
        cacheBusy.value = false;
        cacheClearingName.value = null;
    }
}
onMounted(() => void loadCacheStats());

// ---------------- 关于与更新 ----------------
const appVersion = __APP_VERSION__;
const showLicenses = ref(false);
const updateCheckState = ref<'idle' | 'checking' | 'latest' | 'failed'>('idle');
const updateCheckError = ref('');
let lastManualCheck = 0;

async function onCheckUpdate() {
    const now = Date.now();
    if (now - lastManualCheck < 5 * 60_000 && updateCheckState.value === 'latest') return;
    lastManualCheck = now;
    updateCheckState.value = 'checking';
    updateCheckError.value = '';
    try {
        const r = await checkUpdate(true);
        if (r.ok && r.hasUpdate && r.release) {
            updateCheckState.value = 'idle';
            // 更新弹窗已经给出结果，避免再叠加同内容通知。
            store.updatePrompt = { release: r.release, rollback: false };
        } else if (r.ok) {
            updateCheckState.value = 'latest';
            // Result remains visible beside the check button; no duplicate success toast.
        } else {
            // 仅真实失败（断网/更新源不可达）才走这里，已记日志；带 reason 时优先展示（如平台不支持）
            updateCheckState.value = 'failed';
            updateCheckError.value = r.reason || '检查失败：断网或更新源不可达（已记日志）';
        }
    } catch {
        updateCheckState.value = 'failed';
        updateCheckError.value = '检查失败：断网或更新源不可达（已记日志）';
    }
}

// 版本回退
const rollback = ref<{
    open: boolean;
    loading: boolean;
    list: ReleaseInfo[];
    selected: string;
    error: string;
}>({
    open: false,
    loading: false,
    list: [],
    selected: '',
    error: ''
});
async function openRollback() {
    rollback.value.open = true;
    rollback.value.loading = true;
    rollback.value.error = '';
    rollback.value.list = [];
    rollback.value.selected = '';
    try {
        rollback.value.list = (await listUpdateReleases()).filter((r) => r.version !== appVersion);
    } catch (e) {
        rollback.value.error = '获取历史版本失败：' + errText(e);
    } finally {
        rollback.value.loading = false;
    }
}
function confirmRollback() {
    const release = rollback.value.list.find((r) => r.version === rollback.value.selected);
    rollback.value.open = false;
    if (!release) return;
    store.updatePrompt = { release, rollback: true };
}
function releaseSummary(body: string): string {
    const first =
        (body || '')
            .split(/\r?\n/)
            .map((s) => s.replace(/^(?:#+|[-*])\s*/, '').trim())
            .filter((s) => s && !/^(?:KAMUCL|WUHUICL)\s+v?[\d.]+$/i.test(s))[0] ?? '';
    return first.length > 60 ? first.slice(0, 60) + '…' : first;
}
function releaseDate(value: string): string {
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return '';
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

// 还原到更新前的版本
const updateState = ref<UpdateStateInfo | null>(null);
const restoringBackup = ref(false);
const restoreError = ref('');
// 已就绪待安装的更新（下次启动时应用，也可立即安装）
const pendingUpdate = ref<{ release: ReleaseInfo; file: string } | null>(null);
const pendingUpdateBusy = ref(false);
const pendingUpdateError = ref('');
async function refreshUpdateState() {
    try {
        updateState.value = await getUpdateState();
    } catch {
        updateState.value = null;
    }
    try {
        pendingUpdate.value = await getPendingUpdate();
    } catch {
        pendingUpdate.value = null;
    }
}
async function onRestoreBackup() {
    if (!updateState.value || restoringBackup.value) return;
    restoringBackup.value = true;
    restoreError.value = '';
    try {
        await restoreUpdateBackup();
        await refreshUpdateState();
        toast('备份已准备，下次手动启动时恢复', 'success');
    } catch (e) {
        restoreError.value = '还原失败：' + errText(e);
    } finally {
        restoringBackup.value = false;
    }
}
async function onApplyPending() {
    if (pendingUpdateBusy.value) return;
    pendingUpdateBusy.value = true;
    pendingUpdateError.value = '';
    try {
        await applyPendingUpdate();
        toast(updateReadyMessage(), 'success');
    } catch (e) {
        pendingUpdateError.value = '安装失败：' + errText(e);
    } finally {
        pendingUpdateBusy.value = false;
    }
}

// 从本地文件安装更新
const localUpdate = ref<{
    check: LocalUpdateCheck;
    confirming: boolean;
    applying: boolean;
    error: string;
} | null>(null);
const localUpdateBusy = ref(false);
const localUpdateError = ref('');
async function onPickLocalUpdate() {
    if (localUpdateBusy.value) return;
    localUpdateBusy.value = true;
    localUpdateError.value = '';
    try {
        const check = await pickLocalUpdateFile();
        if (!check) return;
        localUpdate.value = { check, confirming: true, applying: false, error: '' };
    } catch (e) {
        localUpdateError.value = '校验安装包失败：' + errText(e);
    } finally {
        localUpdateBusy.value = false;
    }
}
function dismissLocalUpdate() {
    if (!localUpdate.value?.applying) localUpdate.value = null;
}
async function confirmLocalUpdate() {
    const lu = localUpdate.value;
    if (!lu || lu.applying) return;
    lu.applying = true;
    lu.error = '';
    try {
        await applyLocalUpdate(lu.check);
        await refreshUpdateState();
        localUpdate.value = null;
        toast(updateReadyMessage('本地更新已准备'), 'success');
    } catch (e) {
        lu.error = '安装更新失败：' + errText(e);
    } finally {
        lu.applying = false;
    }
}

onMounted(() => {
    refreshUpdateState();
    void nextTick(() => {
        const content = document.querySelector<HTMLElement>('.content');
        if (content)
            content.scrollTop = Number(sessionStorage.getItem('kamucl.settings.scrollTop')) || 0;
    });
});
onBeforeUnmount(() => {
    const content = document.querySelector<HTMLElement>('.content');
    if (content) sessionStorage.setItem('kamucl.settings.scrollTop', String(content.scrollTop));
});

// ---------------- 功能管理 ----------------
const featureToggles = [
    { key: 'mods', label: '模组（资源管理）' },
    { key: 'packs', label: '资源包' },
    { key: 'shaders', label: '光影包' },
    { key: 'recordings', label: '录像' },
    { key: 'screenshots', label: '截图' },
    { key: 'servers', label: '服务器' },
    { key: 'friends', label: '联机' },
    { key: 'skins', label: '皮肤' },
    { key: 'community', label: '社区资源' }
];

function onToggleFeature(key: string, enabled: boolean) {
    const cur = store.settings?.disabledFeatures ?? [];
    const next = enabled ? cur.filter((k) => k !== key) : [...new Set([...cur, key])];
    void save({ disabledFeatures: next });
}

// ---------------- 主题 ----------------
// ---------------- Java 列表 ----------------
const javas = ref<Awaited<ReturnType<typeof listJava>>>([]);
const javaLoading = ref(true);
const javaError = ref('');
const javaRefreshing = ref(false);
const javaCancelling = ref(false);
const javaScanText = ref('');
const javaScanProgress = ref(0);
const javaScanFeedback = ref<{ tone: 'info' | 'error'; text: string } | null>(null);
const javaAdding = ref(false);
const javaCustomInput = ref('');
const javaAddError = ref('');
const javaHidingPath = ref('');
const javaManageError = ref('');

async function onRefreshJava(refresh = true, announce = true) {
    javaScanFeedback.value = null;
    if (javaRefreshing.value) {
        javaCancelling.value = true;
        try {
            const cancelled = await cancelJavaScan();
            javaScanFeedback.value = {
                tone: 'info',
                text: cancelled ? '已请求取消 Java 扫描' : '扫描任务已结束'
            };
        } catch (e) {
            javaScanFeedback.value = {
                tone: 'error',
                text: '取消扫描失败：' + errText(e)
            };
        } finally {
            javaCancelling.value = false;
        }
        return;
    }
    javaRefreshing.value = true;
    javaScanText.value = '正在准备扫描全部本地固定磁盘…';
    javaScanProgress.value = 0;
    try {
        javas.value = await refreshJava(refresh);
        if (announce) javaScanFeedback.value = { tone: 'info', text: 'Java 扫描完成' };
    } catch (e) {
        const message = errText(e);
        const cancelled = /取消|abort/i.test(message);
        javaScanFeedback.value = {
            tone: cancelled ? 'info' : 'error',
            text: cancelled ? 'Java 扫描已取消' : '扫描失败：' + message
        };
    } finally {
        javaRefreshing.value = false;
        javaCancelling.value = false;
    }
}

async function onAddJava() {
    if (javaAdding.value) return;
    javaAdding.value = true;
    javaAddError.value = '';
    try {
        const p = javaCustomInput.value.trim();
        if (p) {
            // 备选路径：手动输入完整路径（仍走 -version 校验）
            await addCustomJava(p);
            javaCustomInput.value = '';
            javas.value = await listJava();
        } else {
            // 主路径：系统文件选择器定位 java.exe（空输入时点击「添加」即弹选择框）
            const list = await pickAddJava();
            if (!list) return; // 用户取消选择
            javas.value = list;
        }
        toast('已添加 Java', 'success');
    } catch (e) {
        javaAddError.value = errText(e);
    } finally {
        javaAdding.value = false;
    }
}

async function onHideJava(p: string) {
    if (javaHidingPath.value) return;
    javaHidingPath.value = p;
    javaManageError.value = '';
    try {
        await hideJava(p);
        javas.value = await listJava();
    } catch (e) {
        javaManageError.value = '隐藏 Java 失败：' + errText(e);
    } finally {
        javaHidingPath.value = '';
    }
}

async function loadJavaList() {
    if (javaLoading.value) return;
    javaLoading.value = true;
    javaError.value = '';
    try {
        javas.value = await listJava();
    } catch (e) {
        javaError.value = errText(e);
    } finally {
        javaLoading.value = false;
    }
}

onMounted(async () => {
    await loadJavaList();
    // 先立即展示缓存/快速扫描结果，再在后台补齐固定磁盘扫描；有新鲜缓存时会立即返回。
    void onRefreshJava(false, false);
});

const stopJavaProgress = onProgress((event) => {
    if (event.stage !== 'java-scan') return;
    javaScanText.value = event.text;
    javaScanProgress.value = Math.max(0, Math.min(1, event.overall ?? event.progress));
});
onUnmounted(stopJavaProgress);

const javaLabel = (j: { major: number; path: string; version: string; architecture?: string }) =>
    `Java ${j.major}（${j.version} · ${j.architecture ?? '未知架构'}）· ${j.path}`;

/** Java 路径下拉选项（原生 select → SelectMenu，UI_SYSTEM §5）：首项固定「自动选择」 */
const javaPathOptions = computed(() => [
    {
        value: '',
        label: '自动选择（推荐）',
        description: javas.value.length ? undefined : '未检测到本机 Java'
    },
    ...javas.value.map((j) => ({ value: j.path, label: javaLabel(j) }))
]);
const javaSelectDisabled = computed(
    () =>
        javaLoading.value ||
        store.settings?.javaAuto === true ||
        !javas.value.length ||
        isSettingBusy('javaPath')
);
function onJavaPathChange(value: string) {
    if (javaSelectDisabled.value) return;
    store.settings!.javaPath = value;
    void save({ javaPath: value });
}

/** 分辨率模式下拉选项（原生 select → SelectMenu，UI_SYSTEM §5） */
const resolutionModeOptions = [
    { value: 'windowed', label: '窗口化' },
    { value: 'maximized', label: '最大化' },
    { value: 'fullscreen', label: '全屏' }
];
function onResolutionModeChange(value: string) {
    if (isSettingBusy('resolution')) return;
    store.settings!.resolution.mode = value as Settings['resolution']['mode'];
    void saveResolution();
}

// ---------------- 内存分配（自动/手动） ----------------
const MEM_MIN = 1024;
/** 滑块步长 512MB（0.5GB，粗调节）；精细调节用数值输入框（0.25GB 精度） */
const MEM_STEP = 512;
/** 给系统预留的内存（信息展示与“启动前整理”提示用） */
const SYS_RESERVE_MB = 1024;
/** 滑块上限：按物理总量分档（照 PCL），不随当前可用内存浮动——
 *  否则系统后台一忙，上限就缩到已分配值以下，滑块会"越拉越小"。 */
const memMax = ref(16384);
/** 物理内存总量（自动分配与信息展示用） */
const memTotal = ref(0);
/** 当前可用内存（信息展示，可手动刷新） */
const memFree = ref(0);
const systemInfoBusy = ref(false);
const systemInfoError = ref('');
/** 双单位显示：整 G 只显示 G（如 2G），非整 G 显示「MB（x.xxG）」 */
const fmtMem = (mb: number) =>
    mb % 1024 === 0 ? `${mb / 1024}G` : `${mb}MB（${(mb / 1024).toFixed(2)}G）`;

/** 物理总量 → 可分配上限（MB）：留 1GB 给系统与其它程序，向下取 512MB 整 */
function memoryCeiling(totalMB: number): number {
    if (totalMB <= 0) return 16384;
    const usable = Math.max(MEM_MIN, totalMB - SYS_RESERVE_MB);
    return Math.floor(usable / MEM_STEP) * MEM_STEP;
}

async function refreshSystemInfo(): Promise<void> {
    if (systemInfoBusy.value) return;
    systemInfoBusy.value = true;
    systemInfoError.value = '';
    try {
        const info = await getSystemInfo();
        memTotal.value = info.totalMemMB;
        memFree.value = info.freeMemMB;
        memMax.value = memoryCeiling(info.totalMemMB);
        // 手动值超出真实内存（换机/降配后）时夹回物理上限
        const s = store.settings;
        if (s && s.memoryMB > memMax.value) {
            s.memoryMB = memMax.value;
            void save({ memoryMB: memMax.value });
        }
    } catch (e) {
        systemInfoError.value = '读取内存信息失败：' + errText(e);
    } finally {
        systemInfoBusy.value = false;
    }
}
onMounted(refreshSystemInfo);

const memoryAuto = computed(() => store.settings?.memoryAuto === true);
function onMemoryAutoChange(on: boolean): void {
    store.settings!.memoryAuto = on;
    void save({ memoryAuto: on });
}
/** 自动分配的当前计算值（展示用） */
const autoMemMB = computed(() => autoMemoryMB(memTotal.value || 16384));
const autoMemoryText = computed(() => (memTotal.value ? fmtMem(autoMemMB.value) : '…'));

/** 手动值超过当前可用内存：红色警告（崩溃风险） */
const memoryOverFree = computed(() => {
    const mb = store.settings?.memoryMB ?? 0;
    return memFree.value > 0 && mb > memFree.value;
});

const memoryMaxText = computed(() => fmtMem(memMax.value));
const memoryText = computed(() => {
    if (memoryAuto.value) return `自动（${fmtMem(autoMemMB.value)}）`;
    // 拖动中显示预览值（按 0.5GB 步进预览取整），松手后稳定为生效值
    if (memPreview.value != null) return fmtMem(Math.round(memPreview.value / MEM_STEP) * MEM_STEP);
    return fmtMem(store.settings?.memoryMB ?? 0);
});
const memoryInfoText = computed(() =>
    memTotal.value
        ? `已用 ${fmtMem(Math.max(0, memTotal.value - memFree.value))} · 可用 ${fmtMem(memFree.value)} · 总计 ${fmtMem(memTotal.value)}`
        : '正在读取本机内存信息…'
);

// ---------------- 自定义内存滑块（拖动＝预览+比例基准冻结，松手＝生效+一次性重算校准） ----------------
const memTrack = ref<HTMLElement | null>(null);
const memDragging = ref(false);
/** 拖动预览值（MB，无级原始值；拖动中只驱动它，生效值 store.settings.memoryMB 全程不动） */
const memPreview = ref<number | null>(null);
/**
 * 拖动开始时刻度基准快照：{ 上限 max }。
 * 整个拖动过程冻结——可用内存浮动、右侧数值宽度变化一律不得影响进度条总长度与比例映射。
 * （根因实证：拖动中上限随可用内存浮动/数值位数挤压轨道 → 同一位置映射比例前后不一致 = 来回抖动）
 */
const memBaseline = ref<{ max: number; span: number } | null>(null);

/** 当前刻度基准：拖动中用冻结快照，其余时候用实时值 */
const memScaleMax = computed(() => memBaseline.value?.max ?? memMax.value);
const memScaleSpan = computed(
    () => memBaseline.value?.span ?? Math.max(memMax.value, MEM_MIN + MEM_STEP) - MEM_MIN
);

/** 指针位置 → 无级原始 MB（不取整不钳制，取整与钳制只在预览显示与最终提交时发生） */
function memRawFromClientX(clientX: number): number {
    const track = memTrack.value;
    if (!track) return store.settings?.memoryMB ?? MEM_MIN;
    const rect = track.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    return MEM_MIN + ratio * memScaleSpan.value;
}

function onMemThumbDown(e: PointerEvent) {
    if (isSettingBusy('memoryMB')) return;
    e.preventDefault();
    e.stopPropagation();
    memDragging.value = true;
    // 快照冻结刻度基准：整个拖动期间比例尺不许变
    const max = memMax.value;
    memBaseline.value = { max, span: Math.max(max, MEM_MIN + MEM_STEP) - MEM_MIN };
    memPreview.value = store.settings?.memoryMB ?? MEM_MIN;
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
}
function onMemPointerMove(e: PointerEvent) {
    if (!memDragging.value) return;
    memPreview.value = memRawFromClientX(e.clientX);
}
function onMemPointerUp() {
    if (!memDragging.value) return;
    memDragging.value = false;
    // 松手一次性生效：按冻结基准取整（0.5GB 步进）+钳制 + 保存；随后清预览与快照
    const raw = memPreview.value ?? store.settings?.memoryMB ?? MEM_MIN;
    const frozenMax = memBaseline.value?.max ?? memMax.value;
    memPreview.value = null;
    memBaseline.value = null;
    const v = Math.max(MEM_MIN, Math.min(Math.round(raw / MEM_STEP) * MEM_STEP, frozenMax));
    if (store.settings) {
        store.settings.memoryMB = v;
        void save({ memoryMB: v });
    }
    // 松手后允许以最新可用内存重算刻度并一次性校准（此时两值一致，不产生二次跳动）
    void refreshSystemInfo();
}

/** 数值输入（GB，支持 0.25 精度）；失焦/回车保存 */
const memoryInputGB = ref('');
const memoryEditing = ref(false);
function startMemoryEdit() {
    if (isSettingBusy('memoryMB')) return;
    memoryInputGB.value = String(((store.settings?.memoryMB ?? MEM_MIN) / 1024).toFixed(2)).replace(
        /\.?0+$/,
        ''
    );
    memoryEditing.value = true;
}
function commitMemoryEdit() {
    const gb = Number(memoryInputGB.value);
    memoryEditing.value = false;
    if (!Number.isFinite(gb) || gb <= 0) return;
    const mb = Math.round(Math.max(MEM_MIN / 1024, Math.min(gb, memMax.value / 1024)) * 1024);
    if (store.settings) {
        store.settings.memoryMB = mb;
        void save({ memoryMB: mb });
    }
}

/* 已填充段宽度百分比：拖动中跟随预览值（无级）+ 冻结比例基准，松手后跟随生效值 */
const memFillPct = computed(() => {
    const mb = memPreview.value ?? store.settings?.memoryMB ?? MEM_MIN;
    return Math.max(0, Math.min(100, ((mb - MEM_MIN) / memScaleSpan.value) * 100));
});

// ---------------- 分辨率 ----------------
const resolutionError = ref('');

async function saveResolution() {
    if (isSettingBusy('resolution')) return;
    const s = store.settings;
    if (!s) return;
    const width = Number(s.resolution.width);
    const height = Number(s.resolution.height);
    if (!Number.isInteger(width) || width < 854 || width > 7680) {
        resolutionError.value = '窗口宽度必须是 854–7680 之间的整数';
        return;
    }
    if (!Number.isInteger(height) || height < 480 || height > 4320) {
        resolutionError.value = '窗口高度必须是 480–4320 之间的整数';
        return;
    }
    resolutionError.value = '';
    s.resolution.fullscreen = s.resolution.mode === 'fullscreen';
    await save({ resolution: { ...s.resolution } });
}

// ---------------- 插件系统 ----------------
const plugins = ref<PluginInfo[]>([]);
const pluginsLoading = ref(false);
const pluginsError = ref('');
const pluginBusy = ref(false);
const pluginActionId = ref('');
const pluginError = ref('');
/** 有插件变更（启停/安装/删除）后需重载生效 */
const pluginDirty = ref(false);
const pluginConfirmRemove = ref('');
/** 模板里拿不到 window 级 location（Vue 模板全局白名单不含它），经此函数中转 */
function reloadLauncher() {
    location.reload();
}

async function loadPlugins() {
    if (pluginsLoading.value) return;
    pluginsLoading.value = true;
    pluginsError.value = '';
    try {
        plugins.value = await listPlugins();
    } catch (e) {
        pluginsError.value = '读取插件列表失败：' + errText(e);
    } finally {
        pluginsLoading.value = false;
    }
}
onMounted(() => void loadPlugins());

async function onInstallPlugin() {
    if (pluginBusy.value || pluginActionId.value) return;
    pluginBusy.value = true;
    pluginError.value = '';
    try {
        const before = plugins.value.length;
        plugins.value = await installPlugin();
        if (plugins.value.length > before) {
            pluginDirty.value = true;
            toast('插件已安装，重载启动器后生效', 'success');
        }
    } catch (e) {
        pluginError.value = '安装失败：' + errText(e);
    } finally {
        pluginBusy.value = false;
    }
}

async function onTogglePlugin(p: PluginInfo, enabled: boolean) {
    if (pluginActionId.value) return;
    pluginActionId.value = p.id;
    pluginError.value = '';
    try {
        plugins.value = await setPluginEnabled(p.id, enabled);
        pluginDirty.value = true;
    } catch (e) {
        p.enabled = !enabled;
        pluginError.value = '切换插件失败：' + errText(e);
    } finally {
        pluginActionId.value = '';
    }
}

async function onRemovePlugin(p: PluginInfo) {
    if (pluginConfirmRemove.value !== p.id) {
        pluginConfirmRemove.value = p.id;
        setTimeout(() => {
            if (pluginConfirmRemove.value === p.id) pluginConfirmRemove.value = '';
        }, 3000);
        return;
    }
    if (pluginActionId.value) return;
    pluginActionId.value = p.id;
    pluginError.value = '';
    try {
        plugins.value = await removePlugin(p.id);
        pluginDirty.value = true;
        pluginConfirmRemove.value = '';
        toast(`插件已移入回收站：${p.name}`, 'success');
    } catch (e) {
        pluginError.value = '删除失败：' + errText(e);
    } finally {
        pluginActionId.value = '';
    }
}
</script>

<template>
    <div data-ui="SettingsView:bf6b46a9d4d6" ref="page" class="page settings-page">
        <div data-ui="SettingsView:4348bca0a0cd" class="page-head">
            <h1 data-ui="SettingsView:23c5aeacd581" class="page-title">设置</h1>
        </div>

        <div data-ui="SettingsView:821acd5b45d3" class="settings-navigation">
            <label data-ui="SettingsView:213f2c95d295" class="settings-search"
                ><input
                    data-ui="SettingsView:a49601b2b97e"
                    v-model="settingsQuery"
                    class="input"
                    type="search"
                    placeholder="搜索：内存、Java、动画、下载…"
                    aria-label="搜索设置"
                    @keydown.esc="settingsQuery = ''"
            /></label>
            <nav data-ui="SettingsView:f6863d2b3382" class="settings-scopes" aria-label="设置范围">
                <button
                    data-ui="SettingsView:5b5d344ab29c"
                    v-for="item in settingsScopes"
                    :key="item.id"
                    class="btn btn-ghost"
                    :aria-current="scope === item.id ? 'page' : undefined"
                    @click="selectScope(item.id)"
                >
                    {{ item.label }}
                </button>
            </nav>
            <nav
                data-ui="SettingsView:59cf14ccb4be"
                class="settings-categories"
                aria-label="设置分类"
            >
                <button
                    data-ui="SettingsView:68ab6a2985c0"
                    v-for="item in visibleCategories"
                    :key="item.id"
                    class="btn btn-ghost"
                    :aria-current="category === item.id ? 'page' : undefined"
                    @click="selectCategory(item.id)"
                >
                    {{ item.label }}
                </button>
            </nav>
            <div
                data-ui="SettingsView:9e789d8ad646"
                v-if="settingsQuery.trim()"
                class="settings-search-results"
                role="region"
                aria-label="设置搜索结果"
            >
                <p data-ui="SettingsView:4c05037c5017" v-if="!searchMatches.length" class="muted">
                    没有找到相关设置，试试“主题”“内存”或“下载”。
                </p>
                <button
                    data-ui="SettingsView:5bdb3d2f1359"
                    v-for="item in searchMatches"
                    :key="item.id"
                    class="btn btn-ghost"
                    @click="jumpSetting(item.id)"
                >
                    <strong data-ui="SettingsView:32a83676fd73">{{ item.name }}</strong
                    ><span data-ui="SettingsView:82dbc5932250" class="muted"
                        >{{
                            settingsScopes.find((s) => s.id === scopeOfCategory(item.category))
                                ?.label
                        }}
                        ·
                        {{ settingsCategories.find((c) => c.id === item.category)?.label }} →</span
                    >
                </button>
            </div>
        </div>
        <div
            data-ui="SettingsView:3f9566ff298f"
            class="settings-body"
            tabindex="0"
            aria-label="设置内容"
        >
            <!-- 空态统一 EmptyState（UI_SYSTEM §5）：加载提示收敛，背景 UI 保留 card 容器 -->
            <div
                data-ui="SettingsView:a82a0d33446b"
                v-if="!store.settings"
                class="card settings-loading-card"
            >
                <EmptyState title="正在加载设置…" description="正在读取本机配置，稍候片刻。">
                    <template #icon><span class="spin settings-loading-spin"></span></template>
                </EmptyState>
            </div>

            <template v-else>
                <!-- 外观主题（PCL 式折叠卡片：标题行 + 箭头，展开内容统一内边距） -->
                <AppearanceThemeCard v-show="category === 'appearance'" />

                <!-- 顶栏标语：主界面标题栏中间那行字，可自定义 -->
                <details
                    data-ui="SettingsView:topbar-motto"
                    v-show="category === 'appearance'"
                    class="card group collapse setting-target"
                    data-section="topbar-motto"
                    tabindex="-1"
                    open
                >
                    <summary data-ui="SettingsView:topbar-motto-head" class="collapse-head">
                        <h3 data-ui="SettingsView:topbar-motto-title" class="group-title">
                            顶栏标语
                        </h3>
                        <span
                            data-ui="SettingsView:topbar-motto-arrow"
                            class="collapse-arrow"
                            aria-hidden="true"
                        ></span>
                    </summary>
                    <div data-ui="SettingsView:topbar-motto-body" class="collapse-body">
                        <p data-ui="SettingsView:topbar-motto-hint" class="muted group-hint">
                            主界面顶部标题栏中间显示的那行字。留空则使用内置文案。
                        </p>
                        <div data-ui="SettingsView:topbar-motto-row" class="dir-row">
                            <input
                                data-ui="SettingsView:topbar-motto-input"
                                ref="mottoInput"
                                :value="mottoDraft"
                                class="input"
                                type="text"
                                :maxlength="MAX_TOPBAR_MOTTO_LENGTH"
                                :placeholder="mottoPlaceholder"
                                aria-label="顶栏标语"
                                :disabled="isSettingBusy('topbarMotto')"
                                @input="onMottoInput"
                                @change="commitMotto"
                            />
                            <button
                                data-ui="SettingsView:topbar-motto-reset"
                                class="btn btn-ghost dir-btn"
                                :disabled="isSettingBusy('topbarMotto') || !mottoDraft"
                                @click="resetMotto"
                            >
                                恢复默认
                            </button>
                        </div>
                        <p
                            data-ui="SettingsView:topbar-motto-count"
                            class="muted group-hint"
                            role="status"
                        >
                            最多 {{ MAX_TOPBAR_MOTTO_LENGTH }} 个字符，当前
                            {{ [...mottoDraft.trim()].length }} 个{{
                                mottoTooLong ? '（超出部分会自动截断）' : ''
                            }}
                        </p>
                        <p
                            data-ui="SettingsView:topbar-motto-preview"
                            class="muted group-hint"
                        >
                            预览：{{ topbarMottoText(mottoDraft) }}
                        </p>
                        <SettingFeedback
                            :busy="isSettingBusy('topbarMotto')"
                            :error="settingErrors.topbarMotto"
                        />
                    </div>
                </details>

                <!-- 启动形象：开屏头像与左上角图标的来源配置 -->
                <BrandFaceCard v-show="category === 'appearance'" />

                <!-- 功能管理 -->
                <details
                    data-ui="SettingsView:12f88af0d6bb"
                    v-show="category === 'features'"
                    data-section="features"
                    class="card group collapse"
                    :aria-busy="isSettingBusy('disabledFeatures')"
                    open
                >
                    <summary data-ui="SettingsView:77831ba75241" class="collapse-head">
                        <h3 data-ui="SettingsView:a6c68223d774" class="group-title">功能管理</h3>
                        <span
                            data-ui="SettingsView:f0f97b5ffa53"
                            class="collapse-arrow"
                            aria-hidden="true"
                        ></span>
                    </summary>
                    <div data-ui="SettingsView:d104611781f4" class="collapse-body feature-grid">
                        <p data-ui="SettingsView:a37f6be09b43" class="muted group-hint">
                            关闭的功能将从侧边栏隐藏入口。核心功能（首页/游戏/设置）不可关闭。
                        </p>
                        <template v-for="f in featureToggles" :key="f.key"
                            ><h4
                                data-ui="SettingsView:67ed5304d938"
                                v-if="f.key === 'mods' || f.key === 'friends'"
                                class="feature-section-title"
                            >
                                {{ f.key === 'mods' ? '资源管理' : '其他功能' }}
                            </h4>
                            <div data-ui="SettingsView:bd3c6919b18c" class="feature-row">
                                <span data-ui="SettingsView:fa3cacde91cf" class="feature-name">{{
                                    f.label
                                }}</span>
                                <span data-ui="SettingsView:ddd6149b4fc5" class="switch">
                                    <input
                                        data-ui="SettingsView:907bb2e68f36"
                                        type="checkbox"
                                        :checked="!store.settings.disabledFeatures.includes(f.key)"
                                        :disabled="isSettingBusy('disabledFeatures')"
                                        @change="
                                            onToggleFeature(
                                                f.key,
                                                ($event.target as HTMLInputElement).checked
                                            )
                                        "
                                    />
                                    <span
                                        data-ui="SettingsView:5ef29076637c"
                                        class="switch-ui"
                                    ></span>
                                </span></div
                        ></template>
                    </div>
                    <SettingFeedback
                        :busy="isSettingBusy('disabledFeatures')"
                        :error="settingErrors.disabledFeatures"
                    />
                </details>

                <!-- 个性化背景与启动卡图片；首页结构固定为图一布局。 -->
                <div
                    data-ui="SettingsView:9816c9c5870a"
                    class="background-settings"
                    v-show="category === 'appearance'"
                >
                    <HomeLayoutEditor />
                </div>
                <div
                    data-ui="SettingsView:6e353ae31f3c"
                    v-if="store.settings && category === 'appearance'"
                    class="card group group-inline setting-target"
                    data-section="ui-window-fit"
                    tabindex="-1"
                >
                    <div data-ui="SettingsView:a01c31d661f3">
                        <h3 data-ui="SettingsView:7a11978537e7" class="group-title">
                            UI 窗口自适应
                        </h3>
                        <p data-ui="SettingsView:0c4e326f9e92" class="muted">
                            默认关闭。开启后按当前屏幕的可用区域调整窗口，并在较小窗口内适当缩小界面。适用于
                            1366 × 768 等小屏幕；不修改显示器分辨率、图片或游戏画质。
                        </p>
                        <p data-ui="SettingsView:101d2050bfeb" class="muted">
                            手动缩放仍可使用，关闭后恢复手动缩放比例。
                        </p>
                        <SettingFeedback
                            :busy="isSettingBusy('uiWindowAutoFit')"
                            :error="settingErrors.uiWindowAutoFit"
                        />
                    </div>
                    <label data-ui="SettingsView:413b509fd853" class="switch"
                        ><input
                            data-ui="SettingsView:1cfe8caa5942"
                            type="checkbox"
                            aria-label="UI 窗口自适应"
                            :checked="store.settings.uiWindowAutoFit === true"
                            :disabled="isSettingBusy('uiWindowAutoFit')"
                            @change="changeWindowFit" /><span
                            data-ui="SettingsView:990eeb2df557"
                            class="switch-ui"
                    /></label>
                </div>
                <div
                    data-ui="SettingsView:glass-on-blur"
                    v-if="store.settings && isWindows"
                    v-show="category === 'appearance'"
                    class="card group group-inline setting-target"
                    data-section="glass-on-blur"
                    tabindex="-1"
                >
                    <div data-ui="SettingsView:glass-on-blur-body">
                        <h3 data-ui="SettingsView:glass-on-blur-title" class="group-title">
                            失焦时保持玻璃背景
                        </h3>
                        <p data-ui="SettingsView:glass-on-blur-hint-1" class="muted">
                            关闭时跟随 Windows 省电策略：窗口失去焦点后，背景玻璃会变成不透明纯色。
                        </p>
                        <p data-ui="SettingsView:glass-on-blur-hint-2" class="muted">
                            开启后始终按激活态合成玻璃，代价是后台期间仍占用显卡做模糊。
                        </p>
                        <SettingFeedback
                            :busy="isSettingBusy('keepGlassWhenUnfocused')"
                            :error="settingErrors.keepGlassWhenUnfocused"
                        />
                    </div>
                    <label data-ui="SettingsView:glass-on-blur-switch" class="switch"
                        ><input
                            data-ui="SettingsView:glass-on-blur-input"
                            type="checkbox"
                            aria-label="失焦时保持玻璃背景"
                            :checked="store.settings.keepGlassWhenUnfocused === true"
                            :disabled="isSettingBusy('keepGlassWhenUnfocused')"
                            @change="
                                save({
                                    keepGlassWhenUnfocused: ($event.target as HTMLInputElement)
                                        .checked
                                })
                            " /><span data-ui="SettingsView:glass-on-blur-knob" class="switch-ui"
                    /></label>
                </div>
                <div
                    data-ui="SettingsView:0683ad7389b1"
                    v-if="store.settings && category === 'appearance'"
                    class="card group group-inline setting-target"
                    data-section="motion"
                    tabindex="-1"
                >
                    <div data-ui="SettingsView:8464380631ed">
                        <h3 data-ui="SettingsView:c37223f9bda7" class="group-title">
                            减少动态效果
                        </h3>
                        <p data-ui="SettingsView:53f72432b671" class="muted">
                            停止装饰动画与自动轮播，缩短过渡。系统开启减少动态效果时也会自动生效。
                        </p>
                        <p
                            data-ui="SettingsView:1182a4d00aa1"
                            v-if="systemReduced"
                            class="muted"
                            role="status"
                        >
                            当前系统已关闭动画：启动时显示完整头像，皮肤保持站姿。{{
                                systemMotionHelp
                            }}
                        </p>
                        <SettingFeedback
                            :busy="isSettingBusy('reduceMotion')"
                            :error="settingErrors.reduceMotion"
                        />
                    </div>
                    <label data-ui="SettingsView:372d19fc52db" class="switch"
                        ><input
                            data-ui="SettingsView:35ef39b7e9bc"
                            type="checkbox"
                            aria-label="减少动态效果"
                            :checked="store.settings.reduceMotion === true"
                            :disabled="isSettingBusy('reduceMotion')"
                            @change="
                                save({ reduceMotion: ($event.target as HTMLInputElement).checked })
                            " /><span data-ui="SettingsView:4490d3e5d395" class="switch-ui"
                    /></label>
                </div>

                <div
                    v-show="category === 'downloads'"
                    data-section="installation"
                    data-ui="download-location:settings"
                    class="card group directory-setting"
                >
                    <h3 data-ui="SettingsView:c5658552d90d" class="group-title">默认下载位置</h3>
                    <p data-ui="SettingsView:eb7e5618a756" class="muted group-hint">
                        新游戏版本、整合包和共享资源（依赖库、游戏素材、自动下载的
                        Java）保存在此处。
                    </p>
                    <div data-ui="SettingsView:d32e87dadcdf" class="dir-row download-location-row">
                        <SelectMenu
                            class="download-location-select"
                            :model-value="defaultDownloadFolder"
                            :options="
                                store.settings.folders.map((folder) => ({
                                    value: folder.path,
                                    label: folder.name + (folder.isDefault ? '（默认）' : '')
                                }))
                            "
                            :disabled="downloadFolderBusy"
                            @change="applyDownloadFolder"
                        />
                        <button
                            class="btn btn-gold dir-btn"
                            data-ui="download-location:change"
                            :disabled="downloadFolderBusy"
                            @click="chooseNewDownloadFolder"
                        >
                            {{ downloadFolderBusy ? '更改中…' : '更改…' }}
                        </button>
                        <button
                            class="btn btn-ghost dir-btn"
                            data-ui="download-location:manage"
                            :disabled="downloadFolderBusy"
                            @click="store.currentView = 'game'"
                        >
                            游戏文件夹管理
                        </button>
                    </div>
                    <input
                        data-ui="download-location:path"
                        class="input mono download-location-path"
                        :value="defaultDownloadFolder"
                        readonly
                        aria-label="默认下载位置"
                        :title="defaultDownloadFolder"
                    />
                    <p data-ui="SettingsView:c7fc97abe7a2" class="muted group-hint">
                        更改后只影响新任务；已有游戏、存档和正在下载的任务保留原位置。导入时可单独选择目标文件夹。压缩包下载与解压可能暂时使用系统临时目录。
                    </p>
                    <p
                        v-if="downloadFolderError"
                        class="error"
                        role="alert"
                        data-ui="download-location:error"
                    >
                        {{ downloadFolderError }}
                    </p>
                </div>
                <!-- 下载 + 下载目标文件夹：同一行横向排布，窄窗口自动换行 -->
                <div
                    data-ui="SettingsView:9df9d3d48082"
                    v-show="category === 'downloads'"
                    class="settings-grid"
                >
                    <!-- 游戏文件夹统一在版本页管理，设置页只显示当前状态，避免双入口冲突。 -->
                    <details
                        data-ui="SettingsView:d0490715189c"
                        class="card group collapse setting-target"
                        data-section="downloads"
                        tabindex="-1"
                        open
                    >
                        <summary data-ui="SettingsView:0aa4b44c28d2" class="collapse-head">
                            <h3 data-ui="SettingsView:3c521a2d07a0" class="group-title">下载</h3>
                            <span
                                data-ui="SettingsView:53c4924a8276"
                                class="collapse-arrow"
                                aria-hidden="true"
                            ></span>
                        </summary>
                        <div data-ui="SettingsView:7d7409e56805" class="collapse-body">
                            <!-- 下载镜像（微软登录 Client ID 按隐私要求不在界面展示，登录固定使用内置默认应用） -->
                            <div
                                data-ui="SettingsView:95f82195a3e7"
                                v-show="category === 'downloads'"
                                data-section="mirror"
                                class="download-mirror-group"
                            >
                                <div
                                    data-ui="SettingsView:df1b5ac2d829"
                                    class="download-mirror-options"
                                >
                                    <h3 data-ui="SettingsView:377562d71363" class="group-title">
                                        下载镜像
                                    </h3>
                                    <div data-ui="SettingsView:7039ff11fe3c" class="mirror-options">
                                        <label
                                            data-ui="SettingsView:3dd4d470872e"
                                            class="mirror-option"
                                            :class="{
                                                active: store.settings.mirror === 'official'
                                            }"
                                        >
                                            <input
                                                data-ui="SettingsView:2f522f16f088"
                                                v-model="store.settings.mirror"
                                                type="radio"
                                                value="official"
                                                :disabled="isSettingBusy('mirror')"
                                                @change="save({ mirror: 'official' })"
                                            />
                                            <span data-ui="SettingsView:7f4f630df278">官方源</span>
                                        </label>
                                        <label
                                            data-ui="SettingsView:4948cbbe2972"
                                            class="mirror-option"
                                            :class="{ active: store.settings.mirror === 'bmclapi' }"
                                        >
                                            <input
                                                data-ui="SettingsView:6cf3093424b7"
                                                v-model="store.settings.mirror"
                                                type="radio"
                                                value="bmclapi"
                                                :disabled="isSettingBusy('mirror')"
                                                @change="save({ mirror: 'bmclapi' })"
                                            />
                                            <span data-ui="SettingsView:1063a9cd6367"
                                                >BMCLAPI 镜像（国内更快）</span
                                            >
                                        </label>
                                    </div>
                                    <SettingFeedback
                                        :busy="isSettingBusy('mirror')"
                                        :error="settingErrors.mirror"
                                    />
                                </div>
                            </div>

                            <label data-ui="SettingsView:9ebdff18892c" class="download-setting"
                                >最大线程数
                                <input
                                    data-ui="SettingsView:0975603bb2e6"
                                    class="input"
                                    type="number"
                                    min="1"
                                    max="64"
                                    :value="store.settings.downloadThreads"
                                    :disabled="isSettingBusy('downloadThreads')"
                                    @change="
                                        save({
                                            downloadThreads: Number(
                                                ($event.target as HTMLInputElement).value
                                            )
                                        })
                                    "
                                />
                            </label>
                            <SettingFeedback
                                :busy="isSettingBusy('downloadThreads')"
                                :error="settingErrors.downloadThreads"
                            />
                            <label data-ui="SettingsView:d4cc8ddc9838" class="download-setting"
                                >速度限制（KiB/s）
                                <input
                                    data-ui="SettingsView:f6bb60f3451f"
                                    class="input"
                                    type="number"
                                    min="0"
                                    max="1048576"
                                    :value="store.settings.downloadSpeedKBps"
                                    :disabled="isSettingBusy('downloadSpeedKBps')"
                                    @change="
                                        save({
                                            downloadSpeedKBps: Number(
                                                ($event.target as HTMLInputElement).value
                                            )
                                        })
                                    "
                                />
                            </label>
                            <SettingFeedback
                                :busy="isSettingBusy('downloadSpeedKBps')"
                                :error="settingErrors.downloadSpeedKBps"
                            />
                            <p data-ui="SettingsView:90ea63c0b339" class="muted group-hint">
                                0
                                表示不限速。限制对全部下载任务合计生效；减少线程数后，已有连接完成时释放名额。
                            </p>
                        </div>
                    </details>
                </div>

                <!-- 默认版本隔离 -->
                <div
                    data-ui="SettingsView:72c1d8b58f43"
                    v-show="category === 'directories'"
                    data-section="isolation"
                    class="card group group-inline"
                >
                    <div data-ui="SettingsView:1315e5bfd585">
                        <h3 data-ui="SettingsView:a0ad2fcbf796" class="group-title">
                            新版本默认开启版本隔离（推荐）
                        </h3>
                        <p data-ui="SettingsView:54184620a500" class="muted group-hint">
                            仅影响新安装的版本。开启后独立保存存档、模组与配置；已有实例在游戏版本页调整。
                        </p>
                        <SettingFeedback
                            :busy="isSettingBusy('defaultIsolation')"
                            :error="settingErrors.defaultIsolation"
                        />
                    </div>
                    <label data-ui="SettingsView:7ffae0fe364c" class="switch">
                        <input
                            data-ui="SettingsView:7af59c7c71ed"
                            type="checkbox"
                            :checked="store.settings.defaultIsolation"
                            :disabled="isSettingBusy('defaultIsolation')"
                            @change="
                                save({
                                    defaultIsolation: ($event.target as HTMLInputElement).checked
                                })
                            "
                        />
                        <span data-ui="SettingsView:a6805d615f04" class="switch-ui"></span>
                    </label>
                </div>

                <div
                    data-ui="SettingsView:49e12a3919db"
                    v-show="category === 'game'"
                    class="runtime-grid"
                >
                    <!-- 内存 -->
                    <details
                        data-ui="SettingsView:af57e3969b2b"
                        class="card group collapse setting-target"
                        data-section="memory"
                        tabindex="-1"
                        open
                    >
                        <summary data-ui="SettingsView:3d85eb6ecd9d" class="collapse-head">
                            <h3 data-ui="SettingsView:9a7e967e2291" class="group-title">
                                内存分配
                            </h3>
                            <span
                                data-ui="SettingsView:1d0778d1c7b8"
                                class="collapse-arrow"
                                aria-hidden="true"
                            ></span>
                        </summary>
                        <div data-ui="SettingsView:e23da790569f" class="collapse-body">
                            <div data-ui="SettingsView:c72d10bfcf7d" class="memory-auto-row">
                                <span data-ui="SettingsView:e5cbfde2bea0" class="java-auto-text">
                                    <span
                                        data-ui="SettingsView:5f69d2d3754e"
                                        class="java-auto-title"
                                        >自动分配（推荐）</span
                                    >
                                    <span
                                        data-ui="SettingsView:8e3734942c8b"
                                        class="muted java-auto-desc"
                                        >按物理内存 1/4 自动分配（本机当前
                                        {{ autoMemoryText }}，2-8GB
                                        区间），启动时实时生效；开启后禁用手动调节。</span
                                    >
                                    <SettingFeedback
                                        :busy="isSettingBusy('memoryAuto')"
                                        :error="settingErrors.memoryAuto"
                                    />
                                </span>
                                <label data-ui="SettingsView:5afa3ec5d468" class="switch">
                                    <input
                                        data-ui="SettingsView:acfa8cbaf083"
                                        :checked="memoryAuto"
                                        type="checkbox"
                                        :disabled="isSettingBusy('memoryAuto')"
                                        @change="
                                            onMemoryAutoChange(
                                                ($event.target as HTMLInputElement).checked
                                            )
                                        "
                                    />
                                    <span
                                        data-ui="SettingsView:2a9267588521"
                                        class="switch-ui"
                                    ></span>
                                </label>
                            </div>
                            <template v-if="!memoryAuto">
                                <div data-ui="SettingsView:cbb53c3f809e" class="memory-row">
                                    <!-- 自定义滑块：只有按住拇指才拖得动（点轨道不跳值，不抢鼠标）；0.5GB 步进 -->
                                    <div
                                        data-ui="SettingsView:2a2d1473539f"
                                        ref="memTrack"
                                        class="mem-slider"
                                        :class="{ disabled: isSettingBusy('memoryMB') }"
                                        :aria-disabled="isSettingBusy('memoryMB')"
                                        @pointermove="onMemPointerMove"
                                        @pointerup="onMemPointerUp"
                                        @pointercancel="onMemPointerUp"
                                    >
                                        <div
                                            data-ui="SettingsView:e74d81b4804a"
                                            class="mem-slider-track"
                                        ></div>
                                        <div
                                            data-ui="SettingsView:91a09abfe5b0"
                                            class="mem-slider-fill"
                                            :style="{ width: memFillPct + '%' }"
                                        ></div>
                                        <div
                                            data-ui="SettingsView:9f6291a873d4"
                                            class="mem-slider-thumb"
                                            :class="{ dragging: memDragging }"
                                            :style="{ left: memFillPct + '%' }"
                                            @pointerdown="onMemThumbDown"
                                            @pointermove="onMemPointerMove"
                                            @pointerup="onMemPointerUp"
                                            @pointercancel="onMemPointerUp"
                                        ></div>
                                    </div>
                                    <input
                                        data-ui="SettingsView:ff586c53928a"
                                        v-if="memoryEditing"
                                        v-model="memoryInputGB"
                                        class="input memory-input"
                                        type="number"
                                        :min="MEM_MIN / 1024"
                                        :max="memMax / 1024"
                                        step="0.25"
                                        :disabled="isSettingBusy('memoryMB')"
                                        @keydown.enter="commitMemoryEdit"
                                        @keydown.esc="memoryEditing = false"
                                        @blur="commitMemoryEdit"
                                        v-focus
                                    />
                                    <span
                                        data-ui="SettingsView:5c63bc2aa86a"
                                        v-else
                                        class="memory-value"
                                        title="点击精确输入（GB）"
                                        @click="startMemoryEdit"
                                        >{{ memoryText }}</span
                                    >
                                </div>
                                <p data-ui="SettingsView:c7ad9d43c06c" class="muted group-hint">
                                    拖动滑块以 0.5 GB 步进（上限随当前可用内存浮动，预留 1G
                                    给系统）；需要精细调节（如 0.25 GB）时点右侧数值直接输入
                                </p>
                                <SettingFeedback
                                    :busy="isSettingBusy('memoryMB')"
                                    :error="settingErrors.memoryMB"
                                />
                                <p
                                    data-ui="SettingsView:9377cfb85e03"
                                    v-if="memoryOverFree"
                                    class="memory-warn"
                                >
                                    当前分配超过可用内存，游戏可能启动失败或卡死系统；请调低或改回「自动分配」
                                </p>
                            </template>
                            <p data-ui="SettingsView:8cff89231775" class="muted memory-info">
                                {{ memoryInfoText }}
                                <button
                                    data-ui="SettingsView:87a00792aa4a"
                                    class="memory-refresh"
                                    type="button"
                                    :disabled="systemInfoBusy"
                                    @click="refreshSystemInfo"
                                >
                                    {{ systemInfoBusy && memTotal ? '刷新中…' : '刷新' }}
                                </button>
                            </p>
                            <p v-if="systemInfoError" class="group-error" role="alert">
                                {{ systemInfoError }}
                            </p>
                            <MemoryOrganizer @refresh="refreshSystemInfo" />
                        </div>
                    </details>

                    <!-- Java -->
                    <details
                        data-ui="SettingsView:b128c0a66c1b"
                        class="card group collapse setting-target"
                        data-section="java"
                        tabindex="-1"
                        open
                    >
                        <summary data-ui="SettingsView:a4c3bf3540ee" class="collapse-head">
                            <h3 data-ui="SettingsView:71ef8a822bf4" class="group-title">
                                Java 运行时
                            </h3>
                            <span
                                data-ui="SettingsView:556ae4c0b4a4"
                                class="collapse-arrow"
                                aria-hidden="true"
                            ></span>
                        </summary>
                        <div data-ui="SettingsView:2680ccfc46ae" class="collapse-body">
                            <label data-ui="SettingsView:2937d97802dc" class="java-auto-row">
                                <span data-ui="SettingsView:0d87aa299341" class="java-auto-text">
                                    <span
                                        data-ui="SettingsView:c6677e7d47e3"
                                        class="java-auto-title"
                                        >自动检测并下载所需 Java（推荐）</span
                                    >
                                    <span
                                        data-ui="SettingsView:9299ef0ab8d3"
                                        class="muted java-auto-desc"
                                    >
                                        启动时按游戏版本自动选择匹配的
                                        Java；本机没有时自动下载安装。关闭后使用下方手动选择的
                                        Java。
                                    </span>
                                    <SettingFeedback
                                        :busy="isSettingBusy('javaAuto')"
                                        :error="settingErrors.javaAuto"
                                    />
                                </span>
                                <span data-ui="SettingsView:6c7dc29133fc" class="switch">
                                    <input
                                        data-ui="SettingsView:84de310dd205"
                                        type="checkbox"
                                        :checked="store.settings.javaAuto"
                                        :disabled="isSettingBusy('javaAuto')"
                                        @change="
                                            save({
                                                javaAuto: ($event.target as HTMLInputElement)
                                                    .checked
                                            })
                                        "
                                    />
                                    <span
                                        data-ui="SettingsView:3a5d5cac5431"
                                        class="switch-ui"
                                    ></span>
                                </span>
                            </label>
                            <div
                                data-ui="SettingsView:033fa130c6ea"
                                v-if="javaLoading"
                                class="java-loading"
                            >
                                <span data-ui="SettingsView:9d3e8d9207ae" class="spin"></span>
                                <span data-ui="SettingsView:f482492d6fc3" class="muted"
                                    >正在检测本机 Java…</span
                                >
                            </div>
                            <template v-else>
                                <!-- 原生 select → SelectMenu（UI_SYSTEM §5 弹层统一；主题化列表 + 键盘导航） -->
                                <SelectMenu
                                    data-ui="SettingsView:47dcfd6bb554"
                                    :model-value="store.settings.javaPath"
                                    :options="javaPathOptions"
                                    :disabled="javaSelectDisabled"
                                    :aria-describedby="
                                        javaError || !javas.length
                                            ? 'java-select-status'
                                            : undefined
                                    "
                                    @update:model-value="onJavaPathChange"
                                />
                                <SettingFeedback
                                    :busy="isSettingBusy('javaPath')"
                                    :error="settingErrors.javaPath"
                                />
                                <p
                                    id="java-select-status"
                                    data-ui="SettingsView:a4338b6dbdab"
                                    v-if="javaError"
                                    class="group-error"
                                    role="alert"
                                >
                                    Java 检测失败：{{ javaError }}
                                    <button
                                        class="setting-retry"
                                        type="button"
                                        :disabled="javaLoading || javaRefreshing"
                                        @click="loadJavaList"
                                    >
                                        重试
                                    </button>
                                </p>
                                <p
                                    id="java-select-status"
                                    data-ui="SettingsView:b8220f037cc7"
                                    v-else-if="!javas.length"
                                    class="muted group-hint"
                                    role="status"
                                >
                                    未检测到可手动选择的本机 Java。请展开下方「本机 Java
                                    与手动管理」重新扫描或手动添加；也可开启上方自动检测，在启动时自动下载所需
                                    Java。
                                </p>

                                <details data-ui="SettingsView:4a4a9ec6663a" class="java-detected">
                                    <summary data-ui="SettingsView:e23d6518ed47">
                                        本机 Java 与手动管理（{{ javas.length }}）
                                    </summary>
                                    <div data-ui="SettingsView:205e9439c186" class="java-scan-row">
                                        <div
                                            data-ui="SettingsView:b5bbe482ca7a"
                                            class="java-scan-status"
                                        >
                                            <span data-ui="SettingsView:3e2d50286c09" class="muted"
                                                >扫描注册表、PATH、启动器 Runtime
                                                与全部本地固定磁盘</span
                                            >
                                            <span
                                                data-ui="SettingsView:95cdba118743"
                                                v-if="javaRefreshing"
                                                class="muted java-scan-text"
                                                :title="javaScanText"
                                            >
                                                {{ javaScanText }}
                                            </span>
                                            <div
                                                data-ui="SettingsView:8b0c0b54c54f"
                                                v-if="javaRefreshing"
                                                class="java-scan-track"
                                                aria-label="Java 扫描进度"
                                            >
                                                <span
                                                    data-ui="SettingsView:ac6550af67ec"
                                                    :style="{ width: `${javaScanProgress * 100}%` }"
                                                ></span>
                                            </div>
                                        </div>
                                        <button
                                            data-ui="SettingsView:9df6cab1a2e9"
                                            class="btn btn-ghost btn-sm"
                                            :disabled="javaCancelling"
                                            @click="onRefreshJava()"
                                        >
                                            {{
                                                javaCancelling
                                                    ? '正在取消…'
                                                    : javaRefreshing
                                                      ? '取消扫描'
                                                      : '重新扫描'
                                            }}
                                        </button>
                                    </div>
                                    <p
                                        v-if="javaScanFeedback"
                                        class="setting-feedback"
                                        :class="
                                            javaScanFeedback.tone === 'error'
                                                ? 'group-error'
                                                : 'muted'
                                        "
                                        :role="
                                            javaScanFeedback.tone === 'error' ? 'alert' : 'status'
                                        "
                                    >
                                        {{ javaScanFeedback.text }}
                                    </p>

                                    <!-- 已识别的 Java 列表（版本/位数/来源，支持移除） -->
                                    <div
                                        data-ui="SettingsView:6dc6e26726aa"
                                        v-if="javas.length"
                                        class="java-list"
                                    >
                                        <div
                                            data-ui="SettingsView:6bd22de0fe44"
                                            class="java-list-head"
                                        >
                                            <span data-ui="SettingsView:bcca822500ec" class="muted"
                                                >已识别 {{ javas.length }} 个 Java</span
                                            >
                                        </div>
                                        <div
                                            data-ui="SettingsView:6cc4e456c280"
                                            v-for="j in javas"
                                            :key="j.path"
                                            class="java-item"
                                        >
                                            <span
                                                data-ui="SettingsView:b1a116a1a7bb"
                                                class="tag"
                                                :class="j.source === 'manual' ? 'tag-accent' : ''"
                                            >
                                                {{ j.source === 'manual' ? '手动' : '自动' }}
                                            </span>
                                            <span
                                                data-ui="SettingsView:5131692582d3"
                                                class="java-item-ver"
                                                >Java {{ j.major }}</span
                                            >
                                            <span
                                                data-ui="SettingsView:7972354cc877"
                                                class="muted java-item-path"
                                                :title="`${j.vendor ?? '未知发行版'} · ${j.architecture ?? (j.is64Bit ? '64 位' : '32 位')} · ${j.sourceDetail ?? ''}\n${j.path}`"
                                            >
                                                {{ j.vendor ?? 'Java' }} ·
                                                {{
                                                    j.architecture ??
                                                    (j.is64Bit ? '64 位' : '32 位')
                                                }}
                                                · {{ j.path }}
                                            </span>
                                            <button
                                                data-ui="SettingsView:0360c51d1055"
                                                class="java-item-hide"
                                                :title="
                                                    javaHidingPath === j.path
                                                        ? '正在隐藏…'
                                                        : '从列表隐藏'
                                                "
                                                :disabled="!!javaHidingPath"
                                                @click="onHideJava(j.path)"
                                            >
                                                {{ javaHidingPath === j.path ? '…' : '×' }}
                                            </button>
                                        </div>
                                    </div>
                                    <p v-if="javaManageError" class="group-error" role="alert">
                                        {{ javaManageError }}
                                    </p>

                                    <!-- 手动添加 Java：点「添加」弹文件选择器定位 java.exe（自动校验版本/位数）；也可粘贴完整路径后回车 -->
                                    <div data-ui="SettingsView:47c462c48d2f" class="java-add-row">
                                        <input
                                            data-ui="SettingsView:03420f9eb5b5"
                                            v-model="javaCustomInput"
                                            class="input mono"
                                            placeholder="粘贴 java 可执行文件完整路径回车添加，或留空点「添加」选择文件…"
                                            spellcheck="false"
                                            :disabled="javaAdding"
                                            @keyup.enter="onAddJava"
                                        />
                                        <button
                                            data-ui="SettingsView:85975bff1446"
                                            class="btn btn-ghost"
                                            :disabled="javaAdding"
                                            @click="onAddJava"
                                        >
                                            {{ javaAdding ? '校验中…' : '添加' }}
                                        </button>
                                    </div>
                                    <p
                                        data-ui="SettingsView:e6688869ed97"
                                        v-if="javaAddError"
                                        class="group-error"
                                        role="alert"
                                    >
                                        {{ javaAddError }}
                                    </p>
                                </details>
                            </template>
                        </div>
                    </details>

                    <details
                        data-ui="SettingsView:612d9b820913"
                        class="card group"
                        data-section="jvm"
                    >
                        <summary data-ui="SettingsView:3cc49dcec409" class="group-title">
                            高级 · JVM 参数
                        </summary>
                        <input
                            data-ui="SettingsView:cce61f7d8c4e"
                            v-model="store.settings.jvmArgs"
                            class="input mono"
                            placeholder="例如：-XX:+UseG1GC -XX:+ParallelRefProcEnabled"
                            :disabled="isSettingBusy('jvmArgs')"
                            @change="save({ jvmArgs: store.settings!.jvmArgs })"
                        />
                        <p data-ui="SettingsView:1619a3a7af4e" class="muted group-hint">
                            高级选项，留空则使用默认参数
                        </p>
                        <SettingFeedback
                            :busy="isSettingBusy('jvmArgs')"
                            :error="settingErrors.jvmArgs"
                        />
                    </details>
                </div>

                <!-- 分辨率 + JVM 参数：同一行横向排布 -->
                <div
                    data-ui="SettingsView:a1da38f817b5"
                    v-show="category === 'display'"
                    class="settings-grid"
                >
                    <div
                        data-ui="SettingsView:5265f547a736"
                        class="card group"
                        data-section="resolution"
                    >
                        <h3 data-ui="SettingsView:47a461e3d7d0" class="group-title">
                            游戏窗口分辨率
                        </h3>
                        <div data-ui="SettingsView:7e472ba8461b" class="resolution-row">
                            <div data-ui="SettingsView:5cdd1adaad21" class="res-field">
                                <span data-ui="SettingsView:5ff70fc575bb" class="muted res-label"
                                    >宽</span
                                >
                                <input
                                    data-ui="SettingsView:a5f1bf93348f"
                                    v-model.number="store.settings.resolution.width"
                                    type="number"
                                    class="input"
                                    min="854"
                                    max="7680"
                                    :disabled="
                                        store.settings.resolution.mode !== 'windowed' ||
                                        isSettingBusy('resolution')
                                    "
                                    @change="saveResolution"
                                />
                            </div>
                            <span data-ui="SettingsView:bc7a0e5ae260" class="muted res-x">×</span>
                            <div data-ui="SettingsView:a3e6df15fa0b" class="res-field">
                                <span data-ui="SettingsView:aa77b3a60182" class="muted res-label"
                                    >高</span
                                >
                                <input
                                    data-ui="SettingsView:c9736d13ba36"
                                    v-model.number="store.settings.resolution.height"
                                    type="number"
                                    class="input"
                                    min="480"
                                    max="4320"
                                    :disabled="
                                        store.settings.resolution.mode !== 'windowed' ||
                                        isSettingBusy('resolution')
                                    "
                                    @change="saveResolution"
                                />
                            </div>
                        </div>
                        <div data-ui="SettingsView:f3d214648a71" class="resolution-mode">
                            <span data-ui="SettingsView:90c57ea1d879" class="muted res-label"
                                >模式</span
                            >
                            <!-- 原生 select → SelectMenu（UI_SYSTEM §5 弹层统一） -->
                            <SelectMenu
                                data-ui="SettingsView:6e8bb36bb0de"
                                class="resolution-mode-select"
                                :model-value="store.settings.resolution.mode"
                                :options="resolutionModeOptions"
                                :disabled="isSettingBusy('resolution')"
                                @update:model-value="onResolutionModeChange"
                            />
                        </div>
                        <p
                            data-ui="SettingsView:2f107fd117d3"
                            v-if="resolutionError"
                            class="group-error"
                            role="alert"
                        >
                            {{ resolutionError }}
                        </p>
                        <p data-ui="SettingsView:80e3d9022691" v-else class="muted group-hint">
                            窗口化使用以上宽高；最大化使用启动时所在显示器的工作区；全屏不会修改显示器分辨率。
                        </p>
                        <SettingFeedback
                            :busy="isSettingBusy('resolution')"
                            :error="settingErrors.resolution"
                        />
                        <div data-ui="SettingsView:fdad433cd601" class="remember-window-row">
                            <div data-ui="SettingsView:e6e34f6fab36">
                                <strong data-ui="SettingsView:73276765bbcc"
                                    >退出游戏自动保存窗口化大小</strong
                                >
                                <p data-ui="SettingsView:e62ce95cef85" class="muted group-hint">
                                    启用后从下次启动开始记录正常窗口化尺寸；异常退出不覆盖设置，实例专属尺寸单独保存。
                                </p>
                                <SettingFeedback
                                    :busy="isSettingBusy('rememberGameWindowSize')"
                                    :error="settingErrors.rememberGameWindowSize"
                                />
                            </div>
                            <label data-ui="SettingsView:aee9fe342146" class="switch"
                                ><input
                                    data-ui="SettingsView:1c13c6f8157b"
                                    type="checkbox"
                                    aria-label="退出游戏自动保存窗口化大小"
                                    :checked="store.settings.rememberGameWindowSize === true"
                                    :disabled="
                                        isSettingBusy('rememberGameWindowSize') ||
                                        !canRememberWindow
                                    "
                                    @change="toggleWindowSize" /><span
                                    data-ui="SettingsView:4833d59c75a6"
                                    class="switch-ui"
                                ></span
                            ></label>
                        </div>
                        <p
                            data-ui="SettingsView:d70854df0dee"
                            v-if="!canRememberWindow"
                            class="muted group-hint"
                        >
                            当前仅支持 Windows 游戏窗口。
                        </p>
                    </div>
                </div>

                <!-- 正版代理 + 启动后关闭：同一行横向排布 -->
                <div
                    data-ui="SettingsView:35d4b384db5b"
                    v-show="category === 'general'"
                    data-section="launch"
                    class="settings-grid"
                >
                    <div data-ui="SettingsView:67dc06128cde" class="card group group-inline">
                        <div data-ui="SettingsView:f4183aab56c6">
                            <h3 data-ui="SettingsView:984f729eb605" class="group-title">
                                启动后关闭启动器
                            </h3>
                            <p data-ui="SettingsView:b44d69e716b0" class="muted group-hint">
                                游戏成功启动后自动退出 WUHUICL
                            </p>
                            <SettingFeedback
                                :busy="isSettingBusy('closeAfterLaunch')"
                                :error="settingErrors.closeAfterLaunch"
                            />
                        </div>
                        <label data-ui="SettingsView:9a7401ab1a9a" class="switch">
                            <input
                                data-ui="SettingsView:f2f1ffcd2e84"
                                v-model="store.settings.closeAfterLaunch"
                                type="checkbox"
                                :disabled="isSettingBusy('closeAfterLaunch')"
                                @change="
                                    save({ closeAfterLaunch: store.settings!.closeAfterLaunch })
                                "
                            />
                            <span data-ui="SettingsView:1500dc389a2c" class="switch-ui"></span>
                        </label>
                    </div>
                    <div data-ui="SettingsView:39f185083aa5" class="card group group-inline">
                        <div data-ui="SettingsView:83aa14cbc25b">
                            <h3 data-ui="SettingsView:ebf81cec787e" class="group-title">
                                正版登录使用系统代理
                            </h3>
                            <p data-ui="SettingsView:661c21a8ae0c" class="muted group-hint">
                                微软登录失败而浏览器正常时可开启。默认直连；开启后仍保留 TLS
                                证书校验。
                            </p>
                            <SettingFeedback
                                :busy="isSettingBusy('msUseProxy')"
                                :error="settingErrors.msUseProxy"
                            />
                        </div>
                        <label data-ui="SettingsView:a729c0c443f6" class="switch">
                            <input
                                data-ui="SettingsView:41ae714db129"
                                :checked="store.settings.msUseProxy === true"
                                type="checkbox"
                                :disabled="isSettingBusy('msUseProxy')"
                                @change="
                                    save({
                                        msUseProxy: ($event.target as HTMLInputElement).checked
                                    })
                                "
                            />
                            <span data-ui="SettingsView:e5b45bd3ff81" class="switch-ui"></span>
                        </label>
                    </div>
                    <div data-ui="SettingsView:6f2d84b9c1e7" class="card group group-inline">
                        <div data-ui="SettingsView:91c5e7a3d2b4">
                            <h3 data-ui="SettingsView:2b8f46d0ea59" class="group-title">
                                最小化时自动整理内存
                            </h3>
                            <p data-ui="SettingsView:c4d1f9e7a362" class="muted group-hint">
                                最小化时暂停界面渲染并换出内存，占用明显回落；恢复窗口时需重新加载，
                                建议留意恢复时的短暂延迟。有下载/安装任务进行时不整理。
                            </p>
                            <SettingFeedback
                                :busy="isSettingBusy('memTrimOnMinimize')"
                                :error="settingErrors.memTrimOnMinimize"
                            />
                        </div>
                        <label data-ui="SettingsView:5a9e3c78d1b6" class="switch">
                            <input
                                data-ui="SettingsView:e7b2d5f48c93"
                                :checked="store.settings.memTrimOnMinimize !== false"
                                type="checkbox"
                                :disabled="isSettingBusy('memTrimOnMinimize')"
                                @change="
                                    save({
                                        memTrimOnMinimize: ($event.target as HTMLInputElement)
                                            .checked
                                    })
                                "
                            />
                            <span data-ui="SettingsView:8f4c6b21da05" class="switch-ui"></span>
                        </label>
                    </div>
                </div>

                <!-- 关于与更新 -->
                <details
                    data-ui="SettingsView:7f23eec9c558"
                    v-show="category === 'about'"
                    class="card group collapse"
                    open
                    data-section="update"
                >
                    <summary data-ui="SettingsView:557954d1d62f" class="collapse-head">
                        <h3 data-ui="SettingsView:5b11a1127f08" class="group-title">关于与更新</h3>
                        <span
                            data-ui="SettingsView:f4e8d0d1c4b5"
                            class="collapse-arrow"
                            aria-hidden="true"
                        ></span>
                    </summary>
                    <div data-ui="SettingsView:37c9e71b5f27" class="collapse-body">
                        <div data-ui="SettingsView:adafc6ff9288" class="upd-row">
                            <span data-ui="SettingsView:3aeed3207223" class="upd-label"
                                >当前版本</span
                            >
                            <span data-ui="SettingsView:7f2b62d69ce5" class="upd-value"
                                >v{{ appVersion }}</span
                            >
                            <button
                                data-ui="SettingsView:e3f1fccf0c78"
                                class="btn btn-ghost btn-sm"
                                @click="showLicenses = true"
                            >
                                第三方许可
                            </button>
                            <ThirdPartyNotices
                                v-if="showLicenses"
                                @dismiss="showLicenses = false"
                            />
                            <button
                                data-ui="SettingsView:2d10e8cc0926"
                                class="btn btn-ghost btn-sm"
                                :disabled="updateCheckState === 'checking'"
                                @click="onCheckUpdate"
                            >
                                <span
                                    data-ui="SettingsView:bb9654fb7775"
                                    v-if="updateCheckState === 'checking'"
                                    class="spin"
                                ></span>
                                {{ updateCheckState === 'checking' ? '检查中' : '检查更新' }}
                            </button>
                            <span
                                data-ui="SettingsView:cd41281572d3"
                                v-if="updateCheckState === 'latest'"
                                class="upd-latest"
                                ><UiGlyph name="check" :size="12" /> 已是最新</span
                            >
                        </div>
                        <!-- 检查失败：明确是连不上 GitHub 更新源，并提供重试入口（不再误报「无更新」） -->
                        <div
                            data-ui="SettingsView:203842d2f6d4"
                            v-if="updateCheckState === 'failed'"
                            class="upd-row upd-failed-row"
                            role="alert"
                        >
                            <span data-ui="SettingsView:5ae61f0d3e62" class="upd-failed-text">{{
                                updateCheckError || '检查更新失败，请稍后重试'
                            }}</span>
                            <button
                                data-ui="SettingsView:c30ef48b6984"
                                class="btn btn-ghost btn-sm"
                                @click="onCheckUpdate"
                            >
                                重试
                            </button>
                        </div>
                        <div data-ui="SettingsView:a74dc3e10dc2" class="upd-row">
                            <span data-ui="SettingsView:ff94c1ff533f" class="upd-label"
                                >自动安装更新</span
                            >
                            <label data-ui="SettingsView:ca6bc7bd4811" class="switch">
                                <input
                                    data-ui="SettingsView:bc540ac861a7"
                                    :checked="store.settings.autoUpdate !== false"
                                    type="checkbox"
                                    :disabled="isSettingBusy('autoUpdate')"
                                    @change="
                                        save({
                                            autoUpdate: ($event.target as HTMLInputElement).checked
                                        })
                                    "
                                />
                                <span data-ui="SettingsView:9a339a81103f" class="switch-ui"></span>
                            </label>
                            <span data-ui="SettingsView:94871aad1da8" class="muted upd-auto-hint">{{
                                systemInstaller
                                    ? '发现新版本静默下载，下次启动打开系统安装器；关闭则弹窗询问'
                                    : '发现新版本静默下载，下次启动时应用；关闭则弹窗询问'
                            }}</span>
                        </div>
                        <SettingFeedback
                            :busy="isSettingBusy('autoUpdate')"
                            :error="settingErrors.autoUpdate"
                        />
                        <div
                            data-ui="SettingsView:1c8ad9d5ad0b"
                            v-if="pendingUpdate"
                            class="upd-row upd-pending-row"
                        >
                            <span data-ui="SettingsView:0447f8159ad6" class="upd-pending-text">{{
                                updateReadyMessage(`v${pendingUpdate.release.version} 已就绪`)
                            }}</span>
                            <button
                                data-ui="SettingsView:5bd17b41383a"
                                class="btn btn-gold btn-sm"
                                :disabled="pendingUpdateBusy"
                                @click="onApplyPending"
                            >
                                {{ pendingUpdateBusy ? '处理中…' : installAction }}
                            </button>
                        </div>
                        <p v-if="pendingUpdateError" class="group-error" role="alert">
                            {{ pendingUpdateError }}
                        </p>
                        <UpdateSources />
                        <details data-ui="SettingsView:91c2bf912316" class="update-maintenance">
                            <summary data-ui="SettingsView:aa8b3fd4177b">维护与恢复</summary>
                            <div
                                data-ui="SettingsView:bb7974b118ee"
                                class="upd-row upd-actions-row"
                            >
                                <button
                                    data-ui="SettingsView:3752063389f8"
                                    class="btn btn-ghost btn-sm"
                                    @click="openRollback"
                                >
                                    版本回退…
                                </button>
                                <button
                                    data-ui="SettingsView:a671c86452da"
                                    v-if="updateState"
                                    class="btn btn-ghost btn-sm"
                                    :disabled="restoringBackup"
                                    @click="onRestoreBackup"
                                >
                                    {{
                                        restoringBackup
                                            ? '正在准备还原…'
                                            : `还原到更新前的版本（v${updateState.backupVersion}）`
                                    }}
                                </button>
                                <button
                                    data-ui="SettingsView:c7a44c22390c"
                                    class="btn btn-ghost btn-sm"
                                    :disabled="localUpdateBusy"
                                    @click="onPickLocalUpdate"
                                >
                                    {{
                                        localUpdateBusy ? '正在校验安装包…' : '从本地文件安装更新…'
                                    }}
                                </button>
                            </div>
                            <p v-if="restoreError" class="group-error" role="alert">
                                {{ restoreError }}
                            </p>
                            <p v-if="localUpdateError" class="group-error" role="alert">
                                {{ localUpdateError }}
                            </p>
                        </details>
                        <p data-ui="SettingsView:108b83a3465d" class="muted group-hint">
                            更新包同时发布在 GitHub 与 Gitee；下载较慢时可在上方更新源里切到 Gitee
                            直连，或到 WUHUICL 群（{{
                                store.settings.qqGroupNumber?.trim() || QQ_GROUP_NUMBER
                            }}）获取，两处文件与 GitHub 版本一致。
                        </p>
                    </div>
                </details>

                <!-- 缓存管理：与 PCL 的 Cache 目录同口径，只清可重建内容 -->
                <details
                    data-ui="SettingsView:cache-manage"
                    v-show="category === 'about'"
                    class="card group collapse"
                    data-section="cache"
                >
                    <summary data-ui="SettingsView:cache-manage-head" class="collapse-head">
                        <h3 class="group-title">缓存管理</h3>
                        <span class="muted cache-total">{{ formatBytes(cacheTotal) }}</span>
                        <span class="collapse-arrow" aria-hidden="true"></span>
                    </summary>
                    <div class="collapse-body">
                        <p class="muted group-hint">
                            MOD
                            图标、缩略图、地图瓦片等都放在这里，随时可重新生成。清理不会影响存档、MOD
                            与配置；超过上限时会自动淘汰最旧的部分。
                        </p>
                        <div class="cache-rows">
                            <div
                                v-for="entry in cacheEntries"
                                :key="entry.name"
                                class="cache-row"
                                :data-ui="'cache:' + entry.name"
                            >
                                <span class="cache-name">{{ cacheLabel(entry.name) }}</span>
                                <span class="cache-size muted">
                                    {{ formatBytes(entry.bytes) }} · {{ entry.files }} 个文件
                                </span>
                                <button
                                    class="btn btn-ghost btn-sm"
                                    :disabled="cacheBusy || cacheLoading || entry.files === 0"
                                    @click="clearCache(entry.name)"
                                >
                                    {{
                                        cacheBusy && cacheClearingName === entry.name
                                            ? '清理中…'
                                            : '清理'
                                    }}
                                </button>
                            </div>
                        </div>
                        <div class="cache-actions">
                            <!-- 同卡同职能按钮统一 btn-sm（UI_SYSTEM §3/横向 I：行内「清理」已是 sm） -->
                            <button
                                class="btn btn-ghost btn-sm"
                                :disabled="cacheBusy || cacheLoading"
                                @click="loadCacheStats"
                            >
                                {{ cacheLoading ? '统计中…' : '重新统计' }}
                            </button>
                            <button
                                class="btn btn-gold btn-sm"
                                :disabled="cacheBusy || cacheLoading || cacheTotal === 0"
                                @click="clearCache('')"
                            >
                                {{
                                    cacheBusy && cacheClearingName === ''
                                        ? '清理中…'
                                        : '清理全部缓存'
                                }}
                            </button>
                        </div>
                        <p v-if="cacheError" class="group-error" role="alert">
                            {{ cacheError }}
                        </p>
                    </div>
                </details>

                <!-- 插件系统 -->
                <details
                    data-ui="SettingsView:034daafb11ff"
                    v-show="category === 'features'"
                    data-section="plugins"
                    class="card group collapse"
                    open
                >
                    <summary data-ui="SettingsView:c48b3c27dd89" class="collapse-head">
                        <h3 data-ui="SettingsView:539396c2c42e" class="group-title">插件</h3>
                        <span
                            data-ui="SettingsView:23f8f0d45fa8"
                            class="collapse-arrow"
                            aria-hidden="true"
                        ></span>
                    </summary>
                    <div data-ui="SettingsView:7d99322bac74" class="collapse-body">
                        <p data-ui="SettingsView:89be6deab034" class="muted group-hint">
                            JS 插件可更改界面、新增功能（启动器版
                            Mod）。插件拥有界面完全控制权，请只安装可信来源。
                        </p>
                        <p v-if="pluginsLoading" class="muted group-hint" role="status">
                            正在读取插件列表…
                        </p>
                        <p v-else-if="pluginsError" class="group-error" role="alert">
                            {{ pluginsError }}
                            <button class="setting-retry" type="button" @click="loadPlugins">
                                重试
                            </button>
                        </p>
                        <div
                            data-ui="SettingsView:3610ad90128d"
                            v-else-if="plugins.length"
                            class="plugin-list"
                        >
                            <div
                                data-ui="SettingsView:f0df70c46e6e"
                                v-for="p in plugins"
                                :key="p.id"
                                class="plugin-row"
                            >
                                <div data-ui="SettingsView:f0ef3e1815ac" class="plugin-info">
                                    <span data-ui="SettingsView:2654f6c0658e" class="plugin-name">
                                        {{ p.name }}
                                        <span
                                            data-ui="SettingsView:ed121d4fcf9e"
                                            v-if="p.version"
                                            class="muted"
                                            >v{{ p.version }}</span
                                        >
                                    </span>
                                    <span
                                        data-ui="SettingsView:2651a76d5a4b"
                                        class="muted plugin-meta"
                                        >{{
                                            [p.author, p.description].filter(Boolean).join(' · ') ||
                                            p.id
                                        }}</span
                                    >
                                </div>
                                <button
                                    data-ui="SettingsView:4b6726b9ed78"
                                    class="btn btn-sm"
                                    :class="
                                        pluginConfirmRemove === p.id ? 'btn-danger' : 'btn-ghost'
                                    "
                                    :disabled="pluginActionId === p.id"
                                    @click="onRemovePlugin(p)"
                                >
                                    {{
                                        pluginActionId === p.id
                                            ? '处理中…'
                                            : pluginConfirmRemove === p.id
                                              ? '移入回收站'
                                              : '删除'
                                    }}
                                </button>
                                <label
                                    data-ui="SettingsView:1df38fea5b7b"
                                    class="switch"
                                    :title="p.enabled ? '停用插件' : '启用插件'"
                                >
                                    <input
                                        data-ui="SettingsView:e7c877c0882e"
                                        type="checkbox"
                                        :checked="p.enabled"
                                        :disabled="pluginActionId === p.id"
                                        @change="
                                            onTogglePlugin(
                                                p,
                                                ($event.target as HTMLInputElement).checked
                                            )
                                        "
                                    />
                                    <span
                                        data-ui="SettingsView:28edec50edc5"
                                        class="switch-ui"
                                    ></span>
                                </label>
                            </div>
                        </div>
                        <p data-ui="SettingsView:fe8c8a6583e4" v-else class="muted group-hint">
                            还没有安装插件
                        </p>
                        <div data-ui="SettingsView:70c23a4a8b21" class="plugin-actions">
                            <button
                                data-ui="SettingsView:2efffb3d4610"
                                class="btn btn-ghost btn-sm"
                                :disabled="pluginBusy || !!pluginActionId"
                                @click="onInstallPlugin"
                            >
                                <span
                                    data-ui="SettingsView:f506d1f658b6"
                                    v-if="pluginBusy"
                                    class="spin"
                                ></span>
                                安装插件（.js）
                            </button>
                            <button
                                data-ui="SettingsView:5032f71dc65d"
                                class="btn btn-ghost btn-sm"
                                @click="openPluginsDir"
                            >
                                打开插件目录
                            </button>
                            <button
                                data-ui="SettingsView:ede794e781ff"
                                v-if="pluginDirty"
                                class="btn btn-gold btn-sm"
                                @click="
                                    ($event.target as HTMLButtonElement).blur();
                                    reloadLauncher();
                                "
                            >
                                重载启动器生效
                            </button>
                        </div>
                        <p v-if="pluginError" class="group-error" role="alert">
                            {{ pluginError }}
                        </p>
                    </div>
                </details>
            </template>
        </div>
        <!-- 版本回退：历史版本列表 -->
        <Transition name="update-dialog" mode="out-in">
            <UpdateDialogShell
                v-if="rollback.open"
                label="版本回退"
                @dismiss="rollback.open = false"
            >
                <template #header>
                    <div data-ui="SettingsView:4df775f4a3b9" class="upd-modal-head">
                        <h3 data-ui="SettingsView:8225012f972d" class="upd-modal-title">
                            版本回退
                        </h3>
                        <button
                            data-ui="SettingsView:606774134bae"
                            class="icon-btn"
                            title="关闭"
                            @click="rollback.open = false"
                        >
                            <svg
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="2"
                                stroke-linecap="round"
                            >
                                <path d="M18 6 6 18M6 6l12 12" />
                            </svg>
                        </button>
                    </div>
                    <p data-ui="SettingsView:f683c36eb3d1" class="upd-modal-subtitle muted">
                        当前 v{{ appVersion }} · 选择要恢复的历史版本
                    </p>
                </template>
                <p data-ui="SettingsView:e60d0b9f406f" class="upd-risk">
                    <UiGlyph name="warning" :size="13" />
                    旧版本可能不兼容新配置格式。回退前将自动备份当前版本，可随时还原。
                </p>
                <div
                    data-ui="SettingsView:057bbe26b76d"
                    v-if="rollback.loading"
                    class="empty"
                    role="status"
                >
                    <span data-ui="SettingsView:4f0800807c40" class="spin"></span>
                    <span class="muted">正在获取历史版本…</span>
                </div>
                <p v-else-if="rollback.error" class="group-error" role="alert">
                    {{ rollback.error }}
                    <button class="setting-retry" type="button" @click="openRollback">重试</button>
                </p>
                <div data-ui="SettingsView:5fc7aa4d0d0b" v-else class="upd-release-list">
                    <label
                        data-ui="SettingsView:75b890b63a58"
                        v-for="r in rollback.list"
                        :key="r.version"
                        class="upd-release-item"
                        :class="{ selected: rollback.selected === r.version }"
                    >
                        <input
                            data-ui="SettingsView:839c64939132"
                            v-model="rollback.selected"
                            type="radio"
                            name="rollback-version"
                            :value="r.version"
                        />
                        <span data-ui="SettingsView:147be114439d" class="upd-release-main">
                            <span data-ui="SettingsView:472e50c1be99" class="upd-release-ver"
                                >v{{ r.version }}</span
                            >
                            <span
                                data-ui="SettingsView:f2396c2f4962"
                                class="muted upd-release-date"
                                >{{ releaseDate(r.publishedAt) }}</span
                            >
                            <span
                                data-ui="SettingsView:b10e6198b84f"
                                v-if="releaseSummary(r.body)"
                                class="muted upd-release-summary"
                                >{{ releaseSummary(r.body) }}</span
                            >
                        </span>
                    </label>
                    <div
                        data-ui="SettingsView:b683a5ef98a2"
                        v-if="!rollback.list.length"
                        class="empty"
                    >
                        <span data-ui="SettingsView:3a0956417c69">没有可回退的历史版本</span>
                    </div>
                </div>
                <template #footer
                    ><div data-ui="SettingsView:6900010059e5" class="upd-modal-actions">
                        <button
                            data-ui="SettingsView:64d5b7c61143"
                            class="btn btn-ghost"
                            @click="rollback.open = false"
                        >
                            取消
                        </button>
                        <button
                            data-ui="SettingsView:8a817c12df3a"
                            class="btn btn-gold"
                            :disabled="!rollback.selected"
                            @click="confirmRollback"
                        >
                            回退到选中版本
                        </button>
                    </div></template
                >
            </UpdateDialogShell>
        </Transition>

        <!-- 本地文件安装更新确认 -->
        <Transition name="update-dialog" mode="out-in">
            <UpdateDialogShell
                v-if="localUpdate?.confirming"
                label="安装本地更新包"
                :busy="localUpdate.applying"
                @dismiss="dismissLocalUpdate"
            >
                <template #header>
                    <div data-ui="SettingsView:e3b6bce81002" class="upd-modal-head">
                        <h3 data-ui="SettingsView:5b400fb54b75" class="upd-modal-title">
                            安装本地更新包
                        </h3>
                        <button
                            data-ui="SettingsView:7162c61cf755"
                            class="icon-btn"
                            title="关闭"
                            :disabled="localUpdate.applying"
                            @click="dismissLocalUpdate"
                        >
                            <svg
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="2"
                                stroke-linecap="round"
                            >
                                <path d="M18 6 6 18M6 6l12 12" />
                            </svg>
                        </button>
                    </div>
                </template>
                <p data-ui="SettingsView:d8da86ab7cbc" class="upd-local-file">
                    {{ localUpdate.check.fileName }} ·
                    {{ (localUpdate.check.fileSize / 1048576).toFixed(1) }} MB
                </p>
                <div data-ui="SettingsView:6bd0a3b9b887" class="upd-local-check">
                    <span data-ui="SettingsView:4d74e5534f41">版本校验</span>
                    <span
                        data-ui="SettingsView:152ca71f54e0"
                        v-if="localUpdate.check.versionOk"
                        class="upd-ok"
                        ><UiGlyph name="check" :size="12" /> v{{ localUpdate.check.version }} ≥ 当前
                        v{{ appVersion }}</span
                    >
                    <span data-ui="SettingsView:e950885a700c" v-else class="upd-warn"
                        ><UiGlyph name="warning" :size="12" />
                        {{
                            localUpdate.check.version
                                ? `v${localUpdate.check.version} 低于当前 v${appVersion}`
                                : '无法从文件名识别版本号'
                        }}，继续需自担风险</span
                    >
                </div>
                <div data-ui="SettingsView:ee13e08992b5" class="upd-local-check">
                    <span data-ui="SettingsView:b5e490092529">完整性校验</span>
                    <span
                        data-ui="SettingsView:9df9b415ad42"
                        v-if="localUpdate.check.sha256 === 'match'"
                        class="upd-ok"
                        ><UiGlyph name="check" :size="12" /> SHA256 与 GitHub Release 一致</span
                    >
                    <span
                        data-ui="SettingsView:5b6de8db67a7"
                        v-else-if="localUpdate.check.sha256 === 'mismatch'"
                        class="upd-warn"
                        ><UiGlyph name="warning" :size="12" /> SHA256 不一致！文件可能被篡改（{{
                            localUpdate.check.detail
                        }}）</span
                    >
                    <span data-ui="SettingsView:f5a9e52452b4" v-else class="upd-warn"
                        ><UiGlyph name="warning" :size="12" />
                        无法联网校验，请确认文件来自官方渠道，风险自担</span
                    >
                </div>
                <template #footer
                    ><div data-ui="SettingsView:49c0a8213107" class="upd-modal-actions">
                        <button
                            data-ui="SettingsView:3ccc5837a1e1"
                            class="btn btn-ghost"
                            :disabled="localUpdate.applying"
                            @click="dismissLocalUpdate"
                        >
                            取消
                        </button>
                        <button
                            data-ui="SettingsView:1b671fb6ec3e"
                            class="btn"
                            :class="
                                localUpdate.check.versionOk && localUpdate.check.sha256 === 'match'
                                    ? 'btn-gold'
                                    : 'btn-danger'
                            "
                            :disabled="localUpdate.applying"
                            @click="confirmLocalUpdate"
                        >
                            {{ localUpdate.applying ? '正在安装…' : '确认安装' }}
                        </button>
                    </div></template
                >
            </UpdateDialogShell>
        </Transition>
    </div>
</template>

<style scoped>
/* 导航布局由下方 .settings-page grid 统一接管（display:contents）；
   这里只保留搜索框内部、分类选中态、搜索结果与聚焦指示等仍生效的规则。 */
.settings-search {
    display: flex;
    align-items: center;
    gap: var(--space-3);
}
.settings-search > span {
    white-space: nowrap;
    font-weight: 600;
}
.settings-search input {
    flex: 1;
    min-width: 0;
}
.settings-categories {
    display: flex;
    flex-wrap: wrap;
}
/* 树形导航激活态与 scopes 对齐（横向 C：保留 nav 形态，只统一激活视觉）：
   accent-soft 底 + accent-2 文字，hover 由全局 .btn-ghost:hover 承担 */
.settings-categories [aria-current] {
    background: var(--accent-soft);
    color: var(--accent-2);
    border-color: transparent;
}
.settings-search-results {
    display: grid;
    gap: var(--space-2);
}
.settings-search-results button {
    justify-content: space-between;
    white-space: normal;
    text-align: left;
}
.settings-page [data-section]:focus {
    outline: 2px solid var(--accent);
    /* 定位卡片的聚焦指示画在卡片内沿：外描边会溢出到相邻卡片上 */
    outline-offset: -2px;
}
@media (max-width: 800px) {
    .settings-search {
        align-items: stretch;
        flex-direction: column;
    }
}

/* 缓存管理 */
.cache-total {
    margin-left: auto;
    font-size: var(--text-sm);
    font-variant-numeric: tabular-nums;
}
.cache-rows {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: var(--space-3) 0;
}
.cache-row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 38px;
    padding: 4px 0;
    border-bottom: 1px solid var(--border);
}
/* 行 hover 统一规则（GameView .installed-row「整组苏醒」定型）：行背景 var(--hover)，
 * 行内操作按钮整组提亮（card-2 底 + border-strong + text 色），不做位移、不点亮 accent；
 * accent 只在按钮自身 :hover 时出现。 */
.cache-row:hover,
.cache-row:focus-within {
    background: var(--hover);
}
.cache-row:hover .btn:not(:disabled),
.cache-row:focus-within .btn:not(:disabled) {
    background: var(--card-2);
    border-color: var(--border-strong);
    color: var(--text);
}
.cache-row:last-child {
    border-bottom: 0;
}
.cache-name {
    flex: 1 1 auto;
    min-width: 0;
    font-size: var(--text-sm);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.cache-size {
    flex: none;
    font-size: var(--text-xs);
    font-variant-numeric: tabular-nums;
}
.cache-actions {
    display: flex;
    gap: var(--space-3);
    justify-content: flex-end;
    flex-wrap: wrap;
}

/* 关于与更新 */
.upd-row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) 0;
    flex-wrap: wrap;
}
.upd-label {
    width: 84px;
    flex-shrink: 0;
    font-size: var(--text-sm);
    color: var(--text-dim);
}
.upd-value {
    font-weight: 650;
}
.upd-latest {
    color: var(--accent-2);
    font-size: var(--text-sm);
}
.upd-source {
    min-width: 220px;
}
.upd-mirror {
    flex: 1;
    min-width: 240px;
    font-size: var(--text-xs);
}
.upd-actions-row {
    gap: var(--space-2);
    margin-top: var(--space-1);
}
.upd-auto-hint {
    font-size: var(--text-xs);
}
.upd-pending-row {
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    background: var(--accent-soft);
    border: 1px solid color-mix(in srgb, var(--accent) 30%, transparent);
}
.upd-pending-text {
    font-size: var(--text-sm);
    font-weight: 600;
}
.upd-failed-row {
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--danger) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 26%, transparent);
}
.upd-failed-text {
    font-size: var(--text-xs);
    color: var(--danger);
}
/* 回退/本地安装弹窗 */
.upd-modal-subtitle {
    margin: 10px 0 0;
    font-size: 12px;
}
.upd-modal-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
}
.upd-modal-title {
    margin: 0;
    font-size: 22px;
    line-height: 1.4;
}
.upd-risk {
    margin: 0 0 18px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    font-size: var(--text-xs);
    font-weight: 500;
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border: 1px solid color-mix(in srgb, var(--danger) 26%, transparent);
    color: var(--danger);
}
.upd-release-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
}
.upd-release-item {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    padding: 16px;
    cursor: pointer;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    transition:
        border-color 0.15s ease,
        background 0.15s ease;
}
.upd-release-item:hover {
    border-color: var(--accent-deep);
}
.upd-release-item.selected {
    border-color: var(--accent);
    background: var(--accent-soft);
}
.upd-release-item input {
    margin-top: 5px;
    accent-color: var(--accent);
    flex-shrink: 0;
}
.upd-release-main {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-2);
    min-width: 0;
}
.upd-release-ver {
    font-weight: 650;
}
.upd-release-date {
    font-size: var(--text-xs);
}
.upd-release-summary {
    font-size: var(--text-xs);
    flex-basis: 100%;
}
.upd-modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-3);
    flex-wrap: wrap;
}
.upd-local-file {
    margin: 0;
    font-weight: 600;
    font-size: var(--text-sm);
    word-break: break-all;
}
.upd-local-check {
    display: flex;
    gap: var(--space-3);
    font-size: var(--text-sm);
    align-items: baseline;
    margin-top: 16px;
}
.upd-local-check > span:first-child {
    width: 72px;
    flex-shrink: 0;
    color: var(--text-dim);
}
.upd-ok {
    color: var(--accent-2);
}
.upd-warn {
    color: var(--danger);
}
.plugin-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
}
.plugin-row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--row-h);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
}
/* 行 hover 统一规则（GameView .installed-row「整组苏醒」定型）：行背景 var(--hover)，
 * 删除按钮与开关整组苏醒；accent 只在按钮自身 :hover 时出现 */
.plugin-row:hover,
.plugin-row:focus-within {
    background: var(--hover);
}
.plugin-row:hover .btn:not(:disabled),
.plugin-row:focus-within .btn:not(:disabled) {
    background: var(--card-2);
    border-color: var(--border-strong);
    color: var(--text);
}
.plugin-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
}
.plugin-name {
    font-weight: 600;
}
.plugin-meta {
    font-size: var(--text-xs);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.plugin-actions {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex-wrap: wrap;
}
.download-setting {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-5);
}
.download-setting .input {
    width: 160px;
}
.download-setting-col {
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-2);
    margin-top: var(--space-3);
}
.download-setting-col .input {
    width: 100%;
}
.download-setting-col small {
    font-weight: 400;
}
.upd-link {
    color: var(--accent-2);
}
.setting-target {
    scroll-margin-top: var(--space-5);
}
.setting-target:focus {
    outline: 2px solid var(--accent);
    /* 定位卡片的聚焦指示画在卡片内沿：外描边会溢出到相邻卡片上 */
    outline-offset: -2px;
}
/* 页面骨架：结构由本组件 scoped 接管；宽度保留实测值 1120px（待总管回写 UI_SYSTEM.md §4 页宽族）。
   注意：全局 .page 未定义宽度，宽度修饰类（.page--form 等）不归本组件创建。 */
.settings-loading-card {
    /* 加载空态容器：EmptyState 自带内边距与排版，这里只挂卡片背景 */
    padding: 0;
}
.settings-loading-spin {
    /* 加载态放大主 .spin（全局 14px 偏小，空态图标区按 32px 视觉位） */
    width: 28px;
    height: 28px;
    border-width: 3px;
}

/* 小卡片两两成行（顺序横向向下），窄窗口自动换行堆叠 */
.settings-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: var(--card-gap);
    align-items: stretch;
}
.settings-grid > .card {
    min-width: 0;
}

.group {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--card-pad);
}
.group-title {
    font-size: var(--text-sm);
    font-weight: 700;
    margin: 0;
    line-height: 1.5;
}
.group-hint {
    font-size: var(--text-xs);
    margin: 0;
    line-height: 1.6;
}
.group-error {
    font-size: var(--text-xs);
    margin: 0;
    color: var(--danger);
}
.group-inline {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
}

/* PCL 式折叠卡片：折叠态 = 标题行（行高）+ 右侧箭头；展开态内容统一内边距 */
.collapse {
    padding: 0;
}
.collapse-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: var(--row-h);
    padding: var(--space-2) var(--card-pad);
    cursor: pointer;
    list-style: none;
    user-select: none;
}
.collapse-head::-webkit-details-marker {
    display: none;
}
.collapse-head:hover .group-title {
    color: var(--accent-2);
}
.collapse-arrow {
    width: 7px;
    height: 7px;
    border-right: 2px solid var(--text-dim);
    border-bottom: 2px solid var(--text-dim);
    /* 折叠态：箭头朝上（PCL 折叠卡片右上箭头） */
    transform: rotate(-45deg);
    transition: transform 0.18s ease;
    flex-shrink: 0;
}
.collapse[open] > .collapse-head .collapse-arrow {
    /* 展开态：箭头朝下 */
    transform: rotate(45deg);
}
.collapse-body {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-3) var(--card-pad) var(--card-pad);
    border-top: 1px solid var(--border);
}

/* 功能开关行 */
.feature-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: 40px;
    padding: var(--space-1) var(--space-2);
    border-bottom: 1px solid var(--border);
}
.feature-row:last-child {
    border-bottom: none;
}
/* 开关行 hover（横向 F 补齐，「整组苏醒」规则）：行内只有开关无按钮组，
 * 仅做整行 var(--hover) 背景，不点亮任何 accent */
.feature-row:hover {
    background: var(--hover);
}
.feature-name {
    font-size: var(--text-sm);
}

/* Java 列表 */
.java-list {
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    overflow: hidden;
}
.java-scan-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card-2);
}
.java-scan-status {
    display: flex;
    flex: 1;
    min-width: 0;
    flex-direction: column;
    gap: var(--space-1);
    font-size: var(--text-xs);
}
.java-scan-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
/* 进度条形态统一（横向 D）：与 .mem-slider 轨道同规格——4px 胶囊、令牌取色。
   待总管收编全局 .progress-bar 后替换（不在此页自造全局类）。 */
.java-scan-track {
    height: 4px;
    overflow: hidden;
    border-radius: 999px;
    background: color-mix(in srgb, var(--text-dim) 26%, transparent);
}
.java-scan-track span {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 0.15s ease;
}
.java-list-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-2) var(--space-3);
    background: var(--card-2);
    font-size: var(--text-xs);
}
.java-item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--row-h);
    padding: var(--space-1) var(--space-3);
    border-top: 1px solid var(--border);
    font-size: var(--text-sm);
}
/* 行 hover（横向 F 补齐，「整组苏醒」规则）：行背景 var(--hover)，
 * 「隐藏」按钮整组苏醒；按钮自身 :hover 仍是危险色（唯一指向反馈） */
.java-item:hover,
.java-item:focus-within {
    background: var(--hover);
}
.java-item:hover .java-item-hide,
.java-item:focus-within .java-item-hide {
    background: var(--card-2);
    color: var(--text);
}
.java-item-ver {
    font-weight: 600;
    flex-shrink: 0;
}
.java-item-path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: ui-monospace, Consolas, monospace;
    font-size: var(--text-xs);
}
.java-item-hide {
    border: none;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
    font-size: var(--text-md);
    padding: 0 var(--space-1);
    border-radius: var(--radius-sm);
}
.java-item-hide:hover {
    color: var(--danger);
    background: var(--danger-soft);
}
.java-add-row {
    display: flex;
    gap: var(--space-2);
}
.java-auto-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card-2);
    cursor: pointer;
}
.java-auto-text {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
}
.java-auto-title {
    font-size: var(--text-sm);
    font-weight: 600;
}
.java-auto-desc {
    font-size: var(--text-xs);
    line-height: 1.6;
}

/* 目录 */
.dir-row {
    display: flex;
    gap: var(--space-3);
}
.dir-row .input {
    flex: 1;
    min-width: 0;
    font-size: var(--text-sm);
}
.dir-btn {
    flex-shrink: 0;
}
.download-location-row {
    flex-wrap: wrap;
    align-items: center;
}
.download-location-select {
    flex: 1 1 220px;
    min-width: 0;
}
.download-location-path {
    width: 100%;
    margin-top: var(--space-3);
    font-size: var(--text-sm);
}

/* 内存 */
.memory-row {
    display: flex;
    align-items: center;
    gap: var(--space-4);
}
.memory-value {
    flex: none;
    /* 固定宽度：数值位数变化不得挤压/拉伸滑块轨道（双单位最坏情形「128658MB (125.64G)」容纳得下） */
    width: 172px;
    text-align: right;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    color: var(--accent-2);
    cursor: text;
    border-radius: var(--radius-sm);
    padding: 2px var(--space-1);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.memory-value:hover {
    background: var(--hover);
}
.memory-input {
    width: 88px;
    text-align: right;
}
.memory-auto-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-4);
    padding-bottom: var(--space-3);
    margin-bottom: var(--space-3);
    border-bottom: 1px solid var(--border);
}
/* 自定义内存滑块：拇指拖拽，轨道不响应点击（不抢鼠标）。
   滑杆形态已全部走令牌（4px 胶囊轨道 + accent 填充）；交互逻辑不动。
   待总管收编全局 .progress-bar（横向 D 三形态之一：slider）后统一替换。 */
.mem-slider {
    position: relative;
    flex: 1;
    height: 24px;
    touch-action: none;
}
.mem-slider-track {
    position: absolute;
    left: 0;
    right: 0;
    top: 50%;
    /* 规格对齐 PCL：轨道是细分隔线而不是粗胶囊 */
    height: 4px;
    transform: translateY(-50%);
    border-radius: 999px;
    background: color-mix(in srgb, var(--text-dim) 26%, transparent);
    pointer-events: none;
}
.mem-slider-fill {
    position: absolute;
    left: 0;
    top: 50%;
    height: 4px;
    transform: translateY(-50%);
    border-radius: 999px;
    background: var(--accent);
    pointer-events: none;
    /* 拖动中禁用过渡：否则填充追着指针值跑=前后抽搐闪现（用户实测报告） */
    transition: width 0.12s ease;
}
.mem-slider:has(.mem-slider-thumb.dragging) .mem-slider-fill {
    transition: none;
}
/* 圆点：12px 空心，hover/拖动只变色不放大（PCL 手感，避免拖动时忽大忽小） */
.mem-slider-thumb {
    position: absolute;
    top: 50%;
    width: 12px;
    height: 12px;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    background: var(--card-solid, var(--card));
    border: 2px solid var(--accent);
    cursor: grab;
    transition:
        background 0.15s ease,
        border-color 0.15s ease;
}
.mem-slider-thumb:hover,
.mem-slider-thumb.dragging {
    background: var(--accent);
}
.mem-slider-thumb.dragging {
    cursor: grabbing;
}
.memory-warn {
    margin-top: var(--space-2);
    font-size: var(--text-xs);
    color: var(--danger);
}
.memory-info {
    margin-top: var(--space-2);
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-xs);
}
.memory-refresh {
    border: none;
    background: transparent;
    color: var(--accent-2);
    font-size: var(--text-xs);
    cursor: pointer;
    padding: 0;
}
.memory-refresh:hover {
    text-decoration: underline;
}

/* 分辨率 */
.remember-window-row {
    display: flex;
    align-items: center;
    gap: 20px;
    margin-top: 18px;
    padding-top: 16px;
    border-top: 1px solid var(--border);
}
.remember-window-row > div {
    flex: 1;
    min-width: 0;
}
.remember-window-row .switch {
    flex-shrink: 0;
}
.resolution-row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex-wrap: wrap;
}
.res-field {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex: 1;
    min-width: 0;
}
.res-label {
    font-size: var(--text-sm);
    flex-shrink: 0;
}
.res-x {
    flex-shrink: 0;
}
.resolution-mode {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex-shrink: 0;
    font-size: var(--text-md);
}
.resolution-mode .resolution-mode-select {
    min-width: 108px;
}

/* 镜像 */
.mirror-options {
    display: flex;
    gap: var(--space-3);
    flex-wrap: wrap;
}
.mirror-option {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    padding: 0 var(--space-4);
    min-height: var(--ctl-h);
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--card-2);
    color: var(--text);
    font-size: var(--text-sm);
    cursor: pointer;
    white-space: nowrap;
    transition:
        border-color 0.15s ease,
        background 0.15s ease,
        color 0.15s ease;
}
.mirror-option input {
    display: none;
}
.mirror-option:hover {
    border-color: var(--text-dim);
}
.mirror-option.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent-2);
}

.mono {
    font-size: var(--text-sm);
}

.java-loading {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-1) 0;
}

/* Two scopes share compact, state-preserving category panels. */
.settings-page {
    height: 100%;
    min-height: 0;
    display: grid !important;
    grid-template-columns: minmax(0, 1fr) minmax(220px, 340px);
    grid-template-rows: auto auto auto minmax(0, 1fr);
    gap: var(--space-3) !important;
    padding: 0 !important;
    /* 实宽 1120px（横向 A）：删除 !important 硬编码，保留 scoped 实宽，待回写 UI_SYSTEM.md §4 */
    max-width: 1120px;
    position: relative;
}
.settings-page > .page-head {
    grid-row: 1;
    grid-column: 1;
    margin: 0 !important;
    align-self: center;
}
.settings-navigation {
    display: contents;
}
.settings-search {
    grid-column: 2;
    grid-row: 1;
    min-width: 0;
}
.settings-scopes {
    grid-column: 1/-1;
    grid-row: 2;
    display: flex;
    gap: var(--space-2);
}
.settings-scopes .btn {
    font-size: var(--text-md);
    font-weight: 650;
    min-height: var(--ctl-h);
    padding: var(--space-2) var(--space-4);
    border-color: transparent;
}
.settings-scopes [aria-current] {
    background: var(--accent-soft);
    color: var(--accent-2);
}
.settings-categories {
    grid-column: 1/-1;
    grid-row: 3;
    display: flex;
    flex-wrap: wrap;
    margin: 0;
    border-bottom: 1px solid var(--border);
    padding: 0 0 var(--space-2);
    gap: var(--space-1);
}
.settings-categories .btn {
    border: 0;
    border-radius: var(--radius-sm);
    min-height: 32px;
    padding: var(--space-1) var(--space-3);
    font-size: var(--text-sm);
}
.settings-body {
    grid-column: 1/-1;
    grid-row: 4;
    min-height: 0;
    overflow: auto;
    scrollbar-gutter: stable;
    display: flex;
    flex-direction: column;
    gap: var(--card-gap);
    padding: 2px var(--space-2) var(--space-5) 0;
}
.settings-body > * {
    flex-shrink: 0;
}
.settings-search-results {
    position: absolute;
    right: 0;
    top: 48px;
    z-index: var(--z-menu);
    width: min(480px, 100%);
    max-height: 60vh;
    overflow: auto;
    padding: 12px;
    background: var(--surface-solid);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow);
}
/* 设置卡片两两成行（横竖排并用，UX"相邻等长"）：窄窗口自动换行堆叠。
   此前被强制单列导致左栏拉长、右栏留白，现恢复 auto-fit 两列。 */
.settings-page .settings-grid {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr));
    align-items: stretch;
    gap: var(--card-gap);
}
.settings-page .settings-grid > .card {
    height: auto;
    min-width: 0;
}
.settings-page [data-section] {
    scroll-margin-top: 12px;
}
.settings-body .group {
    padding: var(--card-pad);
}
.settings-body .collapse {
    padding: 0;
    gap: 0;
}
.settings-body .collapse-body {
    padding: 0 var(--card-pad) var(--card-pad);
    gap: var(--space-3);
}
.settings-body .collapse-head {
    min-height: 52px;
    padding: 0 var(--card-pad);
}
.settings-body .group-title {
    font-size: var(--text-md);
    margin-bottom: var(--space-2);
}
.settings-body .collapse-head .group-title {
    margin: 0;
}
.settings-body .group-hint {
    font-size: 12px;
    line-height: 1.6;
    margin: 6px 0;
}
.settings-body .group-inline {
    align-items: center;
    gap: 16px;
}
.settings-body .group-inline > div {
    flex: 1;
    min-width: 0;
}
.settings-body .group-inline .switch {
    flex: none;
}
.settings-body [data-section='motion'] {
    padding: 12px 18px;
    order: 1;
}
.settings-body [data-section='motion'] p {
    font-size: 12px;
    line-height: 1.6;
    margin: 0;
}
.settings-body .background-settings {
    order: 2;
    display: grid;
    gap: var(--card-gap);
}
.feature-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    column-gap: 24px;
}
.feature-grid > .group-hint,
.feature-section-title {
    grid-column: 1/-1;
}
.feature-section-title {
    margin: 8px 0 2px;
    font-size: 12px;
    color: var(--text-dim);
}
.feature-row {
    min-height: 40px;
    padding: 6px 0;
}
.runtime-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
    align-items: start;
}
.runtime-grid [data-section='jvm'] {
    grid-column: 1/-1;
}
.runtime-grid .java-auto-row,
.runtime-grid .memory-auto-row {
    margin: 0 0 8px;
    padding: 0 0 10px;
    gap: 12px;
}
.runtime-grid .java-auto-title {
    font-size: 13px;
}
.runtime-grid .java-auto-desc {
    font-size: 12px;
    line-height: 1.55;
    margin-top: 4px;
}
.runtime-grid .memory-info {
    font-size: 12px;
    margin: 10px 0 0;
}
.memory-refresh {
    flex: none;
    white-space: nowrap;
}
.java-detected > summary {
    padding: 10px 0;
    color: var(--text-dim);
    font-size: 13px;
}
.runtime-grid .java-list {
    max-height: 200px;
    overflow: auto;
}
.download-mirror-group {
    margin-bottom: 10px;
}
.download-mirror-options .group-title {
    font-size: 13px;
}
.download-setting {
    min-height: 44px;
}
.advanced-setting {
    margin-top: 10px;
}
.settings-body .resolution-row {
    margin-top: 8px;
}
.settings-body .resolution-mode {
    margin-top: 10px;
}
.settings-body .upd-row {
    min-height: 38px;
    margin: 0;
    padding: 6px 0;
}
.settings-body .update-maintenance {
    margin-top: 8px;
}
@media (max-width: 1100px) {
    .runtime-grid {
        grid-template-columns: minmax(0, 1fr);
    }
}
@media (max-width: 800px) {
    .settings-page {
        grid-template-columns: minmax(0, 1fr);
        grid-template-rows: auto auto auto auto minmax(0, 1fr);
    }
    .settings-search {
        grid-row: 2;
        grid-column: 1;
    }
    .settings-scopes {
        grid-row: 3;
    }
    .settings-categories {
        grid-row: 4;
    }
    .settings-body {
        grid-row: 5;
    }
    .settings-search-results {
        top: 92px;
    }
    .feature-grid {
        grid-template-columns: minmax(0, 1fr);
    }
    .theme-options {
        grid-template-columns: repeat(2, minmax(0, 1fr));
    }
}
</style>
