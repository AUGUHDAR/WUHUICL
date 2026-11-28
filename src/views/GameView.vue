<script setup lang="ts">
import { formatReleaseTime } from '@shared/releaseTime';
import { openInstanceCenter } from '../instanceCenter';
import ContentSkeleton from '../components/ContentSkeleton.vue';
import AppMenu from '../components/AppMenu.vue';
import AppModal from '../components/AppModal.vue';
import type { AppMenuItem } from '../components/AppMenu.vue';
import { catalogSession } from '../catalogCache';
import { computed, onMounted, onUnmounted, reactive, ref, watch } from 'vue';
import {
    cleanupPartialInstall,
    errText,
    formatSpeed,
    getIsolationPlan,
    getSettings,
    getInstalled,
    installVersion,
    launchGame,
    listFabricApi,
    listFolders,
    listJava,
    listLoaders,
    onInstallDone,
    openDir,
    openGameFolder,
    showFolderContextMenu,
    removeFolder,
    removeVersion,
    renameFolder,
    renameVersion,
    saveSettings,
    scanFolder,
    selectDir,
    setDefaultFolder,
    setDownloadFolder,
    setVersionIsolation,
    setVersionJava,
    setVersionResolution,
    updateVersionCategories
} from '../api';
import {
    selectInstance,
    applyLaunchState,
    displayVersionName,
    displayVersionSub,
    fmtLastPlayed,
    isFavorite,
    progressMono,
    refreshInstalled,
    renameLastPlayed,
    sortWithFavorite,
    store,
    toast,
    toggleFavorite,
    versionIconUrl
} from '../store';
import { instanceLaunchBusy } from '@shared/launchTracking';
import ConfirmModal from '../components/ConfirmModal.vue';
import TabPills from '../components/TabPills.vue';
import EmptyState from '../components/EmptyState.vue';
import IconPickerModal from '../components/IconPickerModal.vue';
import SelectMenu from '../components/SelectMenu.vue';
import RecordingModPicker from '../components/RecordingModPicker.vue';
import FavoriteModsPicker from '../components/FavoriteModsPicker.vue';
import UiGlyph from '../components/UiGlyph.vue';
import VersionCategoriesPanel from '../components/VersionCategoriesPanel.vue';
import {
    VERSION_CATEGORY_ALL,
    VERSION_CATEGORY_FAVORITES,
    VERSION_CATEGORY_UNCLASSIFIED,
    versionCategoryOf,
    versionMatchesCategory
} from '@shared/versionCategories';
const favoritesReady = ref(true);
import ThumbnailPickerModal from '../components/ThumbnailPickerModal.vue';
import { launchWithMinecraft2ShellCheck } from '../minecraft2ShellLaunch';
import LauncherImportModal from '../components/LauncherImportModal.vue';
import type {
    FabricApiVersion,
    FolderScanResult,
    GameFolder,
    GameResolution,
    GameWindowMode,
    InstallOptions,
    InstalledVersion,
    ImageFit,
    IsolationMigrationPlan,
    LoaderName,
    RemoteVersion,
    VersionCategoryAction
} from '@shared/types';

// 列表范围独立于安装目标，保留其他页面的当前目录语义。
const allInstalled = ref<InstalledVersion[]>([]);
const installedFolder = ref('');
const installedError = ref('');
const installedLoading = ref(false);
const folderToolsOpen = ref(false);
const installedSearch = ref(sessionStorage.getItem('kamucl.game.installedSearch') || '');
watch(installedSearch, (value) => sessionStorage.setItem('kamucl.game.installedSearch', value));
const installedCategory = ref(VERSION_CATEGORY_ALL),
    categoryManagerOpen = ref(false),
    categoryBusy = ref(false),
    categoryError = ref('');
const categories = computed(() => store.settings?.versionCategories ?? []);
const categoryOf = (v: InstalledVersion) =>
    versionCategoryOf(store.settings, v.folder, v.id, window.kamucl.platform);
const categoryLabel = (v: InstalledVersion) =>
    categories.value.find((c) => c.id === categoryOf(v))?.name ?? '';
const categoryCounts = computed(() =>
    Object.fromEntries(
        categories.value.map((c) => [
            c.id,
            allInstalled.value.filter((v) => categoryOf(v) === c.id).length
        ])
    )
);
watch(categories, (list) => {
    if (
        ![
            VERSION_CATEGORY_ALL,
            VERSION_CATEGORY_FAVORITES,
            VERSION_CATEGORY_UNCLASSIFIED,
            ...list.map((c) => c.id)
        ].includes(installedCategory.value)
    )
        installedCategory.value = VERSION_CATEGORY_ALL;
});
async function onCategoryAction(action: VersionCategoryAction): Promise<boolean> {
    if (categoryBusy.value) return false;
    categoryBusy.value = true;
    categoryError.value = '';
    try {
        store.settings = await updateVersionCategories(action);
        if (action.type === 'remove' && installedCategory.value === action.id)
            installedCategory.value = VERSION_CATEGORY_UNCLASSIFIED;
        return true;
    } catch (error) {
        categoryError.value = '保存分类失败：' + errText(error);
        return false;
    } finally {
        categoryBusy.value = false;
    }
}
let installedGeneration = 0;
async function refreshAllInstalled() {
    const generation = ++installedGeneration;
    installedLoading.value = true;
    installedError.value = '';
    try {
        const next = await getInstalled(true);
        if (generation === installedGeneration) {
            allInstalled.value = next;
            installedError.value = '';
        }
    } catch (e) {
        if (generation === installedGeneration) installedError.value = errText(e);
    } finally {
        if (generation === installedGeneration) installedLoading.value = false;
    }
}
watch(
    () => store.installed,
    () => {
        void refreshAllInstalled();
    }
);
watch(
    () => JSON.stringify(store.settings?.folders),
    () => {
        void refreshAllInstalled();
    }
);
const folderKey = (p: string) => p.replace(/\\/g, '/').replace(/\/$/, '').toLowerCase();
const installedFolderOptions = computed(() => [
    { value: '', label: '全部文件夹' },
    { value: '@current', label: '当前文件夹' },
    ...(store.settings?.folders ?? []).map((f) => ({
        value: f.path,
        label: `${f.name} · ${f.path}`
    }))
]);
watch(installedFolderOptions, (options) => {
    if (!options.some((o) => o.value === installedFolder.value)) installedFolder.value = '';
});
// ---------------- 清单加载 ----------------
const cachedCatalog = catalogSession.peek();
const manifest = ref<RemoteVersion[]>(cachedCatalog?.versions ?? []);
const loading = ref(false);
const loadError = ref('');
const staleCatalog = ref(cachedCatalog?.stale ?? false);
const checkedAt = ref(cachedCatalog?.checkedAt ?? 0);
let disposed = false;
let lastAttempt = 0;
let catalogTimer: ReturnType<typeof setInterval> | undefined;

/** Each visit starts with local instances; remote metadata is loaded only on demand. */
const tab = ref<'download' | 'installed'>(
    sessionStorage.getItem('kamucl.game.tab') === 'download' ? 'download' : 'installed'
);
watch(tab, (value) => sessionStorage.setItem('kamucl.game.tab', value));
/** 跨启动器实例导入弹窗 */
const launcherImportOpen = ref(false);
watch(tab, (value) => {
    if (value === 'download') void load();
});

// ---------------- 页级 tab（TabPills 共享药丸，count 角标沿用「已安装（n）」语义） ----------------
const gameTabItems = computed(() => [
    { value: 'download', label: '版本下载' },
    { value: 'installed', label: '已安装', count: allInstalled.value.length || undefined }
]);
function setGameTab(value: string) {
    tab.value = value as 'download' | 'installed';
}

async function load(refresh = false) {
    if (loading.value || disposed) return;
    lastAttempt = Date.now();
    loading.value = true;
    loadError.value = '';
    try {
        const result = await catalogSession.load(refresh);
        if (disposed) return;
        manifest.value = result.versions;
        staleCatalog.value = result.stale;
        checkedAt.value = result.checkedAt;
    } catch (e) {
        if (!disposed) loadError.value = errText(e);
    } finally {
        if (!disposed) loading.value = false;
    }
}
function checkCatalogOnReturn() {
    if (
        tab.value === 'download' &&
        document.visibilityState === 'visible' &&
        Date.now() - lastAttempt >= 60_000
    )
        void load();
}
onUnmounted(() => {
    disposed = true;
    stopInstallDone?.();
    clearInterval(catalogTimer);
    window.removeEventListener('focus', checkCatalogOnReturn);
    document.removeEventListener('visibilitychange', checkCatalogOnReturn);
});

// ---------------- 游戏文件夹（统一管理入口） ----------------
const folders = ref<GameFolder[]>([]);
const activeFolder = ref('');
const installFolder = computed(
    () => store.settings?.folders.find((folder) => folder.isDefault)?.path || activeFolder.value
);
watch(
    () => store.settings?.folders,
    (value) => {
        if (value) folders.value = value;
    },
    { deep: true }
);
watch(
    () => store.settings?.activeFolder,
    (folder) => {
        if (folder && folder !== activeFolder.value) {
            activeFolder.value = folder;
            void refreshFolderScan(false);
        }
    }
);
const folderScan = ref<FolderScanResult | null>(null);
const folderBusy = ref(false);
let folderScanGeneration = 0;
watch(
    activeFolder,
    () => {
        folderScanGeneration++;
        folderScan.value = null;
    },
    { flush: 'sync' }
);
const folderRename = reactive({ open: false, name: '', busy: false, error: '' });
const folderRemove = reactive({ open: false, busy: false });

const currentFolder = computed(() =>
    folders.value.find((folder) => folder.path === activeFolder.value)
);
/** 失效文件夹死锁解除：检测到当前绑定文件夹不存在（被删除/重命名）时给「移除绑定/稍后处理」选择 */
const folderMissingDismissed = ref(false);
const folderMissing = computed(
    () => folderScan.value?.structure === 'missing' && !folderMissingDismissed.value
);
/** 移除失效绑定后刷新 */
async function removeMissingFolder() {
    if (!activeFolder.value || folderRemove.busy) return;
    folderRemove.busy = true;
    try {
        await removeFolder(activeFolder.value);
        folderMissingDismissed.value = false;
        await loadFolderState();
        store.settings = await getSettings();
        toast('已移除失效的文件夹绑定', 'success');
    } catch (error) {
        toast(`移除失败：${errText(error)}`, 'error');
    } finally {
        folderRemove.busy = false;
    }
}

async function refreshFolderScan(syncList = true) {
    const folder = activeFolder.value;
    if (!folder) return;
    const generation = ++folderScanGeneration;
    const isCurrent = () =>
        generation === folderScanGeneration && folderKey(folder) === folderKey(activeFolder.value);
    folderBusy.value = true;
    try {
        const result = await scanFolder(folder);
        if (!isCurrent()) return;
        folderScan.value = result;
        if (syncList) {
            await refreshInstalled();
            if (!isCurrent()) return;
            await refreshAllInstalled();
        }
    } catch (error) {
        if (!isCurrent()) return;
        folderScan.value = null;
        toast(`扫描游戏文件夹失败：${errText(error)}`, 'error');
    } finally {
        if (isCurrent()) folderBusy.value = false;
    }
}

async function loadFolderState() {
    try {
        const state = await listFolders();
        folders.value = state.folders;
        activeFolder.value = state.active;
        await refreshFolderScan();
    } catch (error) {
        toast(`读取游戏文件夹失败：${errText(error)}`, 'error');
    }
}

async function chooseFolderPath(selected: string) {
    if (!selected || selected === installFolder.value || folderBusy.value) return;
    folderBusy.value = true;
    let committed = false;
    try {
        folders.value = await setDefaultFolder(selected);
        committed = true;
        const destination = folders.value.find((folder) => folder.isDefault)!.path;
        if (store.settings)
            store.settings = {
                ...store.settings,
                folders: folders.value,
                activeFolder: destination,
                gameDir: destination
            };
        store.settings = await getSettings();
        activeFolder.value = store.settings.activeFolder;
        store.resourceVersionId = '';
        await refreshInstalled();
        await refreshFolderScan(false);
        toast(`默认下载位置已改为「${currentFolder.value?.name ?? '游戏文件夹'}」`, 'success');
    } catch (error) {
        toast(
            committed
                ? `下载位置已保存，但列表暂未刷新，请重试：${errText(error)}`
                : `切换失败：${errText(error)}`,
            committed ? 'info' : 'error'
        );
        if (!committed) await loadFolderState();
    } finally {
        folderBusy.value = false;
    }
}

async function addGameFolder() {
    let committed = false;
    try {
        const selected = await selectDir();
        if (!selected) return;
        folderBusy.value = true;
        folders.value = await setDownloadFolder(selected);
        committed = true;
        const destination = folders.value.find((folder) => folder.isDefault)!.path;
        if (store.settings)
            store.settings = {
                ...store.settings,
                folders: folders.value,
                activeFolder: destination,
                gameDir: destination
            };
        const state = await listFolders();
        folders.value = state.folders;
        activeFolder.value = state.active;
        store.settings = await getSettings();
        await refreshInstalled();
        await refreshFolderScan(false);
        const count = folderScan.value?.versions.length ?? 0;
        toast(`默认下载位置已更改，识别到 ${count} 个版本；原位置的游戏已保留`, 'success');
    } catch (error) {
        toast(
            committed
                ? `下载位置已保存，但列表暂未刷新，请重试：${errText(error)}`
                : `添加失败：${errText(error)}`,
            committed ? 'info' : 'error'
        );
    } finally {
        folderBusy.value = false;
    }
}

async function markCurrentDefault() {
    if (!activeFolder.value || currentFolder.value?.isDefault) return;
    folderBusy.value = true;
    let committed = false;
    try {
        folders.value = await setDefaultFolder(activeFolder.value);
        committed = true;
        const destination = folders.value.find((folder) => folder.isDefault)!.path;
        if (store.settings)
            store.settings = {
                ...store.settings,
                folders: folders.value,
                activeFolder: destination,
                gameDir: destination
            };
        store.settings = await getSettings();
        toast('已设为默认游戏文件夹', 'success');
    } catch (error) {
        toast(
            committed
                ? `下载位置已保存，请刷新页面读取：${errText(error)}`
                : `设置失败：${errText(error)}`,
            committed ? 'info' : 'error'
        );
    } finally {
        folderBusy.value = false;
    }
}

function openFolderRename() {
    if (!currentFolder.value) return;
    folderRename.name = currentFolder.value.name;
    folderRename.error = '';
    folderRename.open = true;
}

function submitRenameOnEnter(event: KeyboardEvent, submit: () => void) {
    if (event.isComposing || event.defaultPrevented) return;
    event.preventDefault();
    void submit();
}

async function confirmFolderRename() {
    if (!activeFolder.value || folderRename.busy) return;
    folderRename.busy = true;
    folderRename.error = '';
    try {
        folders.value = await renameFolder(activeFolder.value, folderRename.name);
        folderRename.open = false;
        store.settings = await getSettings();
        toast('显示名称已更新', 'success');
    } catch (error) {
        folderRename.error = errText(error);
    } finally {
        folderRename.busy = false;
    }
}

async function confirmFolderRemove() {
    if (!activeFolder.value || folderRemove.busy) return;
    folderRemove.busy = true;
    try {
        await removeFolder(activeFolder.value);
        folderRemove.open = false;
        await loadFolderState();
        store.settings = await getSettings();
        toast('已解除文件夹绑定；磁盘中的游戏、存档和 MOD 均未删除', 'success');
    } catch (error) {
        toast(`解除绑定失败：${errText(error)}`, 'error');
    } finally {
        folderRemove.busy = false;
    }
}

async function revealCurrentFolder() {
    if (!activeFolder.value) return;
    try {
        await openGameFolder(activeFolder.value);
    } catch (error) {
        toast(`打开文件夹失败：${errText(error)}`, 'error');
    }
}

onMounted(() => {
    stopInstallDone = onInstallDone((result) => {
        if (result.ok || result.cancelled) failedInstallTargets.delete(result.versionId);
    });
    window.addEventListener('focus', checkCatalogOnReturn);
    document.addEventListener('visibilitychange', checkCatalogOnReturn);
    catalogTimer = setInterval(() => {
        if (tab.value === 'download' && document.visibilityState === 'visible') void load();
    }, 5 * 60_000);
    void loadFolderState();
});

// ---------------- 搜索与筛选（页内即时搜索，不联动顶栏全局关键词） ----------------
type TypeFilter = 'all' | 'release' | 'snapshot' | 'old';
const typeFilter = ref<TypeFilter>((() => {
    const saved = sessionStorage.getItem('kamucl.game.typeFilter');
    return saved === 'all' || saved === 'release' || saved === 'snapshot' || saved === 'old'
        ? saved
        : 'release';
})());
watch(typeFilter, (value) => sessionStorage.setItem('kamucl.game.typeFilter', value));

const typeFilters: Array<{ value: TypeFilter; label: string }> = [
    { value: 'release', label: '正式版' },
    { value: 'all', label: '全部' },
    { value: 'snapshot', label: '快照' },
    { value: 'old', label: '旧版' }
];

const typeText: Record<RemoteVersion['type'], string> = {
    release: '正式版',
    snapshot: '快照',
    old_beta: 'Beta 旧版',
    old_alpha: 'Alpha 旧版'
};

/* release 金 / snapshot 青灰 / 旧版 dim */
const typeTagClass = (t: RemoteVersion['type']) =>
    t === 'release' ? 'tag-gold' : t === 'snapshot' ? 'tag-cyan' : '';

/** 版本图标走 UiGlyph 真实素材（PCL 同款）：快照=命令方块，远古版=圆石，正式版=草方块 */
const versionGlyph = (t: RemoteVersion['type']) =>
    t === 'snapshot' ? 'snapshot' : t === 'old_beta' || t === 'old_alpha' ? 'stone' : 'vanilla';
const versionGroupGlyph = (key: string) =>
    key.startsWith('snap') ? 'snapshot' : key.startsWith('old') ? 'stone' : 'vanilla';

/** 页内搜索词：只影响版本列表，与顶栏全局搜索互不干扰 */
const localKeyword = ref('');
const keyword = computed(() => localKeyword.value.trim().toLowerCase());

/** ETA 由主进程基于字节速度指数平滑；未知总量/暂停时不伪造。 */
function progressEta(id: string) {
    const p = versionProgress(id);
    const eta = p?.etaSeconds;
    if (eta == null || !Number.isFinite(eta) || eta <= 3) return '';
    if (eta >= 3600) return `本阶段约剩 ${Math.ceil(eta / 3600)}h`;
    if (eta >= 60) return `本阶段约剩 ${Math.ceil(eta / 60)}min`;
    return `本阶段约剩 ${Math.round(eta)}s`;
}
function versionProgress(id: string) {
    return store.installProgress[id] ?? { stage: 'version-json', progress: 0, text: '等待下载' };
}

const filtered = computed(() =>
    manifest.value.filter((v) => {
        if (keyword.value && !v.id.toLowerCase().includes(keyword.value)) return false;
        if (typeFilter.value === 'all') return true;
        if (typeFilter.value === 'old') return v.type === 'old_beta' || v.type === 'old_alpha';
        return v.type === typeFilter.value;
    })
);

const formatDate = formatReleaseTime;
const latestRelease = computed(() => manifest.value.find((v) => v.type === 'release'));

// ---------------- 大版本折叠（对应 PCL/HMCL 的版本列表分组） ----------------
/** 分组键：正式版按 1.X（如 1.21）；快照按年份；旧版归 Alpha / Beta */
function majorGroup(v: RemoteVersion): { key: string; label: string } {
    if (v.type === 'old_alpha') return { key: 'old-alpha', label: 'Alpha 远古版' };
    if (v.type === 'old_beta') return { key: 'old-beta', label: 'Beta 旧版' };
    // 快照：23w45a / 1.20-pre1 等统一按年份归组，年份取不到再退回快照
    const snapYear = /^(\d{2})w\d{2}/.exec(v.id)?.[1];
    if (v.type === 'snapshot' && snapYear)
        return { key: `snap-20${snapYear}`, label: `20${snapYear} 快照` };
    // 正式版：主版本号（1.21.4 → 1.21）；无匹配时归「其他」
    const major = /^(\d+\.\d+)/.exec(v.id)?.[1];
    if (major) return { key: major, label: major };
    return v.type === 'snapshot'
        ? { key: 'snapshot', label: '快照' }
        : { key: 'other', label: '其他版本' };
}
interface VersionGroup {
    key: string;
    label: string;
    versions: RemoteVersion[];
    installed: number;
    newest: number;
}
const groups = computed<VersionGroup[]>(() => {
    const map = new Map<string, VersionGroup>();
    for (const v of filtered.value) {
        const { key, label } = majorGroup(v);
        let group = map.get(key);
        if (!group) {
            group = { key, label, versions: [], installed: 0, newest: 0 };
            map.set(key, group);
        }
        group.versions.push(v);
        if (isInstalled(v)) group.installed++;
        group.newest = Math.max(group.newest, Date.parse(v.releaseTime) || 0);
    }
    // 组内按发布时间降序（与平铺列表一致），组间按最新版本排序
    for (const group of map.values())
        group.versions.sort((a, b) => Date.parse(b.releaseTime) - Date.parse(a.releaseTime));
    return [...map.values()].sort((a, b) => b.newest - a.newest);
});
/** 展开状态：默认全部折叠；含最新正式版的组与搜索命中的组自动展开，用户手动展开的组记在集合里 */
const expandedGroups = ref(new Set<string>());
watch([typeFilter, keyword], () => (expandedGroups.value = new Set()));
function groupOpen(group: VersionGroup) {
    if (keyword.value) return true;
    if (group.versions.some((v) => v.id === latestRelease.value?.id)) return true;
    return expandedGroups.value.has(group.key);
}
function toggleGroup(group: VersionGroup) {
    const next = new Set(expandedGroups.value);
    groupOpen(group) ? next.delete(group.key) : next.add(group.key);
    expandedGroups.value = next;
}

const isInstalled = (v: RemoteVersion) => store.installed.some((i) => i.mcVersion === v.id);

// ---------------- 安装模态框 ----------------
const loaderOptions: Array<{ value: '' | LoaderName; label: string }> = [
    { value: '', label: '不安装' },
    { value: 'forge', label: 'Forge' },
    { value: 'fabric', label: 'Fabric' },
    { value: 'quilt', label: 'Quilt' },
    { value: 'neoforge', label: 'NeoForge' }
];

const modal = reactive({
    open: false,
    version: null as RemoteVersion | null,
    loader: '' as '' | LoaderName,
    loaderVersions: [] as string[],
    loaderVersion: '',
    loadingLoaders: false,
    loadLoadersError: '',
    // Fabric API 联动
    apiOn: true,
    apiVersions: [] as FabricApiVersion[],
    apiVersion: '',
    loadingApi: false,
    apiError: '',
    recordingMod: undefined as InstallOptions['recordingMod'],
    favoriteMods: undefined as InstallOptions['favoriteMods'],
    favoriteInstallIntent: undefined as InstallOptions['favoriteInstallIntent'],
    instanceName: '',
    instanceEdited: false,
    targetFolder: ''
});

/** 默认实例名（加载器类型+版本自动生成；纯净版固定为 MC 版本号） */
const defaultInstanceName = computed(() => {
    const mc = modal.version?.id ?? '';
    if (!modal.loader) return mc;
    if (!modal.loaderVersion) return `${mc}-${modal.loader}`;
    if (modal.loader === 'forge') return `${mc}-forge-${modal.loaderVersion}`;
    if (modal.loader === 'neoforge') return `neoforge-${modal.loaderVersion || '?'}`;
    return `${modal.loader}-loader-${modal.loaderVersion || '?'}-${mc}`;
});

/** 实例名冲突/非法校验（返回错误文案，合法为 ''；与主进程 validateInstanceName 同规则） */
const instanceError = computed(() => {
    const n = (modal.instanceEdited ? modal.instanceName : defaultInstanceName.value).trim();
    if (!n) return '实例名不能为空';
    if (n.length > 64) return '实例名过长（最多 64 字符）';
    if (/[\\/:*?"<>|]/.test(n)) return '实例名不能包含 \\ / : * ? " < > | 字符';
    if (/^[.\s]|[.\s]$/.test(n)) return '实例名不能以空格或点开头/结尾';
    if (allInstalled.value.some((v) => v.id === n && v.folder === modal.targetFolder))
        return `实例「${n}」已存在，请改名后安装`;
    return '';
});

/** 实际生效的实例名（纯净版默认 MC 版本号，加载器实例按规则生成，均可自定义） */
const effectiveInstanceName = computed(() =>
    modal.instanceEdited ? modal.instanceName.trim() : defaultInstanceName.value
);

function openInstall(v: RemoteVersion) {
    modal.open = true;
    modal.version = v;
    modal.loader = '';
    modal.loaderVersions = [];
    modal.loaderVersion = '';
    modal.loadingLoaders = false;
    modal.loadLoadersError = '';
    modal.apiOn = true;
    modal.apiVersions = [];
    modal.apiVersion = '';
    modal.loadingApi = false;
    modal.apiError = '';
    modal.recordingMod = undefined;
    modal.favoriteMods = undefined;
    modal.favoriteInstallIntent = undefined;
    favoritesReady.value = true;
    modal.instanceName = '';
    modal.instanceEdited = false;
    modal.targetFolder = installFolder.value;
}

const apiRetry = ref(0);
watch(
    () => [modal.open, modal.loader, modal.version?.id, apiRetry.value] as const,
    async ([open, loader, mcVersion], _previous, onCleanup) => {
        let stale = false;
        onCleanup(() => {
            stale = true;
        });
        modal.loaderVersions = [];
        modal.loaderVersion = '';
        modal.loadLoadersError = '';
        modal.apiVersions = [];
        modal.apiVersion = '';
        modal.apiError = '';
        modal.loadingLoaders = false;
        modal.loadingApi = false;
        if (!open || !loader || !mcVersion) return;
        modal.loadingLoaders = true;
        modal.loadingApi = loader === 'fabric';
        try {
            const list = await listLoaders(loader, mcVersion);
            if (stale) return;
            modal.loaderVersions = list;
            modal.loaderVersion = list[0] ?? '';
            if (!list.length) modal.loadLoadersError = '该版本暂无可用的加载器版本';
        } catch (e) {
            if (stale) return;
            modal.loadLoadersError = '获取加载器版本失败：' + errText(e);
        } finally {
            if (!stale) modal.loadingLoaders = false;
        }
        // 选择 Fabric 时联动拉取 Fabric API 版本列表
        if (loader === 'fabric' && !stale) {
            try {
                const list = await listFabricApi(mcVersion);
                if (stale) return;
                modal.apiVersions = list;
                modal.apiVersion = list[0]?.version ?? '';
                if (!list.length) modal.apiError = '该版本暂无适配的 Fabric API';
            } catch (e) {
                if (stale) return;
                modal.apiError = '获取 Fabric API 列表失败：' + errText(e);
            } finally {
                if (!stale) modal.loadingApi = false;
            }
        }
    }
);

const canConfirm = computed(
    () =>
        !!modal.version &&
        !modal.loadingLoaders &&
        (modal.loader === '' || !!modal.loaderVersion) &&
        (modal.loader !== 'fabric' ||
            !modal.apiOn ||
            (!modal.loadingApi && !modal.apiError && !!modal.apiVersion)) &&
        favoritesReady.value &&
        (!modal.recordingMod || (!!modal.loader && !!modal.recordingMod.fileId)) &&
        !instanceError.value
);

async function confirmInstall() {
    const v = modal.version;
    if (!v || !canConfirm.value || store.installing.has(v.id)) return;
    const opts: InstallOptions = modal.loader
        ? {
              loader: modal.loader,
              recordingMod: modal.recordingMod,
              favoriteMods: modal.favoriteMods,
              favoriteInstallIntent: modal.favoriteInstallIntent,
              loaderVersion: modal.loaderVersion || undefined,
              fabricApi:
                  modal.loader === 'fabric' && modal.apiOn && modal.apiVersion
                      ? modal.apiVersion
                      : undefined,
              instanceName: effectiveInstanceName.value || undefined
          }
        : {
              instanceName: effectiveInstanceName.value || undefined,
              favoriteMods: modal.favoriteMods,
              favoriteInstallIntent: modal.favoriteInstallIntent
          };
    modal.open = false;
    // 主进程后台异步下载，invoke 仅表示任务已受理；
    // 完成/失败由 App.vue 订阅的 installDone 事件统一提示并刷新已安装列表
    const targetFolder = modal.targetFolder;
    failedInstallTargets.set(v.id, { id: v.id, folder: targetFolder });
    store.installing.add(v.id);
    toast(`开始下载版本 ${v.id}，请稍候…`, 'info');
    try {
        await installVersion(v.id, opts, targetFolder);
    } catch (e) {
        store.installing.delete(v.id);
        toast('安装失败：' + errText(e), 'error');
    }
}

// ---------------- 已安装区 ----------------
const removeModal = reactive({
    open: false,
    target: null as InstalledVersion | null,
    busy: false
});

async function onConfirmRemove() {
    const v = removeModal.target;
    if (!v || removeModal.busy) return;
    removeModal.busy = true;
    try {
        await removeVersion(v.id, v.folder);
        await refreshInstalled();
        removeModal.open = false;
        toast(`已删除 ${v.id}`, 'success');
    } catch (e) {
        toast('删除失败：' + errText(e), 'error');
    } finally {
        removeModal.busy = false;
    }
}

/** 清理安装失败的残留目录 */
async function onCleanup(id: string, folder: string) {
    try {
        await cleanupPartialInstall(id, folder);
        await refreshInstalled();
        toast('残留已清理', 'success');
    } catch (e) {
        toast('清理失败：' + errText(e), 'error');
    }
}

/** 打开该版本的版本文件夹（versions/<id>） */
async function openVersionFolder(v: InstalledVersion) {
    try {
        await openDir('versions/' + v.id, v.folder);
    } catch (e) {
        toast('打开文件夹失败：' + errText(e), 'error');
    }
}

/** 版本列表条目的主操作：统一经过 Minecraft2Shell 启动前检查与按版本确认。 */
async function launchVersion(v: InstalledVersion) {
    const folder = v.folder ?? store.settings?.activeFolder ?? store.settings?.gameDir;
    if (instanceLaunchBusy(store.launchStates, v.id, folder)) return;
    await launchWithMinecraft2ShellCheck({ id: v.id, folder }, async () => {
        await selectInstance(v.id, folder);
        applyLaunchState({ status: 'launching', text: '正在准备启动…', versionId: v.id, folder });
        try {
            await launchGame(v.id, undefined, folder);
        } catch (e) {
            applyLaunchState({ status: 'error', text: errText(e), versionId: v.id, folder });
            throw e;
        }
    });
}

// ---------------- 版本隔离开关 ----------------
const isoBusy = ref<string | null>(null);
const isolationModal = reactive<{
    open: boolean;
    target: InstalledVersion | null;
    plan: IsolationMigrationPlan | null;
    busy: boolean;
    error: string;
}>({ open: false, target: null, plan: null, busy: false, error: '' });

function fmtBytes(bytes: number): string {
    if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
    return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
}

function closeIsolationModal() {
    if (isolationModal.busy) return;
    isoBusy.value = null;
    isolationModal.open = false;
    isolationModal.target = null;
    isolationModal.plan = null;
    isolationModal.error = '';
}

// ---------------- 管理快捷菜单（AppMenu：只放情境补充动作，重复入口已收敛进实例中心） ----------------
const manageMenu = reactive({
    id: '',
    folder: '',
    anchor: null as HTMLElement | null
});
const menuVersion = computed(() =>
    allInstalled.value.find((v) => v.id === manageMenu.id && v.folder === manageMenu.folder)
);
const loaderLabel = (v: InstalledVersion) =>
    v.loader
        ? `${({ fabric: 'Fabric', forge: 'Forge', neoforge: 'NeoForge', quilt: 'Quilt' } as Record<string, string>)[v.loader] || v.loader} ${v.loaderVersion || ''}`.trim()
        : '原版';

function openManageMenu(e: MouseEvent, id: string, folder: string) {
    if (manageMenu.id === id && manageMenu.folder === folder) {
        manageMenu.id = '';
        return;
    }
    manageMenu.anchor = e.currentTarget as HTMLElement;
    manageMenu.id = id;
    manageMenu.folder = folder;
}
function closeManageMenu() {
    manageMenu.id = '';
    manageMenu.folder = '';
    manageMenu.anchor = null;
}

/** ⋯ 菜单条目：打开文件夹 + 个性化（卡图/分类）+ 危险区（清理残留/删除）。
 *  重命名与更换图标已有行内直达入口；设置详情、资源跳转、Java/窗口/隔离只留实例中心入口。 */
const manageMenuItems = computed<AppMenuItem[]>(() => {
    const v = menuVersion.value;
    if (!v) return [];
    const items: AppMenuItem[] = [
        { id: 'folder', label: '打开实例文件夹', group: '' },
        { id: 'thumbnail', label: '启动卡图片', group: '个性化' },
        { id: 'category', label: '所属分类…', group: '个性化' }
    ];
    if (v.failed)
        items.push({ id: 'cleanup', label: '清理安装残留', group: '危险区', danger: true });
    items.push({ id: 'remove', label: '删除实例', group: '危险区', danger: true });
    return items;
});

function onManageMenuSelect(id: string) {
    const v = menuVersion.value;
    if (!v) return;
    if (id === 'folder') {
        openVersionFolder(v);
        closeManageMenu();
    } else if (id === 'thumbnail') {
        openThumbnailPicker(v.id, v.folder);
        closeManageMenu();
    } else if (id === 'category') {
        categoryModal.target = v;
        categoryModal.select = categoryOf(v);
        categoryModal.error = '';
        categoryModal.open = true;
        closeManageMenu();
    } else if (id === 'cleanup') {
        onCleanup(v.id, v.folder);
        closeManageMenu();
    } else if (id === 'remove') {
        removeModal.target = v;
        removeModal.open = true;
        closeManageMenu();
    }
}

// ---------------- 所属分类（⋯菜单从内联 select 收敛为弹窗：菜单保持纯动作列表） ----------------
const categoryModal = reactive({
    open: false,
    target: null as InstalledVersion | null,
    select: '',
    busy: false,
    error: ''
});
const categoryModalOptions = computed(() => [
    { value: '', label: '未分类' },
    ...categories.value.map((c) => ({ value: c.id, label: c.name }))
]);
async function saveCategoryModal() {
    const v = categoryModal.target;
    if (!v || categoryModal.busy) return;
    categoryModal.busy = true;
    categoryModal.error = '';
    const ok = await onCategoryAction({
        type: 'assign',
        target: { id: v.id, folder: v.folder },
        categoryId: categoryModal.select
    });
    categoryModal.busy = false;
    if (ok) categoryModal.open = false;
    else categoryModal.error = categoryError.value || '保存分类失败，请重试';
}

/** 下载源切换（镜像 ⇄ 官方），持久化并刷新版本清单 */
async function onToggleMirror() {
    const next = store.settings?.mirror === 'bmclapi' ? 'official' : 'bmclapi';
    try {
        await saveSettings({ mirror: next });
        store.settings = await getSettings();
        toast(next === 'bmclapi' ? '已切换为 BMCLAPI 镜像源' : '已切换为官方源', 'success');
        void load(true);
    } catch (e) {
        toast('切换下载源失败：' + errText(e), 'error');
    }
}

/** 重试安装失败的版本 */
interface FailedInstallTarget {
    id: string;
    folder: string;
}
const failedInstallTargets = new Map<string, FailedInstallTarget>();
let stopInstallDone: (() => void) | undefined;

function resolveFailedInstallTarget(versionId: string, folder?: string): FailedInstallTarget {
    const recorded = failedInstallTargets.get(versionId);
    const targetFolder =
        folder ||
        recorded?.folder ||
        allInstalled.value.find((v) => v.id === versionId)?.folder ||
        store.installed.find((v) => v.id === versionId)?.folder ||
        activeFolder.value;
    const target = { id: versionId, folder: targetFolder };
    failedInstallTargets.set(versionId, target);
    return target;
}

function onRetry(versionId: string, folder?: string) {
    const target = resolveFailedInstallTarget(versionId, folder);
    store.failedInstalls.delete(target.id);
    store.installing.add(target.id);
    toast(`重新开始下载版本 ${target.id}…`, 'info');
    void installVersion(target.id, {}, target.folder).catch((e) => {
        store.installing.delete(target.id);
        toast('安装失败：' + errText(e), 'error');
    });
}

/** 失败入口保留原始安装目录，切换当前文件夹后仍重试到原目标。 */
const failedInstallEntries = computed(() =>
    [...store.failedInstalls]
        .filter((id) => !store.installing.has(id))
        .map((id) => resolveFailedInstallTarget(id))
);

/** 安装中的版本（进度条显示在已安装页顶部） */
const installingVersions = computed(() => [...store.installing]);

/** 文件夹显示名：优先用文件夹登记时的命名，未登记回退路径末级目录名 */
const folderShortName = (p: string): string => {
    const norm = (v: string) => v.replace(/\\/g, '/').replace(/\/$/, '').toLowerCase();
    const hit = store.settings?.folders.find((f) => norm(f.path) === norm(p));
    if (hit?.name?.trim()) return hit.name.trim();
    const parts = p.replace(/[\\/]+$/, '').split(/[\\/]/);
    return parts[parts.length - 1] || p;
};

/** 收藏置顶 + 组内最近游玩倒序 */
const scopedInstalled = computed(() =>
    allInstalled.value
        .filter(
            (v) =>
                !installedFolder.value ||
                folderKey(v.folder) ===
                    folderKey(
                        installedFolder.value === '@current'
                            ? activeFolder.value
                            : installedFolder.value
                    )
        )
        .filter((v) =>
            `${displayVersionName(v)} ${v.mcVersion || ''} ${v.loader || ''} ${folderShortName(v.folder)}`
                .toLowerCase()
                .includes(installedSearch.value.trim().toLowerCase())
        )
);
const sortedInstalled = computed(() =>
    sortWithFavorite(
        scopedInstalled.value.filter((v) =>
            versionMatchesCategory(
                installedCategory.value,
                categoryOf(v),
                isFavorite(v.id, v.folder)
            )
        )
    )
);
const categoryFilters = computed(() => [
    { id: VERSION_CATEGORY_ALL, name: '全部', count: scopedInstalled.value.length },
    {
        id: VERSION_CATEGORY_FAVORITES,
        name: '收藏',
        count: scopedInstalled.value.filter((v) => isFavorite(v.id, v.folder)).length
    },
    {
        id: VERSION_CATEGORY_UNCLASSIFIED,
        name: '未分类',
        count: scopedInstalled.value.filter((v) => !categoryOf(v)).length
    },
    ...categories.value.map((c) => ({
        ...c,
        count: scopedInstalled.value.filter((v) => categoryOf(v) === c.id).length
    }))
]);
/** 已收藏分组（不含残缺/失败版本） */
const favoriteInstalled = computed(() =>
    store.installed.filter((v) => isFavorite(v.id, v.folder) && !v.incomplete && !v.failed)
);

// ---------------- 实例重命名 ----------------
const renameModal = reactive({ open: false, id: '', folder: '', name: '', error: '', busy: false });

// ---------------- 实例图标 ----------------
const iconModal = reactive({ open: false, id: '', folder: '', current: '' });

function openIconPicker(id: string, folder = manageMenu.folder) {
    iconModal.folder = folder;
    iconModal.id = id;
    iconModal.current =
        allInstalled.value.find((v) => v.id === id && v.folder === folder)?.icon ?? '';
    iconModal.open = true;
    manageMenu.id = '';
}

// ---------------- 首页启动卡缩略图 ----------------
const thumbnailModal = reactive({
    open: false,
    id: '',
    folder: '',
    current: '',
    fit: 'crop' as ImageFit
});

function openThumbnailPicker(id: string, folder = manageMenu.folder) {
    const version = allInstalled.value.find((item) => item.id === id && item.folder === folder);
    thumbnailModal.folder = folder;
    thumbnailModal.id = id;
    thumbnailModal.current = version?.thumbnail ?? '';
    thumbnailModal.fit = version?.thumbnailFit ?? 'crop';
    thumbnailModal.open = true;
    manageMenu.id = '';
}

// ---------------- 指定 Java ----------------
const javaModal = reactive({
    open: false,
    id: '',
    folder: '',
    value: '',
    list: [] as Awaited<ReturnType<typeof listJava>>,
    busy: false
});

async function openJavaModal() {
    javaModal.folder = manageMenu.folder;
    javaModal.id = manageMenu.id;
    manageMenu.id = '';
    javaModal.busy = true;
    javaModal.open = true;
    try {
        javaModal.list = await listJava();
        const cur = allInstalled.value.find(
            (v) => v.id === javaModal.id && v.folder === javaModal.folder
        );
        javaModal.value = cur?.javaPath ?? '';
    } catch (e) {
        toast('读取 Java 列表失败：' + errText(e), 'error');
    } finally {
        javaModal.busy = false;
    }
}

/** 原生 select 收编 SelectMenu（UI_SYSTEM.md §5）：选项文案沿用原 option 标签 */
const javaOptions = computed(() => [
    { value: '', label: '自动匹配（按版本需求选择，推荐）' },
    ...javaModal.list.map((j) => ({
        value: j.path,
        label: `Java ${j.major}（${j.source === 'manual' ? '手动' : '自动'}）· ${j.path}`
    }))
]);

async function onConfirmJava() {
    try {
        await setVersionJava(javaModal.id, javaModal.value, false, javaModal.folder);
        await refreshInstalled();
        javaModal.open = false;
        toast(javaModal.value ? '已为该版本指定 Java' : '已恢复自动匹配 Java', 'success');
    } catch (e) {
        toast('设置失败：' + errText(e), 'error');
    }
}

// ---------------- 实例窗口设置 ----------------
const resolutionModal = reactive({
    open: false,
    id: '',
    folder: '',
    mode: 'inherit' as 'inherit' | GameWindowMode,
    width: 854,
    height: 480,
    error: '',
    busy: false
});
/** SelectMenu 选项；mode 是窄联合类型，经 setter 收敛后再写回 */
const resolutionModeOptions = [
    { value: 'inherit', label: '跟随全局' },
    { value: 'windowed', label: '窗口化' },
    { value: 'maximized', label: '最大化' },
    { value: 'fullscreen', label: '全屏' }
];
function setResolutionMode(value: string) {
    resolutionModal.mode = value as 'inherit' | GameWindowMode;
}

function openResolutionModal() {
    resolutionModal.folder = manageMenu.folder;
    resolutionModal.id = manageMenu.id;
    manageMenu.id = '';
    const current = allInstalled.value.find(
        (version) => version.id === resolutionModal.id && version.folder === resolutionModal.folder
    );
    const fallback = store.settings?.resolution;
    resolutionModal.mode = current?.resolution?.mode ?? 'inherit';
    resolutionModal.width = current?.resolution?.width ?? fallback?.width ?? 854;
    resolutionModal.height = current?.resolution?.height ?? fallback?.height ?? 480;
    resolutionModal.error = '';
    resolutionModal.open = true;
}

async function onConfirmResolution() {
    if (resolutionModal.busy) return;
    resolutionModal.error = '';
    let override: GameResolution | null = null;
    if (resolutionModal.mode !== 'inherit') {
        const width = Number(resolutionModal.width);
        const height = Number(resolutionModal.height);
        if (!Number.isInteger(width) || width < 854 || width > 7680) {
            resolutionModal.error = '窗口宽度必须是 854–7680 之间的整数';
            return;
        }
        if (!Number.isInteger(height) || height < 480 || height > 4320) {
            resolutionModal.error = '窗口高度必须是 480–4320 之间的整数';
            return;
        }
        override = {
            width,
            height,
            mode: resolutionModal.mode,
            fullscreen: resolutionModal.mode === 'fullscreen'
        };
    }
    resolutionModal.busy = true;
    try {
        await setVersionResolution(resolutionModal.id, override, resolutionModal.folder);
        await refreshInstalled();
        resolutionModal.open = false;
        toast(override ? '已保存实例窗口设置' : '该实例已改为跟随全局窗口设置', 'success');
    } catch (error) {
        resolutionModal.error = errText(error);
    } finally {
        resolutionModal.busy = false;
    }
}

/** 点击版本名直接进入改名 */
function openRenameFor(id: string, folder = manageMenu.folder) {
    renameModal.folder = folder;
    renameModal.id = id;
    renameModal.name = id;
    renameModal.error = '';
    renameModal.open = true;
}

async function onConfirmRename() {
    if (renameModal.busy) return;
    renameModal.busy = true;
    renameModal.error = '';
    const oldId = renameModal.id;
    const newId = renameModal.name.trim();
    try {
        await renameVersion(oldId, newId, renameModal.folder);
        store.settings = await getSettings();
        // 引用同步（渲染端）：最近游玩记录以版本 id 为键（收藏/服务器绑定由主进程同步）
        renameLastPlayed(oldId, newId);
        await refreshInstalled();
        renameModal.open = false;
        toast('实例已重命名', 'success');
    } catch (e) {
        renameModal.error = errText(e);
    } finally {
        renameModal.busy = false;
    }
}

async function onToggleIsolation(v: InstalledVersion, event: Event) {
    // 原生 checkbox 会先自行翻转；状态只有在主进程事务成功后才允许改变。
    const input = event.currentTarget as HTMLInputElement;
    input.checked = !!v.isolated;
    if (isoBusy.value) return;
    isoBusy.value = v.id;
    const next = !v.isolated;
    try {
        if (next) {
            const plan = await getIsolationPlan(v.id, v.folder);
            if (plan.items.length > 0) {
                isolationModal.target = v;
                isolationModal.plan = plan;
                isolationModal.error = '';
                isolationModal.open = true;
                return;
            }
        }
        await setVersionIsolation(v.id, next, v.folder);
        await refreshInstalled();
        toast(
            next
                ? `已为「${v.id}」开启版本隔离`
                : `已关闭「${v.id}」的版本隔离；独立目录中的原数据已保留`,
            'success'
        );
    } catch (e) {
        toast('切换隔离失败：' + errText(e), 'error');
    } finally {
        if (!isolationModal.open) isoBusy.value = null;
    }
}

async function confirmIsolation() {
    const target = isolationModal.target;
    if (!target || isolationModal.busy) return;
    isolationModal.busy = true;
    isolationModal.error = '';
    try {
        await setVersionIsolation(target.id, true, target.folder);
        await refreshInstalled();
        isolationModal.open = false;
        toast(`已为「${target.id}」开启版本隔离，共享数据已安全复制`, 'success');
    } catch (error) {
        isolationModal.error = errText(error);
    } finally {
        isolationModal.busy = false;
        isoBusy.value = null;
        if (!isolationModal.open) {
            isolationModal.target = null;
            isolationModal.plan = null;
        }
    }
}
</script>

<template>
    <div class="page page--wide" :data-design-page="tab">
        <!-- 标题：右侧放「导入实例」，对齐 ProjectionsView 的 recording-heading 惯例 -->
        <header class="page-head game-heading" data-ui="games:heading">
            <div>
                <h1 class="page-title">游戏版本</h1>
                <p class="page-sub">浏览、安装与管理 Minecraft 版本</p>
            </div>
            <button
                class="btn btn-gold"
                data-ui="games:import-instances"
                title="从 PCL2 / HMCL / Prism 导入已有实例"
                @click="launcherImportOpen = true"
            >
                导入实例
            </button>
        </header>

        <!-- 页级 tab 收编为共享 TabPills（UI_SYSTEM.md §5）：每颗独立边框药丸，滑动指示块一并移除 -->
        <TabPills
            :items="gameTabItems"
            :model-value="tab"
            aria-label="游戏版本视图"
            @update:model-value="setGameTab"
        />

        <!-- 下载位置：下载页展开完整管理卡；已安装页仅保留单行范围摘要。 -->
        <section
            v-if="tab === 'download'"
            class="card folder-manager"
            data-ui="games:folders"
            @contextmenu.prevent="showFolderContextMenu(activeFolder)"
        >
            <div class="folder-manager-main">
                <div class="folder-select-wrap">
                    <span class="folder-caption">默认下载位置</span>
                    <SelectMenu
                        class="folder-select"
                        :model-value="installFolder"
                        :options="
                            folders.map((f) => ({
                                value: f.path,
                                label: f.name + (f.isDefault ? '（默认）' : '')
                            }))
                        "
                        :disabled="folderBusy || !folders.length"
                        @change="chooseFolderPath"
                    />
                    <span
                        class="muted folder-current-path"
                        data-ui="download-location:game-path"
                        :title="installFolder"
                        >{{ installFolder }}</span
                    >
                </div>
                <button
                    class="btn btn-ghost btn-sm folder-tools-trigger"
                    :aria-expanded="folderToolsOpen"
                    @click="folderToolsOpen = !folderToolsOpen"
                >
                    管理文件夹 <span class="muted">{{ folders.length }}</span>
                </button>
            </div>
            <div
                v-if="folderToolsOpen"
                class="folder-manager-actions"
                @keydown.esc="folderToolsOpen = false"
            >
                <p class="muted folder-managed-path" :title="activeFolder">
                    正在管理：{{ currentFolder?.name || '游戏文件夹' }} · {{ activeFolder }}
                </p>
                <button class="btn btn-ghost btn-sm" :disabled="folderBusy" @click="addGameFolder">
                    更改到其他下载位置
                </button>
                <button
                    class="btn btn-ghost btn-sm"
                    :disabled="folderBusy"
                    @click="refreshFolderScan()"
                >
                    <span v-if="folderBusy" class="spin"></span>
                    {{ folderBusy ? '扫描中' : '刷新' }}
                </button>
                <button
                    class="btn btn-ghost btn-sm"
                    :disabled="!activeFolder"
                    @click="revealCurrentFolder"
                >
                    打开
                </button>
                <button
                    class="btn btn-ghost btn-sm"
                    :disabled="!currentFolder"
                    @click="openFolderRename"
                >
                    重命名
                </button>
                <button
                    v-if="currentFolder && !currentFolder.isDefault"
                    class="btn btn-ghost btn-sm"
                    :disabled="folderBusy"
                    @click="markCurrentDefault"
                >
                    将当前管理文件夹设为默认下载位置
                </button>
                <button
                    class="btn btn-danger btn-sm"
                    :disabled="folderBusy || folders.length <= 1"
                    title="只解除 WUHUICL 登记，不删除磁盘文件"
                    @click="folderRemove.open = true"
                >
                    解除绑定
                </button>
            </div>
            <div v-if="folderMissing && currentFolder" class="folder-missing-card" role="alert">
                <div class="folder-missing-text">
                    <strong>检测不到该文件夹</strong>
                    <span class="muted"
                        >「{{ currentFolder.name }}」（{{
                            currentFolder.path
                        }}）可能已被删除或重命名，暂时无法识别其中的版本。</span
                    >
                </div>
                <div class="folder-missing-actions">
                    <button
                        class="btn btn-danger btn-sm"
                        :disabled="folderRemove.busy"
                        @click="removeMissingFolder"
                    >
                        在启动器内移除该绑定
                    </button>
                    <button class="btn btn-ghost btn-sm" @click="folderMissingDismissed = true">
                        稍后处理
                    </button>
                </div>
            </div>
            <p class="muted folder-location-hint">
                新版本、整合包和共享资源使用默认下载位置；已有游戏保留原目录。<button
                    class="btn btn-ghost btn-sm"
                    @click="
                        store.settingsSection = 'installation';
                        store.currentView = 'settings';
                    "
                >
                    下载位置设置
                </button>
            </p>
            <p v-if="folderScan?.errors.length" class="folder-scan-error" role="status">
                {{ folderScan.errors[0] }}
            </p>
        </section>
        <section
            v-else
            class="card folder-manager folder-manager-summary"
            data-ui="games:folders"
            @contextmenu.prevent="showFolderContextMenu(activeFolder)"
        >
            <div class="folder-summary-line">
                <UiGlyph class="folder-summary-icon" name="folder" :size="15" />
                <span class="folder-summary-label">默认下载位置</span>
                <span
                    class="folder-summary-path"
                    data-ui="download-location:game-path"
                    :title="installFolder || '未设置'"
                    >{{ installFolder || '未设置' }}</span
                >
                <span class="muted folder-summary-note">已有游戏保留原目录</span>
                <button class="btn btn-ghost btn-sm" @click="setGameTab('download')">管理</button>
            </div>
        </section>

        <!-- 控制行：Tab + 搜索/筛选/刷新/下载源（同一行横向排布，窄窗口自动换行） -->
        <div v-if="tab === 'download'" class="game-controls">
            <div v-if="tab === 'download'" class="toolbar">
                <div class="tool-search">
                    <svg
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                    >
                        <circle cx="11" cy="11" r="7" />
                        <path d="m21 21-4.3-4.3" />
                    </svg>
                    <input v-model="localKeyword" placeholder="搜索版本号…" />
                </div>

                <div class="filter-capsules">
                    <button
                        v-for="f in typeFilters"
                        :key="f.value"
                        class="capsule"
                        :class="{ active: typeFilter === f.value }"
                        @click="typeFilter = f.value"
                    >
                        {{ f.label }}
                    </button>
                </div>

                <!-- K 同位槽位：镜像源切换归入筛选区，刷新保持行尾唯一控制 -->
                <button
                    class="tag mirror-toggle"
                    :class="store.settings?.mirror === 'bmclapi' ? 'tag-cyan' : ''"
                    :title="
                        store.settings?.mirror === 'bmclapi'
                            ? '当前：BMCLAPI 镜像源，点击切换为官方源'
                            : '当前：官方源，点击切换为 BMCLAPI 镜像源'
                    "
                    @click="onToggleMirror"
                >
                    {{ store.settings?.mirror === 'bmclapi' ? 'BMCLAPI 镜像' : '官方源' }}
                </button>

                <button class="btn btn-ghost tool-refresh" :disabled="loading" @click="load(true)">
                    <span v-if="loading" class="spin"></span>
                    <!-- 手绘刷新 SVG 收编 UiGlyph（inventory H） -->
                    <UiGlyph v-else name="refresh" :size="14" />
                    {{ loading ? '刷新中' : '刷新' }}
                </button>
            </div>
        </div>

        <div
            v-if="tab === 'download'"
            class="catalog-status muted"
            role="status"
            data-ui="game.catalog-status"
        >
            <span v-if="staleCatalog || loadError">{{
                loadError || '官方清单暂不可用，显示镜像或缓存；将自动重试'
            }}</span>
            <span v-else>{{ loading ? '正在核对最新版本…' : '自动检查已开启' }}</span>
            <span
                >发布时间为本地时间<span v-if="checkedAt">
                    · 最近检查 {{ formatDate(new Date(checkedAt).toISOString()) }}</span
                ></span
            >
        </div>
        <div
            v-if="tab === 'download' && latestRelease && !keyword"
            class="card latest-release"
            data-ui="game.latest-release"
        >
            <div>
                <UiGlyph class="version-icon latest-icon" name="vanilla" :size="32" />
                <span class="tag tag-gold">最新正式版</span><strong>{{ latestRelease.id }}</strong>
                <time :datetime="latestRelease.releaseTime"
                    >发布于 {{ formatDate(latestRelease.releaseTime) }}</time
                >
            </div>
            <button
                class="btn btn-gold"
                :disabled="store.installing.has(latestRelease.id)"
                @click="openInstall(latestRelease)"
            >
                {{
                    store.installing.has(latestRelease.id)
                        ? '下载中'
                        : isInstalled(latestRelease)
                          ? '再次安装'
                          : '安装'
                }}
            </button>
        </div>
        <!-- 版本列表 -->
        <div v-if="tab === 'download'" class="card list-card">
            <ContentSkeleton
                v-if="loading && !manifest.length"
                variant="groups"
                :rows="12"
                label="正在获取版本列表…"
            />
            <EmptyState
                v-else-if="loadError && !manifest.length"
                compact
                icon="warning"
                title="版本列表加载失败"
                :description="loadError"
            >
                <template #action>
                    <button class="btn btn-ghost btn-sm" @click="load(true)">重试</button>
                </template>
            </EmptyState>
            <EmptyState
                v-else-if="!filtered.length"
                compact
                :title="keyword || typeFilter !== 'all' ? '没有匹配的版本' : '版本列表为空'"
                :description="
                    keyword || typeFilter !== 'all'
                        ? '换个关键词，或切换类型筛选后再试'
                        : undefined
                "
            />
            <div v-else class="version-list">
                <details
                    v-for="group in groups"
                    :key="group.key"
                    class="collapse version-group"
                    :open="groupOpen(group)"
                    @toggle="
                        ($event.currentTarget as HTMLDetailsElement).open !== groupOpen(group) &&
                            toggleGroup(group)
                    "
                >
                    <summary class="collapse-head version-group-head">
                        <span class="version-group-title">
                            <UiGlyph
                                class="version-group-icon"
                                :name="versionGroupGlyph(group.key)"
                                :size="22"
                            />
                            <strong>{{ group.label }}</strong>
                            <small class="muted">{{ group.versions.length }} 个版本</small>
                            <span v-if="group.installed" class="tag tag-success"
                                >已安装 {{ group.installed }}</span
                            >
                        </span>
                        <span class="collapse-arrow" aria-hidden="true"></span>
                    </summary>
                    <div class="collapse-body version-group-body">
                        <div v-for="v in group.versions" :key="v.id" class="version-row">
                            <div class="version-info">
                                <UiGlyph
                                    class="version-icon"
                                    :name="versionGlyph(v.type)"
                                    :size="26"
                                    :title="typeText[v.type]"
                                />
                                <span class="version-id">{{ v.id }}</span>
                                <span class="tag" :class="typeTagClass(v.type)">{{
                                    typeText[v.type]
                                }}</span>
                                <time
                                    class="muted version-date"
                                    :datetime="v.releaseTime"
                                    title="本地发布时间"
                                    >{{ formatDate(v.releaseTime) }}</time
                                >
                            </div>
                            <div class="version-actions">
                                <div
                                    v-if="store.installing.has(v.id) && versionProgress(v.id)"
                                    class="row-progress"
                                >
                                    <div class="row-bar">
                                        <div
                                            class="row-bar-fill"
                                            :style="{
                                                width:
                                                    Math.round(
                                                        progressMono(versionProgress(v.id)) * 100
                                                    ) + '%'
                                            }"
                                        ></div>
                                    </div>
                                    <span class="muted row-progress-text">
                                        {{ Math.round(progressMono(versionProgress(v.id)) * 100) }}%
                                        {{
                                            versionProgress(v.id).speed
                                                ? '· ' + formatSpeed(versionProgress(v.id).speed)
                                                : ''
                                        }}
                                        {{ progressEta(v.id) ? '· ' + progressEta(v.id) : '' }}
                                        {{
                                            versionProgress(v.id).source
                                                ? '· ' + versionProgress(v.id).source
                                                : ''
                                        }}
                                    </span>
                                </div>
                                <span v-if="isInstalled(v)" class="tag tag-success">已安装</span>
                                <button
                                    class="btn btn-sm btn-ghost"
                                    :disabled="store.installing.has(v.id)"
                                    @click="openInstall(v)"
                                >
                                    {{
                                        store.installing.has(v.id)
                                            ? '下载中'
                                            : isInstalled(v)
                                              ? '再次安装'
                                              : '安装'
                                    }}
                                </button>
                            </div>
                        </div>
                    </div>
                </details>
            </div>
        </div>
        <!-- 已安装区 -->
        <div v-else class="card installed-card">
            <!-- 安装中（进度显示） -->
            <div v-if="installingVersions.length" class="installing-block">
                <div
                    v-for="id in installingVersions"
                    :key="id"
                    class="installed-row installing-row"
                >
                    <div class="inst-names">
                        <span class="version-id">{{ id }}</span>
                        <span class="muted">正在下载安装…</span>
                    </div>
                    <div v-if="versionProgress(id)" class="row-progress">
                        <div class="row-bar">
                            <div
                                class="row-bar-fill"
                                :style="{
                                    width: Math.round(progressMono(versionProgress(id)) * 100) + '%'
                                }"
                            ></div>
                        </div>
                        <span class="muted row-progress-text">
                            {{ Math.round(progressMono(versionProgress(id)) * 100) }}%
                            {{
                                versionProgress(id).speed
                                    ? '· ' + formatSpeed(versionProgress(id).speed)
                                    : ''
                            }}
                        </span>
                    </div>
                </div>
            </div>

            <!-- 安装失败（重试入口） -->
            <div
                v-for="entry in failedInstallEntries"
                :key="'fail-' + entry.id"
                class="installed-row failed-row"
            >
                <div class="inst-names">
                    <span class="version-id">{{ entry.id }}</span>
                    <span class="muted">上次安装失败</span>
                </div>
                <button
                    class="btn btn-ghost btn-sm installed-folder row-actions"
                    @click="onRetry(entry.id, entry.folder)"
                >
                    重试
                </button>
            </div>

            <div class="installed-scope" data-ui="games:installed-scope">
                <span class="muted">显示范围</span>
                <SelectMenu
                    v-model="installedFolder"
                    :options="installedFolderOptions"
                    aria-label="已安装实例显示范围"
                />
                <label class="installed-search"
                    ><input
                        v-model="installedSearch"
                        class="input"
                        aria-label="搜索已安装实例"
                        placeholder="搜索实例名称、版本…"
                /></label>
                <span class="muted scope-count">{{ sortedInstalled.length }} 个实例</span>
                <button
                    class="btn btn-ghost btn-sm"
                    :disabled="installedLoading"
                    @click="refreshAllInstalled"
                >
                    {{ installedLoading ? '刷新中…' : '刷新列表' }}
                </button>
            </div>
            <p
                v-if="
                    installedError &&
                    (allInstalled.length || installingVersions.length || failedInstallEntries.length)
                "
                class="error installed-error-inline"
                role="alert"
            >
                <span>{{ installedError }}</span>
                <button
                    class="btn btn-ghost btn-sm"
                    :disabled="installedLoading"
                    @click="refreshAllInstalled"
                >
                    {{ installedLoading ? '重试中…' : '重试' }}
                </button>
            </p>
            <div class="version-category-bar" data-ui="games:category-filters">
                <div class="version-category-filters" role="group" aria-label="版本分类筛选">
                    <button
                        v-for="category in categoryFilters"
                        :key="category.id"
                        class="btn btn-ghost btn-sm"
                        :class="{ active: installedCategory === category.id }"
                        :aria-pressed="installedCategory === category.id"
                        :data-category="category.id"
                        @click="installedCategory = category.id"
                    >
                        {{ category.name }} <span class="category-count">{{ category.count }}</span>
                    </button>
                </div>
                <button
                    class="btn btn-ghost btn-sm"
                    data-ui="games:categories-manage"
                    :disabled="categoryBusy"
                    @click="
                        categoryError = '';
                        categoryManagerOpen = true;
                    "
                >
                    管理分类
                </button>
            </div>
            <p v-if="categoryError && !categoryManagerOpen" class="error" role="alert">
                {{ categoryError }}
            </p>
            <!-- 无数据时加载失败优先展示错误与重试，避免再叠加“没有实例”。 -->
            <EmptyState
                v-if="
                    installedError &&
                    !allInstalled.length &&
                    !installingVersions.length &&
                    !failedInstallEntries.length
                "
                compact
                role="alert"
                icon="warning"
                title="已安装实例加载失败"
                :description="installedError"
            >
                <template #action>
                    <button
                        class="btn btn-ghost btn-sm"
                        :disabled="installedLoading"
                        @click="refreshAllInstalled"
                    >
                        {{ installedLoading ? '重试中…' : '重试' }}
                    </button>
                </template>
            </EmptyState>
            <div
                v-else-if="
                    installedLoading &&
                    !allInstalled.length &&
                    !installingVersions.length &&
                    !failedInstallEntries.length
                "
                class="installed-skeleton"
                role="status"
                aria-label="正在读取已安装实例…"
                aria-busy="true"
            >
                <div
                    v-for="row in 4"
                    :key="row"
                    class="installed-row installed-skeleton-row"
                    aria-hidden="true"
                >
                    <div class="installed-skeleton-pulse installed-skeleton-fav"></div>
                    <div class="inst-icon installed-skeleton-pulse installed-skeleton-icon"></div>
                    <div class="inst-names">
                        <div class="installed-skeleton-pulse installed-skeleton-name"></div>
                        <div class="instance-meta installed-skeleton-meta">
                            <span class="installed-skeleton-pulse"></span>
                            <span class="installed-skeleton-pulse"></span>
                            <span class="installed-skeleton-pulse"></span>
                            <span class="installed-skeleton-pulse"></span>
                        </div>
                    </div>
                    <div class="instance-commands">
                        <div class="row-actions">
                            <div class="installed-skeleton-pulse installed-skeleton-button"></div>
                            <div class="installed-skeleton-pulse installed-skeleton-button"></div>
                            <div class="installed-skeleton-pulse installed-skeleton-button"></div>
                        </div>
                        <div class="installed-skeleton-pulse installed-skeleton-played"></div>
                    </div>
                </div>
            </div>
            <EmptyState
                v-else-if="
                    !sortedInstalled.length &&
                    !installingVersions.length &&
                    !failedInstallEntries.length
                "
                compact
                title="没有可显示的实例"
                :description="
                    installedCategory === VERSION_CATEGORY_FAVORITES
                        ? '此范围还没有收藏版本，点击实例旁的星标即可收藏'
                        : installedCategory !== VERSION_CATEGORY_ALL
                          ? '此分类暂无匹配实例，可在实例的更多操作中设置分类'
                          : installedSearch
                            ? '没有匹配的实例，请调整搜索条件'
                            : '当前范围没有已安装版本'
                "
            >
                <template #action>
                    <button
                        v-if="installedCategory !== VERSION_CATEGORY_ALL"
                        class="btn btn-ghost btn-sm"
                        @click="installedCategory = VERSION_CATEGORY_ALL"
                    >
                        查看全部版本
                    </button>
                    <button v-else class="btn btn-gold btn-sm" @click="setGameTab('download')">
                        去版本下载看看
                    </button>
                </template>
            </EmptyState>
            <div v-else class="installed-list">
                <!-- 同一实例仅渲染一次；sortWithFavorite 已负责收藏置顶。 -->

                <div
                    v-for="v in sortedInstalled"
                    :key="v.folder + '/' + v.id"
                    class="installed-row"
                    @contextmenu.prevent="showFolderContextMenu(v.folder, v.id)"
                >
                    <button
                        class="fav-btn"
                        :class="{ on: isFavorite(v.id, v.folder) }"
                        :title="isFavorite(v.id, v.folder) ? '取消收藏' : '收藏'"
                        :aria-label="
                            (isFavorite(v.id, v.folder) ? '取消收藏 ' : '收藏 ') +
                            displayVersionName(v)
                        "
                        :aria-pressed="isFavorite(v.id, v.folder)"
                        @click="toggleFavorite(v.id, v.folder)"
                    >
                        <!-- 手绘星形 SVG 收编 UiGlyph star（inventory H 重复手绘 SVG 组） -->
                        <UiGlyph name="star" :size="15" filled />
                    </button>
                    <button
                        class="inst-icon"
                        title="更换实例图标"
                        @click="openIconPicker(v.id, v.folder)"
                    >
                        <img v-if="versionIconUrl(v)" :src="versionIconUrl(v)" alt="" />
                        <!-- 无图标占位的手绘立方体 SVG 收编 UiGlyph cube -->
                        <UiGlyph v-else name="cube" :size="26" />
                    </button>
                    <div class="inst-names">
                        <button
                            class="version-id instance-name"
                            :title="displayVersionName(v) + '（点击改名）'"
                            @click="openRenameFor(v.id, v.folder)"
                        >
                            {{ displayVersionName(v) }}
                        </button>
                        <div class="instance-meta">
                            <span>{{ v.mcVersion || '版本未知' }}</span
                            ><span>{{ loaderLabel(v) }}</span>
                            <span class="instance-directory" :title="v.folder">{{
                                folderShortName(v.folder)
                            }}</span>
                            <span
                                v-if="categoryLabel(v)"
                                class="instance-category"
                                :title="categoryLabel(v)"
                                >{{ categoryLabel(v) }}</span
                            >
                            <span :title="v.gameDirectory || v.folder">{{
                                v.isolated ? '已隔离' : '共享目录'
                            }}</span>
                            <span v-if="v.incomplete" class="error">下载未完成</span
                            ><span v-else-if="v.failed" class="error">安装失败</span>
                            <span v-else-if="v.modpackName" :title="v.modpackName">整合包</span>
                        </div>
                    </div>
                    <div class="instance-commands">
                        <div class="row-actions">
                            <button class="btn btn-ghost btn-sm" @click="openInstanceCenter(v)">
                                管理
                            </button>
                            <button
                                v-if="v.incomplete"
                                class="btn btn-ghost btn-sm installed-launch"
                                :disabled="store.installing.has(v.id)"
                                @click="onRetry(v.id, v.folder)"
                            >
                                继续下载
                            </button>
                            <button
                                v-else
                                class="btn btn-ghost btn-sm installed-launch"
                                :disabled="
                                    v.failed ||
                                    instanceLaunchBusy(
                                        store.launchStates,
                                        v.id,
                                        v.folder ??
                                            store.settings?.activeFolder ??
                                            store.settings?.gameDir
                                    )
                                "
                                :title="
                                    v.failed
                                        ? '安装失败，请从更多菜单清理残留后重新安装'
                                        : '启动 ' + displayVersionName(v)
                                "
                                @click="launchVersion(v)"
                            >
                                <!-- 文本符号 ▶ 收编 UiGlyph play（inventory H；此前无 play 素材暂保留，现已有） -->
                                <UiGlyph
                                    v-if="!instanceLaunchBusy(store.launchStates, v.id, v.folder)"
                                    name="play"
                                    :size="13"
                                />
                                {{
                                    instanceLaunchBusy(store.launchStates, v.id, v.folder)
                                        ? '启动中…'
                                        : '启动'
                                }}
                            </button>
                            <button
                                class="btn btn-ghost btn-sm instance-more"
                                :aria-label="displayVersionName(v) + '的更多操作'"
                                :aria-expanded="
                                    manageMenu.id === v.id && manageMenu.folder === v.folder
                                "
                                @click="openManageMenu($event, v.id, v.folder)"
                            >
                                <UiGlyph name="more" :size="16" />
                            </button>
                        </div>
                        <span class="muted played-text"
                            >最近游玩：{{ fmtLastPlayed(store.lastPlayed[v.id]) }}</span
                        >
                    </div>
                </div>
            </div>
        </div>

        <!-- 实例 ⋯ 菜单（AppMenu：轻量补充动作；设置/资源跳转/Java/窗口/隔离只在实例中心） -->
        <AppMenu
            :open="!!manageMenu.id"
            :anchor="manageMenu.anchor"
            :items="manageMenuItems"
            :groups="['', '个性化', '危险区']"
            align="end"
            aria-label="实例更多操作"
            @close="closeManageMenu"
            @select="onManageMenuSelect"
        >
            <template #header>
                <div v-if="menuVersion" class="instance-technical" tabindex="0">
                    <strong>{{ displayVersionName(menuVersion) }}</strong
                    ><span>实例 ID：{{ menuVersion.id }}</span
                    ><span>绑定目录：{{ menuVersion.folder }}</span
                    ><span>游戏目录：{{ menuVersion.gameDirectory || menuVersion.folder }}</span>
                </div>
            </template>
        </AppMenu>

        <!-- 所属分类（⋯菜单从内联 select 收敛为弹窗，菜单保持纯动作列表） -->
        <AppModal
            :open="categoryModal.open"
            title="所属分类"
            :busy="categoryModal.busy"
            @close="categoryModal.open = false"
        >
            <p v-if="categoryModal.target" class="muted modal-hint">
                为「{{ displayVersionName(categoryModal.target) }}」选择分类；需要增删分组时用筛选栏的「管理分类」。
            </p>
            <SelectMenu
                v-model="categoryModal.select"
                :options="categoryModalOptions"
                aria-label="所属分类"
            />
            <p v-if="categoryModal.error" class="error" role="alert">{{ categoryModal.error }}</p>
            <template #actions>
                <button
                    class="btn btn-ghost"
                    data-modal-dismiss
                    :disabled="categoryModal.busy"
                    @click="categoryModal.open = false"
                >
                    取消
                </button>
                <button
                    class="btn btn-gold"
                    :disabled="categoryModal.busy"
                    @click="saveCategoryModal"
                >
                    {{ categoryModal.busy ? '保存中…' : '保存分类' }}
                </button>
            </template>
        </AppModal>

        <VersionCategoriesPanel
            :open="categoryManagerOpen"
            :categories="categories"
            :counts="categoryCounts"
            :busy="categoryBusy"
            :error="categoryError"
            @close="categoryManagerOpen = false"
            @action="onCategoryAction"
        />

        <!-- 实例窗口设置；未覆盖时始终跟随全局配置。 -->
        <Teleport to="body">
            <div
                v-if="resolutionModal.open"
                class="modal-mask"
                @pointerdown.self="resolutionModal.open = false"
            >
                <div class="modal">
                    <h3 class="modal-title">窗口设置 · {{ resolutionModal.id }}</h3>
                    <p class="modal-label">实例设置优先于全局设置；选择“跟随全局”可删除覆盖。</p>
                    <SelectMenu
                        :model-value="resolutionModal.mode"
                        :options="resolutionModeOptions"
                        aria-label="窗口模式"
                        @update:model-value="setResolutionMode"
                    />
                    <div class="instance-resolution-size">
                        <label>
                            <span class="muted">宽</span>
                            <input
                                v-model.number="resolutionModal.width"
                                class="input"
                                type="number"
                                min="854"
                                max="7680"
                                :disabled="resolutionModal.mode !== 'windowed'"
                            />
                        </label>
                        <span class="muted">×</span>
                        <label>
                            <span class="muted">高</span>
                            <input
                                v-model.number="resolutionModal.height"
                                class="input"
                                type="number"
                                min="480"
                                max="4320"
                                :disabled="resolutionModal.mode !== 'windowed'"
                            />
                        </label>
                    </div>
                    <p class="muted instance-resolution-tip">
                        最大化会使用启动时所在显示器的可用工作区；全屏不会修改系统显示器分辨率。
                    </p>
                    <p v-if="resolutionModal.error" class="loaders-error">
                        {{ resolutionModal.error }}
                    </p>
                    <div class="modal-actions">
                        <button
                            class="btn btn-ghost"
                            :disabled="resolutionModal.busy"
                            @click="resolutionModal.open = false"
                        >
                            取消
                        </button>
                        <button
                            class="btn btn-gold"
                            :disabled="resolutionModal.busy"
                            @click="onConfirmResolution"
                        >
                            {{ resolutionModal.busy ? '保存中…' : '保存' }}
                        </button>
                    </div>
                </div>
            </div>
        </Teleport>

        <!-- 指定 Java 弹窗 -->
        <Teleport to="body">
            <div
                v-if="javaModal.open"
                class="modal-mask"
                @pointerdown.self="javaModal.open = false"
            >
                <div class="modal">
                    <h3 class="modal-title">指定 Java · {{ javaModal.id }}</h3>
                    <p class="modal-label">选择该版本使用的 Java（默认自动匹配）</p>
                    <div v-if="javaModal.busy" class="loaders-loading">
                        <span class="spin"></span><span class="muted">读取 Java 列表…</span>
                    </div>
                    <template v-else>
                        <SelectMenu
                            v-model="javaModal.value"
                            :options="javaOptions"
                            aria-label="该版本使用的 Java"
                        />
                    </template>
                    <div class="modal-actions">
                        <button class="btn btn-ghost" @click="javaModal.open = false">取消</button>
                        <button class="btn btn-gold" @click="onConfirmJava">保存</button>
                    </div>
                </div>
            </div>
        </Teleport>

        <!-- 实例重命名弹窗 -->
        <AppModal
            :open="renameModal.open"
            title="重命名实例"
            :busy="renameModal.busy"
            @close="renameModal.open = false"
        >
            <p class="modal-label">新实例名（将作为文件夹名 versions/&lt;名&gt;/）</p>
            <input
                v-model="renameModal.name"
                class="input mono"
                spellcheck="false"
                data-modal-initial-focus
                :disabled="renameModal.busy"
                @keydown.enter="submitRenameOnEnter($event, onConfirmRename)"
            />
            <p v-if="renameModal.error" class="loaders-error">{{ renameModal.error }}</p>
            <template #actions>
                <button
                    class="btn btn-ghost"
                    data-modal-dismiss
                    :disabled="renameModal.busy"
                    @click="renameModal.open = false"
                >
                    取消
                </button>
                <button
                    class="btn btn-gold"
                    :disabled="renameModal.busy"
                    @click="onConfirmRename"
                >
                    {{ renameModal.busy ? '重命名中…' : '确认重命名' }}
                </button>
            </template>
        </AppModal>

        <!-- 实例图标选择弹窗 -->
        <IconPickerModal
            :open="iconModal.open"
            :version-id="iconModal.id"
            :folder="iconModal.folder"
            :current-icon="iconModal.current"
            @close="iconModal.open = false"
        />

        <ThumbnailPickerModal
            :open="thumbnailModal.open"
            :version-id="thumbnailModal.id"
            :folder="thumbnailModal.folder"
            :current-path="thumbnailModal.current"
            :current-fit="thumbnailModal.fit"
            @close="thumbnailModal.open = false"
        />

        <LauncherImportModal
            :open="launcherImportOpen"
            :default-folder="installFolder"
            @close="launcherImportOpen = false"
        />

        <!-- 游戏文件夹显示名称 -->
        <AppModal
            :open="folderRename.open"
            title="重命名游戏文件夹"
            :busy="folderRename.busy"
            @close="folderRename.open = false"
        >
            <p class="modal-label">只修改 WUHUICL 中的显示名称，不会改动磁盘路径。</p>
            <input
                v-model="folderRename.name"
                class="input"
                maxlength="64"
                data-modal-initial-focus
                :disabled="folderRename.busy"
                @keydown.enter="submitRenameOnEnter($event, confirmFolderRename)"
            />
            <p v-if="folderRename.error" class="loaders-error">{{ folderRename.error }}</p>
            <template #actions>
                <button
                    class="btn btn-ghost"
                    data-modal-dismiss
                    :disabled="folderRename.busy"
                    @click="folderRename.open = false"
                >
                    取消
                </button>
                <button
                    class="btn btn-gold"
                    :disabled="folderRename.busy"
                    @click="confirmFolderRename"
                >
                    {{ folderRename.busy ? '保存中…' : '保存名称' }}
                </button>
            </template>
        </AppModal>

        <ConfirmModal
            :open="folderRemove.open"
            title="解除游戏文件夹绑定"
            :message="`只会从 WUHUICL 移除「${currentFolder?.name ?? ''}」的登记。磁盘目录 ${activeFolder} 以及其中的游戏、存档、MOD 和配置都将完整保留。`"
            :busy="folderRemove.busy"
            @cancel="folderRemove.open = false"
            @confirm="confirmFolderRemove"
        />

        <!-- 开启隔离前展示精确迁移范围；确认后才执行事务式复制。 -->
        <Teleport to="body">
            <div
                v-if="isolationModal.open && isolationModal.plan"
                class="modal-mask"
                @pointerdown.self="closeIsolationModal"
            >
                <div class="modal isolation-modal">
                    <h3 class="modal-title">开启版本隔离 · {{ isolationModal.target?.id }}</h3>
                    <p class="modal-label isolation-intro">
                        以下共享数据将复制到版本独立目录。源文件会保留，目标中已存在的同名项不会被覆盖；失败时会回滚本次新增内容。
                    </p>
                    <div class="isolation-paths">
                        <span>来源</span><code>{{ isolationModal.plan.source }}</code>
                        <span>目标</span><code>{{ isolationModal.plan.destination }}</code>
                    </div>
                    <div class="isolation-summary">
                        {{ isolationModal.plan.items.length }} 项 ·
                        {{ isolationModal.plan.totalFiles }} 个文件 ·
                        {{ fmtBytes(isolationModal.plan.totalBytes) }}
                    </div>
                    <div class="isolation-items">
                        <div
                            v-for="item in isolationModal.plan.items"
                            :key="item.name"
                            class="isolation-item"
                        >
                            <div>
                                <strong>{{ item.name }}</strong>
                                <span class="muted"
                                    >{{ item.kind === 'directory' ? '文件夹' : '文件' }} ·
                                    {{ item.files }} 个文件 · {{ fmtBytes(item.bytes) }}</span
                                >
                            </div>
                            <span
                                v-if="isolationModal.plan.conflicts.includes(item.name)"
                                class="tag tag-gold"
                                >目标已存在，跳过</span
                            >
                            <span v-else class="tag">将复制</span>
                        </div>
                    </div>
                    <p v-if="isolationModal.error" class="loaders-error">
                        {{ isolationModal.error }}
                    </p>
                    <div class="modal-actions">
                        <button
                            class="btn btn-ghost"
                            :disabled="isolationModal.busy"
                            @click="closeIsolationModal"
                        >
                            取消
                        </button>
                        <button
                            class="btn btn-gold"
                            :disabled="isolationModal.busy"
                            @click="confirmIsolation"
                        >
                            {{ isolationModal.busy ? '正在迁移…' : '确认并开启' }}
                        </button>
                    </div>
                </div>
            </div>
        </Teleport>

        <!-- 删除版本二次确认 -->
        <ConfirmModal
            :open="removeModal.open"
            title="删除版本"
            :message="`确定要删除版本「${removeModal.target?.id}」吗？该版本目录将移入系统回收站（共享的依赖库与资源会保留）。`"
            :busy="removeModal.busy"
            @cancel="removeModal.open = false"
            @confirm="onConfirmRemove"
        />

        <!-- 安装模态框 -->
        <Teleport to="body">
            <div v-if="modal.open" class="modal-mask" @pointerdown.self="modal.open = false">
                <div
                    class="modal game-install-modal"
                    role="dialog"
                    aria-modal="true"
                    :aria-label="`安装 ${modal.version?.id}`"
                >
                    <header class="install-header">
                        <h3 class="modal-title">安装 {{ modal.version?.id }}</h3>
                        <button
                            class="icon-btn"
                            aria-label="关闭安装窗口"
                            data-modal-dismiss
                            @click="modal.open = false"
                        >
                            <UiGlyph name="close" />
                        </button>
                    </header>
                    <p class="install-location muted" data-ui="download-location:install-target">
                        本次安装到 <span class="mono">{{ modal.targetFolder }}</span>
                    </p>
                    <div class="install-content">
                        <p class="modal-label">选择模组加载器</p>
                        <div class="loader-options">
                            <button
                                v-for="opt in loaderOptions"
                                :key="opt.value"
                                class="loader-option"
                                :class="{ active: modal.loader === opt.value }"
                                :aria-pressed="modal.loader === opt.value"
                                @click="modal.loader = opt.value"
                            >
                                <UiGlyph :name="opt.value || 'none'" :size="23" />{{ opt.label }}
                            </button>
                        </div>

                        <template v-if="modal.loader">
                            <p class="modal-label">加载器版本</p>
                            <div
                                v-if="modal.loadingLoaders"
                                class="loaders-loading"
                                data-ui="install:loader-loading"
                            >
                                <span class="spin"></span>
                                <span class="muted">正在获取 {{ modal.loader }} 版本列表…</span>
                            </div>
                            <template v-else>
                                <!-- 原生 select 收编 SelectMenu；data-ui 锚点随 $attrs 落在新按钮上（沿用旧锚点） -->
                                <SelectMenu
                                    v-if="modal.loaderVersions.length"
                                    v-model="modal.loaderVersion"
                                    :options="
                                        modal.loaderVersions.map((lv) => ({ value: lv, label: lv }))
                                    "
                                    aria-label="加载器版本"
                                    data-ui="install:loader-version"
                                />
                                <p
                                    v-if="modal.loadLoadersError"
                                    class="loaders-error"
                                    data-ui="install:loader-error"
                                >
                                    {{ modal.loadLoadersError }}
                                </p>
                                <button
                                    v-if="modal.loadLoadersError"
                                    class="btn btn-ghost btn-sm"
                                    @click="apiRetry++"
                                >
                                    重试获取加载器版本
                                </button>
                            </template>

                            <!-- Fabric 联动：Fabric API 自动选择 -->
                            <template v-if="modal.loader === 'fabric'">
                                <label class="check-option fapi-head"
                                    ><input
                                        v-model="modal.apiOn"
                                        type="checkbox"
                                        data-ui="install:fabric-api"
                                    /><span
                                        ><strong>Fabric API</strong
                                        ><small
                                            >同时安装，多数 Fabric 模组需要此项支持。</small
                                        ></span
                                    ></label
                                >
                                <template v-if="modal.apiOn">
                                    <div v-if="modal.loadingApi" class="loaders-loading">
                                        <span class="spin"></span>
                                        <span class="muted">正在获取 Fabric API 版本…</span>
                                    </div>
                                    <template v-else>
                                        <SelectMenu
                                            v-if="modal.apiVersions.length"
                                            v-model="modal.apiVersion"
                                            :options="
                                                modal.apiVersions.map((a) => ({
                                                    value: a.version,
                                                    label: a.date
                                                        ? `${a.version}（${formatDate(a.date)}）`
                                                        : a.version
                                                }))
                                            "
                                            aria-label="Fabric API 版本"
                                        />
                                        <p v-if="modal.apiError" class="loaders-error">
                                            {{ modal.apiError }}
                                        </p>
                                        <button
                                            v-if="modal.apiError"
                                            class="btn btn-ghost btn-sm"
                                            @click="apiRetry++"
                                        >
                                            重试获取 Fabric API
                                        </button>
                                        <p class="muted fapi-tip">
                                            {{
                                                modal.apiError
                                                    ? '请重试，或关闭“同时安装”后仅安装加载器'
                                                    : '安装完成后将自动放入该实例使用的 mods 文件夹'
                                            }}
                                        </p>
                                    </template>
                                </template>
                            </template>
                        </template>

                        <RecordingModPicker
                            v-model="modal.recordingMod"
                            :mc="modal.version?.id || ''"
                            :loader="modal.loader"
                        />
                        <FavoriteModsPicker
                            v-model="modal.favoriteMods"
                            v-model:intent="modal.favoriteInstallIntent"
                            :mc="modal.version?.id || ''"
                            :loader="modal.loader"
                            @ready="favoritesReady = $event"
                        />

                        <!-- 实例名（所有实例均可自定义；纯净版默认 MC 版本号，加载器实例按规则生成） -->
                        <p class="modal-label">实例名</p>
                        <input
                            v-model="modal.instanceName"
                            class="input mono"
                            :placeholder="defaultInstanceName"
                            spellcheck="false"
                            @input="modal.instanceEdited = true"
                        />
                        <p v-if="instanceError" class="loaders-error">{{ instanceError }}</p>
                        <p v-else class="muted inst-hint">
                            实例将安装为 versions/{{ effectiveInstanceName }}/，可自定义（同 MC
                            版本可共存多个实例）
                        </p>
                    </div>
                    <footer class="modal-actions install-footer">
                        <button class="btn btn-ghost" @click="modal.open = false">取消</button>
                        <button
                            class="btn btn-gold"
                            :disabled="!canConfirm"
                            @click="confirmInstall"
                        >
                            <UiGlyph name="download" />确认安装
                        </button>
                    </footer>
                </div>
            </div>
        </Teleport>
    </div>
</template>

<style scoped>
.version-category-bar {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
}
.version-category-filters {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    min-width: 0;
}
.version-category-filters button {
    max-width: 100%;
    overflow-wrap: anywhere;
    white-space: normal;
}
.version-category-filters button.active {
    background: var(--accent-soft);
    color: var(--accent);
    border-color: var(--accent);
}
.category-count {
    opacity: 0.75;
    margin-left: 3px;
}
.instance-category {
    max-width: 160px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--accent);
}
.instance-category-error {
    padding: 0 12px;
    line-height: 1.6;
    overflow-wrap: anywhere;
}
@media (max-width: 600px) {
    .version-category-bar {
        flex-wrap: wrap;
    }
    .version-category-bar > button {
        margin-left: auto;
    }
}
.install-location {
    margin: 0;
    padding: 4px 24px 10px;
    overflow-wrap: anywhere;
    flex-shrink: 0;
    font-size: var(--text-sm);
}
.folder-location-hint {
    margin: var(--space-2) 0 0;
    line-height: 1.6;
}
.folder-managed-path {
    flex-basis: 100%;
    margin: 0;
    overflow-wrap: anywhere;
    font-size: var(--text-sm);
}
.game-install-modal {
    width: min(620px, calc(100vw - 32px));
    max-height: calc(100dvh - 32px);
    padding: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    border-radius: 20px;
}
.install-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 22px 24px 8px;
    flex-shrink: 0;
}
.install-header .modal-title {
    font-size: 26px;
    margin: 0;
}
.install-content {
    padding: 0 24px 20px;
    min-height: 0;
    overflow: auto;
    scrollbar-gutter: stable;
}
.install-footer {
    padding: 16px 24px;
    margin: 0 !important;
    border-top: 1px solid var(--border);
    flex-shrink: 0;
}
/* footer 按钮不再放大到 42px：与本页其余弹窗 footer（窗口设置/重命名/隔离）同用全局 .btn 36px 档（按钮几何纪律 [I]） */
.install-footer .btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
}
.game-install-modal .loader-options {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 8px;
}
.game-install-modal .loader-option {
    flex-direction: column;
    gap: 6px;
    height: 72px;
    border-radius: 14px;
    padding: 10px 6px;
    font-size: 13px;
}
.game-install-modal .loader-option.active {
    box-shadow: 0 0 14px color-mix(in srgb, var(--accent) 12%, transparent);
}
.game-install-modal .modal-label {
    font-size: 14px;
    margin: 20px 0 10px;
}
.game-install-modal .input {
    min-height: 42px;
    border-radius: 12px;
    width: 100%;
}
.game-install-modal .fapi-head {
    justify-content: flex-start;
    align-items: flex-start;
    margin-top: 18px;
}
.game-install-modal .inst-hint {
    overflow-wrap: anywhere;
    line-height: 1.7;
}
.game-install-modal :deep(.select-menu-btn) {
    min-height: 42px;
    border-radius: 12px;
}
.game-install-modal :deep(.recording-picker .modal-label) {
    font-size: 14px;
}
.game-install-modal .loaders-error {
    padding: 9px 12px;
    background: var(--danger-soft);
    border-radius: 9px;
    line-height: 1.5;
}
.game-install-modal .fapi-tip {
    line-height: 1.6;
}
@media (max-width: 520px) {
    .install-header {
        padding: 16px;
    }
    .install-header .modal-title {
        font-size: 22px;
    }
    .install-content {
        padding: 0 16px 16px;
    }
    .install-footer {
        padding: 12px 16px;
    }
    .game-install-modal .loader-options {
        grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .game-install-modal .loader-option {
        height: 62px;
    }
}
.folder-summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
    margin-bottom: 20px;
}
.folder-summary strong {
    display: flex;
    gap: 10px;
    align-items: center;
}
.folder-summary > .muted {
    font-size: 12px;
}
.installed-scope {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    padding: 8px 0 20px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 12px;
}
.installed-scope > div:first-child {
    flex: 1;
    min-width: 240px;
}
.installed-scope p {
    font-size: 12px;
    margin: 6px 0 0;
}
.installed-scope :deep(.select-menu-btn) {
    min-width: 220px;
    max-width: 420px;
    flex: 1;
}
.inst-path {
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
}

.catalog-status {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 12px;
    margin-bottom: 12px;
}
.latest-release {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 20px;
    margin-bottom: 16px;
}
.latest-release > div {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    min-width: 0;
}
.latest-release strong {
    font-size: 24px;
}
.latest-release time {
    color: var(--text-dim);
    font-size: 13px;
}
.latest-release > button {
    flex-shrink: 0;
}

/* 页面骨架与宽度由全局 .page.page--wide 提供（UI_SYSTEM.md §4） */

/* 游戏文件夹统一管理 */
.folder-manager {
    scroll-margin-top: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--card-pad);
}
.folder-manager-main {
    display: flex;
    align-items: flex-end;
    gap: var(--space-4);
}
.folder-shortcuts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
}
.folder-select-wrap {
    display: grid;
    grid-template-columns: minmax(210px, 320px);
    gap: var(--space-2);
    min-width: 0;
}
.folder-caption {
    color: var(--text-dim);
    font-size: var(--text-xs);
}
.folder-select {
    width: 100%;
}
.folder-current-path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: ui-monospace, Consolas, monospace;
    font-size: var(--text-xs);
}
.folder-manager-summary {
    padding: 10px 16px;
}
.folder-summary-line {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    flex-wrap: nowrap;
}
.folder-summary-icon {
    flex: none;
    color: var(--text-dim);
}
.folder-summary-label {
    flex: none;
    color: var(--text-dim);
    font-size: var(--text-xs);
    white-space: nowrap;
}
.folder-summary-path {
    min-width: 0;
    overflow: hidden;
    color: var(--text);
    font-family: ui-monospace, Consolas, monospace;
    font-size: var(--text-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
}
.folder-summary-note {
    margin-left: auto;
    font-size: var(--text-xs);
    white-space: nowrap;
}
.folder-summary-line .btn {
    flex: none;
    margin-left: 4px;
}
.folder-manager-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
    flex: 1;
    flex-wrap: wrap;
}
/* 失效文件夹提示卡 */
.folder-missing-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-3) var(--space-4);
    margin-top: var(--space-3);
    border: 1px solid color-mix(in srgb, var(--danger) 40%, transparent);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--danger) 8%, transparent);
    flex-wrap: wrap;
}
.folder-missing-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
}
.folder-missing-text strong {
    color: var(--danger);
    font-size: var(--text-sm);
}
.folder-missing-text .muted {
    font-size: var(--text-xs);
}
.folder-missing-actions {
    display: flex;
    gap: var(--space-2);
    flex-shrink: 0;
}

.folder-scan-state {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    padding-top: var(--space-3);
    border-top: 1px solid var(--border);
    color: var(--text-dim);
    font-size: var(--text-xs);
}
.folder-state-dot {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 50%;
    background: var(--ok);
}
.folder-scan-state.warning .folder-state-dot {
    background: #e6a23c;
}
.folder-scan-state.error .folder-state-dot {
    background: var(--danger);
}
.folder-scan-error {
    min-width: 0;
    margin-left: auto;
    overflow: hidden;
    color: var(--danger);
    text-overflow: ellipsis;
    white-space: nowrap;
}
@media (max-width: 1120px) {
    .folder-manager-main {
        align-items: stretch;
        flex-direction: column;
    }
    .folder-select-wrap {
        grid-template-columns: minmax(0, 1fr);
    }
    .folder-manager-actions {
        justify-content: flex-start;
    }
}

/* 控制行：搜索/筛选/镜像源/刷新（K 同位槽位：刷新行尾唯一；窄窗口自动换行） */
.game-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3) var(--space-4);
}
.toolbar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex-wrap: wrap;
    flex: 1 1 320px;
    min-width: 260px;
    justify-content: flex-end;
}
.tool-search {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex: 1;
    min-width: 180px;
    height: var(--ctl-h);
    padding: 0 var(--space-3);
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--card-2);
    color: var(--text-dim);
    transition:
        border-color 0.18s ease,
        box-shadow 0.18s ease;
}
.tool-search:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
}
.tool-search svg {
    width: 14px;
    height: 14px;
    flex-shrink: 0;
}
.tool-search input {
    flex: 1;
    min-width: 0;
    border: none;
    outline: none;
    background: transparent;
    color: var(--text);
    font-size: var(--text-sm);
    font-family: inherit;
}
.tool-search input::placeholder {
    color: var(--text-dim);
    opacity: 0.75;
}

/* 版本类型筛选按钮组（非 tab，保留药丸形态）：等宽等距对齐 TabPills 药丸节奏（UI_SYSTEM.md §5） */
.filter-capsules {
    display: flex;
    gap: var(--space-2);
    flex-wrap: wrap;
}
.capsule {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: var(--ctl-h);
    min-width: 84px;
    padding: 0 var(--space-4);
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--card-2);
    color: var(--text-dim);
    font-size: var(--text-sm);
    font-family: inherit;
    cursor: pointer;
    white-space: nowrap;
    transition:
        border-color 0.15s ease,
        background 0.15s ease,
        color 0.15s ease;
}
.capsule:hover {
    color: var(--text);
}
.capsule.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent-2);
}
.tool-refresh {
    flex-shrink: 0;
}

/* 列表 */
.list-card {
    padding: var(--space-2);
}
.version-list {
    /* 不再限制高度——整页单条外滚动，消灭内层嵌套滚动 */
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
}
/* 大版本分组：折叠头一行放组名 + 数量 + 已安装数，展开后是组内版本行 */
.version-group {
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    transition: border-color 0.15s ease;
}
/* 大版本之间也要有肉眼可辨的边界：收起的组之间原本只有 4px 间隙，和展开组的边框割裂 */
.version-group + .version-group {
    border-top: 1px solid color-mix(in srgb, var(--border) 55%, transparent);
    border-radius: 0;
}
.version-group[open] {
    border-color: var(--border);
}
.version-group-head {
    min-height: 38px;
    padding: var(--space-1) var(--space-3);
    border-radius: var(--radius-md);
}
.version-group-head:hover {
    background: var(--card-2);
}
.version-group-title {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
}
.version-group-title strong {
    font-variant-numeric: tabular-nums;
}
.version-group-title small {
    font-size: var(--text-xs);
}
.version-group-body {
    gap: 0;
    /* 组头与组内首行之间也要有线，否则展开后组名和第一行糊在一起 */
    border-top: 1px solid color-mix(in srgb, var(--border) 55%, transparent);
    padding: 0 var(--space-1) var(--space-1);
}
.version-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: var(--row-h);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    transition: background 0.15s ease;
}
/* 行间分隔：与「已安装」列表同一套 1px 淡线，整块不再糊成一片（UX 准则「同级相邻元素要有边界感」） */
.version-group-body .version-row + .version-row {
    border-top: 1px solid color-mix(in srgb, var(--border) 55%, transparent);
    border-radius: 0;
}
.version-row:hover {
    background: var(--card-2);
}
.version-info {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
}
/* 版本类型真实图标（HMCL 同款素材，经 UiGlyph）：草方块=正式版/远古版，命令方块=快照 */
.version-icon {
    width: 30px;
    height: 30px;
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--card-2);
}
.version-icon.latest-icon {
    width: 36px;
    height: 36px;
}
.version-group-icon {
    flex: none;
    display: flex;
}
.version-id {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
}
.version-id.editable {
    cursor: pointer;
    border-bottom: 1px dashed transparent;
    transition:
        color 0.15s ease,
        border-color 0.15s ease;
}
.version-id.editable:hover {
    color: var(--accent);
    border-bottom-color: var(--accent);
}
/* 实例图标按钮 */
.inst-icon {
    width: 34px;
    height: 34px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 4px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--card-2);
    color: var(--text-dim);
    cursor: pointer;
    transition:
        border-color 0.15s ease,
        transform 0.12s ease;
}
.inst-icon:hover {
    border-color: var(--accent);
    transform: scale(1.05);
}
.inst-icon img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    image-rendering: pixelated;
}
.version-date {
    font-size: var(--text-xs);
    flex-shrink: 0;
    font-variant-numeric: tabular-nums;
}
.version-actions {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex-shrink: 0;
}
.row-progress {
    display: flex;
    align-items: center;
    gap: var(--space-2);
}
.row-bar {
    width: 90px;
    height: 6px;
    border-radius: 999px;
    background: var(--card-2);
    border: 1px solid var(--border);
    overflow: hidden;
}
.row-bar-fill {
    height: 100%;
    background: var(--accent-grad);
    transition: width 0.25s ease;
}
.row-progress-text {
    font-size: var(--text-xs);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
}

/* 已安装 */
.installed-list {
    display: flex;
    flex-direction: column;
}
.installed-error-inline {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    margin: 0 0 var(--space-3);
    padding: var(--space-3) var(--space-4);
    border: 1px solid color-mix(in srgb, var(--danger) 35%, transparent);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--danger) 7%, transparent);
}
.installed-error-inline > span {
    min-width: 0;
    overflow-wrap: anywhere;
}
.installed-error-inline .btn {
    flex: none;
}
.installed-skeleton {
    display: flex;
    flex-direction: column;
}
.installed-skeleton-row {
    min-height: 80px;
    pointer-events: none;
}
.installed-skeleton-row:hover {
    background: transparent;
}
.installed-skeleton-pulse {
    background: var(--card-2);
    animation: installed-skeleton-pulse 1.2s var(--ease-out) infinite;
}
.installed-skeleton-fav {
    width: 28px;
    height: 28px;
    flex: none;
    border-radius: var(--radius-sm);
}
.installed-skeleton-icon {
    width: 34px;
    height: 34px;
}
.installed-skeleton-name {
    width: min(240px, 42%);
    height: 14px;
    border-radius: 6px;
}
.installed-skeleton-meta {
    width: min(440px, 72%);
    flex-wrap: nowrap;
    overflow: hidden;
}
.installed-skeleton-meta > span {
    width: 54px;
    height: 10px;
    flex: none;
    border-radius: 999px;
}
.installed-skeleton-meta > span + span::before {
    content: none;
}
.installed-skeleton-meta > span:nth-child(2) {
    width: 76px;
}
.installed-skeleton-meta > span:nth-child(3) {
    width: 64px;
}
.installed-skeleton-meta > span:nth-child(4) {
    width: 48px;
}
.installed-skeleton-button {
    width: 64px;
    height: 32px;
    border-radius: var(--radius-sm);
}
.installed-skeleton-button:nth-child(2) {
    width: 78px;
}
.installed-skeleton-button:nth-child(3) {
    width: 32px;
}
.installed-skeleton-played {
    width: 112px;
    height: 10px;
    border-radius: 999px;
}
@keyframes installed-skeleton-pulse {
    0%,
    100% {
        opacity: 0.5;
    }
    50% {
        opacity: 1;
    }
}
@media (prefers-reduced-motion: reduce) {
    .installed-skeleton-pulse {
        animation: none;
    }
}
.installed-row {
    display: flex;
    /* 名称和路径完整占据首行，标签与操作区位于下一行。 */
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--row-h);
    padding: var(--space-2) var(--space-1);
    border-radius: var(--radius-md);
    border-bottom: 1px solid var(--border);
}
.installed-row:hover {
    background: var(--hover);
}
.installed-row:last-child {
    border-bottom: none;
}
/* 实例名称（主名 + 技术 id 副标）：信息区可收缩，超长省略号（完整名在 tooltip） */
.inst-names {
    display: flex;
    flex: 1 1 calc(100% - 110px);
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-1);
    min-width: 0;
    flex-wrap: wrap;
}
.inst-sub {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--text-xs);
    font-family: ui-monospace, Consolas, monospace;
    word-break: break-all;
}
.inst-names .version-id {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
/* 元信息区（标签）：可收缩，省略号兜底，不挤压操作区 */
.installed-row > .tag {
    max-width: 200px;
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.iso-switch {
    flex-shrink: 0;
    white-space: nowrap;
}
.mirror-toggle {
    cursor: pointer;
    user-select: none;
    transition:
        transform 0.12s ease,
        filter 0.15s ease;
}
.mirror-toggle:hover {
    filter: brightness(1.15);
}
.mirror-toggle:active {
    transform: scale(0.96);
}

/* 顶部 tab 已收编为共享 TabPills（UI_SYSTEM.md §5），手写分段容器与滑动指示块样式删除 */

/* 安装中/失败行 */
.installing-block {
    border-bottom: 1px solid var(--border);
    margin-bottom: var(--space-1);
}
.failed-row .installed-folder {
    margin-left: auto;
}
.played-text {
    font-size: var(--text-xs);
    /* 元信息区可收缩省略，不再用 auto 外边距推右（操作区统一由 .row-actions 钉右） */
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}

/* 行内操作区：隔离/文件夹/管理/启动/删除统一容器，钉右且永不换行 */
.row-actions {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    flex-shrink: 0;
    margin-left: auto;
}

/* 收藏星标按钮与分组标题 */
.fav-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
    flex-shrink: 0;
    transition:
        color 0.15s ease,
        background 0.15s ease,
        transform 0.12s ease;
}
.fav-btn:hover {
    color: var(--accent);
    background: var(--accent-soft);
}
.fav-btn.on {
    color: #f5b301;
}
.fav-btn:active {
    transform: scale(0.9);
}
.fav-group-head {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-1) var(--space-1);
    font-size: var(--text-xs);
    font-weight: 700;
    color: #f5b301;
}

/* 版本隔离开关 */
.iso-switch {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    cursor: pointer;
}
.iso-label {
    font-size: var(--text-xs);
}
.installed-remove {
    flex-shrink: 0;
    background: transparent;
    border-color: transparent;
}
.installed-remove:hover {
    border-color: var(--danger-border);
}

@media (max-width: 1180px) {
    .installed-row {
        flex-wrap: wrap;
        gap: 8px;
        padding-block: 12px;
    }
    .inst-names {
        flex-basis: calc(100% - 100px);
    }
    .row-actions {
        margin-left: auto;
    }
    .played-text {
        flex: 1;
    }
}

/* 模态框 */
.modal-title {
    font-size: var(--text-lg);
    font-weight: 700;
    margin: 0 0 var(--space-4);
}
.modal-label {
    font-size: var(--text-sm);
    color: var(--text-dim);
    margin: var(--space-4) 0 var(--space-2);
}
.loader-options {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
}
.loader-option {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0 var(--space-4);
    height: var(--ctl-h);
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--card-2);
    color: var(--text);
    font-size: var(--text-sm);
    font-family: inherit;
    cursor: pointer;
    white-space: nowrap;
    transition:
        border-color 0.15s ease,
        background 0.15s ease,
        color 0.15s ease;
}
.loader-option:hover {
    border-color: var(--text-dim);
}
.loader-option.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent-2);
}
.loaders-loading {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) 0;
}
.loaders-error {
    margin-top: var(--space-2);
    font-size: var(--text-sm);
    color: var(--danger);
}
.inst-hint {
    margin-top: var(--space-2);
    font-size: var(--text-xs);
    line-height: 1.5;
}
/* Fabric API 联动区块 */
.fapi-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    margin-top: var(--space-4);
}
.fapi-head .modal-label {
    margin: 0;
}
.fapi-switch {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    cursor: pointer;
    font-size: var(--text-sm);
}
.fapi-tip {
    margin-top: var(--space-2);
    font-size: var(--text-xs);
}
.modal-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-3);
    margin-top: var(--space-5);
}
.instance-resolution-size {
    display: flex;
    align-items: flex-end;
    gap: var(--space-3);
    margin-top: var(--space-4);
}
.instance-resolution-size label {
    display: grid;
    flex: 1;
    gap: var(--space-2);
    min-width: 0;
    font-size: var(--text-xs);
}
.instance-resolution-tip {
    margin-top: var(--space-3);
    font-size: var(--text-xs);
    line-height: 1.55;
}
.isolation-modal {
    width: min(620px, calc(100vw - 40px));
}
.isolation-intro {
    line-height: 1.65;
}
.isolation-paths {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr);
    gap: var(--space-2) var(--space-3);
    align-items: center;
    margin-top: var(--space-4);
    font-size: var(--text-xs);
    color: var(--text-dim);
}
.isolation-paths code {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
}
.isolation-summary {
    margin-top: var(--space-4);
    font-size: var(--text-xs);
    color: var(--text-dim);
}
.isolation-items {
    display: grid;
    gap: var(--space-2);
    max-height: 230px;
    margin-top: var(--space-2);
    overflow: auto;
}
.isolation-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--card-2);
}
.isolation-item > div {
    display: grid;
    gap: 2px;
    min-width: 0;
}
.isolation-item strong {
    font-size: var(--text-xs);
}
.isolation-item .muted {
    font-size: var(--text-xs);
}

/* Compact instance management, using the existing theme and spacing system. */
.page-head {
    margin-bottom: 0;
}
/* 标题行两端对齐：左边标题+副标题，右边「导入实例」（同 ProjectionsView recording-heading） */
.game-heading {
    display: flex;
    flex-direction: row;
    text-align: left;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    flex-wrap: wrap;
}
.page-sub {
    margin-bottom: 0;
}
.folder-manager {
    padding: 12px 16px;
    gap: 8px;
    border: 0;
    box-shadow: none;
    background: color-mix(in srgb, var(--card-solid, var(--card)) 75%, transparent);
}
.folder-manager-main {
    flex-direction: row;
    align-items: center;
    gap: 16px;
}
.folder-select-wrap {
    display: grid;
    flex: 1;
    grid-template-columns: auto minmax(160px, 320px) minmax(60px, 1fr);
    align-items: center;
    gap: 12px;
}
.folder-current-path {
    max-width: 100%;
}
.folder-tools-trigger {
    flex-shrink: 0;
}
.folder-manager-actions {
    flex: initial;
    justify-content: flex-start;
    padding-top: 8px;
    border-top: 1px solid var(--border);
}
.folder-scan-error {
    margin: 0;
    white-space: normal;
    overflow-wrap: anywhere;
    font-size: 12px;
}
.installed-card {
    padding: 0 16px;
    border: 0;
    box-shadow: none;
    /* 实底（模糊只在 .shell 一层，见 App.vue） */
    background: var(--surface-solid);
    border-radius: var(--radius-md);
}
.installed-scope {
    padding: 12px 0;
    margin: 0;
    gap: 12px;
    flex-wrap: wrap;
}
.installed-scope > div:first-child {
    flex: initial;
    min-width: 0;
}
.installed-scope :deep(.select-menu-btn) {
    min-width: 160px;
    max-width: 260px;
}
.installed-search {
    flex: 1;
    min-width: 160px;
}
.installed-search input {
    width: 100%;
}
.scope-count {
    font-size: 12px;
    white-space: nowrap;
}
.installed-row {
    flex-wrap: nowrap;
    gap: 12px;
    padding: 12px 0;
    border-radius: 0;
    min-height: 80px;
}
.installed-row:hover,
.installed-row:focus-within {
    background: var(--hover);
}
.inst-names {
    flex: 1 1 auto;
    gap: 8px;
}
.inst-names .instance-name {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    white-space: normal;
    word-break: normal;
    overflow-wrap: normal;
    text-align: left;
    font: inherit;
    font-weight: 650;
    line-height: 1.4;
    padding: 0;
    border: 0;
    border-radius: 4px;
    background: none;
    color: var(--text);
    cursor: pointer;
}
.instance-name:hover {
    color: var(--accent);
}
.inst-names .instance-name:focus-visible {
    -webkit-line-clamp: unset;
}
.instance-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    color: var(--text-dim);
    font-size: 12px;
    line-height: 1.4;
}
.instance-meta > span {
    white-space: nowrap;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
}
.instance-meta > span.error {
    color: var(--danger);
    font-weight: 600;
}
.instance-meta > span + span::before {
    content: '·';
    margin-right: 10px;
    opacity: 0.5;
}
.instance-commands {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
}
.instance-commands .row-actions {
    gap: 8px;
}
.instance-more {
    min-width: 32px;
    padding: 0 8px;
}
.installed-launch {
    min-width: 78px;
}
/* 行 hover 统一规则（2026-11-14 用户拍板修正）：行 hover = 操作区**整组苏醒**——
 * 三颗按钮一起明显提亮（背景 card-2 + 边框 border-strong + 文字变亮），不做位移；
 * 「只有启动亮」的孤立反馈已废除：主操作的 accent 点亮只发生在
 * 指向启动按钮本身时（下方 :hover 规则），行 hover 不再单独点亮启动。
 * 选择器兼容两种结构：容器 .row-actions > .btn，以及失败行直接挂按钮的 .row-actions。 */
.installed-row:hover :is(.row-actions .btn, button.row-actions):not(:disabled),
.installed-row:focus-within :is(.row-actions .btn, button.row-actions):not(:disabled) {
    background: var(--card-2);
    border-color: var(--border-strong);
    color: var(--text);
}
.installed-row
    :is(.row-actions .btn, button.row-actions).installed-launch:hover:not(:disabled) {
    color: var(--on-accent);
    background: var(--accent-grad);
    border-color: transparent;
}
.page button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
}
.fav-btn.on {
    color: var(--accent);
}
.instance-technical {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px;
    font-size: 12px;
    color: var(--text-dim);
    overflow-wrap: anywhere;
    border-bottom: 1px solid var(--border);
}
.instance-technical strong {
    color: var(--text);
}
@media (max-width: 1100px) {
    .folder-summary-note {
        display: none;
    }
    .folder-select-wrap {
        grid-template-columns: auto minmax(160px, 1fr);
    }
    .folder-current-path {
        grid-column: 1 / -1;
    }
    .installed-scope :deep(.select-menu-btn) {
        max-width: 220px;
    }
}
@media (max-width: 850px) {
    .folder-manager-main {
        align-items: flex-start;
        gap: 8px;
    }
    .folder-select-wrap {
        grid-template-columns: minmax(0, 1fr);
    }
    .folder-current-path {
        grid-column: auto;
    }
    .installed-row {
        display: grid;
        grid-template-columns: 28px 36px minmax(0, 1fr);
        gap: 8px;
    }
    .instance-commands {
        grid-column: 3;
        align-items: flex-start;
        flex-direction: row;
        flex-wrap: wrap;
    }
    .instance-commands .row-actions {
        margin-left: 0;
    }
    .installed-card {
        padding: 0 12px;
    }
    .scope-count {
        display: none;
    }
    .installed-search {
        flex-basis: 100%;
        order: 1;
    }
}
</style>
