<script setup lang="ts">
import SupplementalModsResult from './components/SupplementalModsResult.vue';
import Avatar from './components/Avatar.vue';
import { shouldReportGameCrash, signedExitCode } from '@shared/gameExit';
const isMac = window.kamucl.platform === 'darwin';
// Android：无窗口化概念，窗口三键（最小化/最大化/关闭）整组隐藏
const isAndroid = window.kamucl.platform === 'android';
import LaunchNotice from './components/LaunchNotice.vue';
import UiGlyph from './components/UiGlyph.vue';
import ConfirmModal from './components/ConfirmModal.vue';
import Minecraft2ShellWarningModal from './components/Minecraft2ShellWarningModal.vue';
import { pollTickets } from './voxlinkTickets';
import CreatorMotto from './components/CreatorMotto.vue';
import ModpackSupplement from './components/ModpackSupplement.vue';
import ImportProgressBar from './components/ImportProgressBar.vue';
import { instanceCenter, openInstanceCenter } from './instanceCenter';
import { loadExitNotices, clearNotices } from './store';
import { useNavigationBubble } from './composables/useNavigationBubble';
import { usePlatformUpdate } from './composables/usePlatformUpdate';
const { updateReadyMessage } = usePlatformUpdate();
import {
    computed,
    defineAsyncComponent,
    nextTick,
    onMounted,
    onUnmounted,
    provide,
    reactive,
    ref,
    watch
} from 'vue';
import { MASCOT_INTERACTIVE } from './mascotInteraction';
import type { Component } from 'vue';
import { backgroundImageEffect } from '@shared/appearancePolicy';
import { taskProgressPercent } from '@shared/taskProgress';
import {
    applyUpdate,
    cancelTask,
    errText,
    exportLaunchLogs,
    formatSpeed,
    getConfigStatus,
    getSettings,
    getSkinAvatar,
    installModpack,
    onGameDirDone,
    onInstallDone,
    onLaunchLog,
    onLaunchState,
    onMinecraft2ShellAlert,
    onProgress,
    onTaskDone,
    onUpdatePrompt,
    onUpdateReady,
    onUpdateSlowHint,
    pauseTask,
    probeModpack,
    probeImport,
    resetSettingsToDefaults,
    resumeTask,
    selectFile,
    skipUpdateVersion,
    startUpdateDownload
} from './api';
import type { ReleaseInfo } from '@shared/types';

/** app:readClipboard 不在 api.ts 合同面里（原版无此通道，Tauri 文本拖拽等价物专用） */
const readClipboardText = () => window.kamucl.invoke('app:readClipboard') as Promise<string>;
import { QQ_GROUP_NUMBER } from '@shared/branding';
import UpdateModal from './components/UpdateModal.vue';
import {
    applyLaunchState,
    dismissTask,
    enterEditMode,
    exitEditMode,
    finalizeTask,
    markNoticesRead,
    recordLastPlayed,
    refreshAccounts,
    refreshInstalled,
    resetProgressMono,
    stageLabel,
    store,
    toast,
    upsertTaskProgress
} from './store';
import type { ViewName } from './store';
import type {
    CustomTheme,
    ModpackInfo,
    ThemeName,
    WorldImportInfo,
    YggdrasilProviderInput
} from '@shared/types';
import { DEFAULT_CUSTOM_THEME, THEME_PRESETS } from '@shared/types';
import { colorContrast, readableCustomColors } from '@shared/themeContrast';
import { managedImageUrl } from './managedAssets';
import { renderSkinHead } from './skin-render';
import { skinRevision } from './skinRevision';
import Toasts from './components/Toasts.vue';
import { installVisualDesign, appearancePreview, designStageReady } from './visualDesign';
import EditPanel from './components/EditPanel.vue';
import { waitForBootTasks, sealBootTasks } from './bootTasks';
import { acceptsImportDrag, showsImportOverlay } from '@shared/dropIntent';
import { updateNotes, latestUpdateNote } from '@shared/updateNotes';
import HomeView from './views/HomeView.vue';
import ModernHome from './components/ModernHome.vue';
import ModernVersions from './components/ModernVersions.vue';
// 非首屏视图全部懒加载：首屏只打包/挂载 HomeView，其余视图拆独立 chunk 按需拉取
// （渲染层常驻内存大头之一；配合 memTrim/idleTrim 的静默瘦身）。
const InstanceCenter = defineAsyncComponent(() => import('./components/InstanceCenter.vue'));
const GameView = defineAsyncComponent(() => import('./views/GameView.vue'));
const ModsView = defineAsyncComponent(() => import('./views/ModsView.vue'));
const RecordingsView = defineAsyncComponent(() => import('./views/RecordingsView.vue'));
const ScreenshotsView = defineAsyncComponent(() => import('./views/ScreenshotsView.vue'));
const ProjectionsView = defineAsyncComponent(() => import('./views/ProjectionsView.vue'));
const SeedMapView = defineAsyncComponent(() => import('./views/SeedMapView.vue'));
const WorldMapView = defineAsyncComponent(() => import('./views/WorldMapView.vue'));
const MascotStage = defineAsyncComponent(() => import('./components/MascotStage.vue'));
const mascotOpen = ref(false);
const mascotReady = ref(false);
const mascotBusy = ref(false);
const mascotSoftware = ref(false);
// Give the active logo interaction priority over decorative skin previews.
provide(
    MASCOT_INTERACTIVE,
    computed(() => mascotOpen.value && (!mascotReady.value || mascotBusy.value))
);
const mascotRef = ref<{ flush: () => Promise<void> }>();
const mascotKeyboard = ref(false);
function openMascots(event: MouseEvent) {
    if (mascotOpen.value) return;
    mascotKeyboard.value = event.detail === 0;
    mascotReady.value = false;
    mascotSoftware.value = false;
    mascotOpen.value = true;
}
function closeMascots() {
    mascotOpen.value = false;
    mascotBusy.value = false;
    void nextTick(() => document.querySelector<HTMLButtonElement>('.brand-avatar')?.focus());
}
const PacksView = defineAsyncComponent(() => import('./views/PacksView.vue'));
const ShadersView = defineAsyncComponent(() => import('./views/ShadersView.vue'));
const SkinsView = defineAsyncComponent(() => import('./views/SkinsView.vue'));
const CommunityView = defineAsyncComponent(() => import('./views/CommunityView.vue'));
const ServersView = defineAsyncComponent(() => import('./views/ServersView.vue'));
const FriendConnectView = defineAsyncComponent(() => import('./views/FriendConnectView.vue'));
const FeedbackView = defineAsyncComponent(() => import('./views/FeedbackView.vue'));
const SettingsView = defineAsyncComponent(() => import('./views/SettingsView.vue'));
const AccountsView = defineAsyncComponent(() => import('./views/AccountsView.vue'));
import brandHead from './assets/splash-face.png';
// 左上角图标：设置驱动（default=内置图 / account=当前账号皮肤 / custom=受管自定义头图）
const brandFaceSrc = ref(brandHead);
/**
 * 眼神归位动画进行中：先把左上角头像藏起来。
 * 动画的最后一段正是"缩到这个位置"，如果这里先显示，会同时看到两个头像；
 * 闪屏关闭（boot:finished）后再露出来，就是无缝接上。
 */
const brandFacePending = ref(false);
let brandFaceGen = 0;
/** 换图前先解码，避免 <img> 短暂空白造成"闪一下"。 */
async function setBrandFaceNext(next: string) {
    if (next === brandFaceSrc.value) return;
    try {
        const probe = new Image();
        probe.src = next;
        await probe.decode().catch(() => undefined);
    } catch {
        /* 解码失败也照样换，交给 <img> 自己的兜底 */
    }
    brandFaceSrc.value = next;
}
async function refreshBrandFace() {
    const request = ++brandFaceGen;
    // 眼神归位是一条连贯动画（中央 → 左上角），开屏与界面图标必须是同一个形象，
    // 所以直接跟开屏头像；像素碎块与界面无关，仍用独立的 logoFace*。
    const linked = store.settings?.splashAnimation === 'gaze';
    const source = linked
        ? (store.settings?.splashFaceSource ?? 'default')
        : (store.settings?.logoFaceSource ?? 'default');
    const path = linked
        ? (store.settings?.splashFacePath ?? '')
        : (store.settings?.logoFacePath ?? '');
    if (source === 'custom') {
        await setBrandFaceNext(path ? managedImageUrl(path) : brandHead);
        return;
    }
    if (source === 'account') {
        const account = store.selectedAccount;
        if (!account) {
            await setBrandFaceNext(brandHead);
            return;
        }
        const data = await getSkinAvatar(account.id).catch(() => null);
        if (request !== brandFaceGen) return;
        const rendered = data ? await renderSkinHead(data, 256) : '';
        if (rendered) {
            await setBrandFaceNext(rendered);
            const path = await window.kamucl
                .invoke('appearance:saveFaceImage', rendered, 'account')
                .catch(() => '');
            if (
                request === brandFaceGen &&
                path &&
                store.settings?.splashFaceSource === 'account' &&
                store.settings.splashFacePath !== path
            )
                store.settings = { ...store.settings, splashFacePath: path as string };
        } else await setBrandFaceNext(brandHead);
        return;
    }
    await setBrandFaceNext(brandHead);
}
watch(
    [
        () => store.settings?.logoFaceSource,
        () => store.settings?.logoFacePath,
        () => store.settings?.splashFaceSource,
        () => store.settings?.splashFacePath,
        () => store.settings?.splashAnimation,
        () => store.selectedAccount?.id,
        skinRevision
    ],
    () => void refreshBrandFace(),
    { immediate: true }
);

// Vite 的全局 define 在 script 中解析；模板直接访问会被 Vue 当作组件实例字段。
const appVersion = __APP_VERSION__;
import ModDropModal from './components/ModDropModal.vue';
import ModernDock from './components/ModernDock.vue';
import appIcon from '../app-icon-1024.png';
import WorldImportModal from './components/WorldImportModal.vue';

const viewMap: Record<ViewName, Component> = {
    home: ModernHome,
    game: ModernVersions,
    'game-download': GameView,
    mods: ModsView,
    packs: PacksView,
    recordings: RecordingsView,
    screenshots: ScreenshotsView,
    projections: ProjectionsView,
    seedmap: SeedMapView,
    worldmap: WorldMapView,
    shaders: ShadersView,
    skins: SkinsView,
    community: CommunityView,
    servers: ServersView,
    friends: FriendConnectView,
    feedback: FeedbackView,
    settings: SettingsView,
    accounts: AccountsView
};

const currentComponent = computed(() => viewMap[store.currentView]);

/** 导航分组：顶级入口收敛成 4 组，组间插分组标题（对齐 PCL 的显式分节） */
type NavGroup = 'start' | 'content' | 'social' | 'system';
const navGroupLabels: Record<NavGroup, string> = {
    start: '启动',
    content: '内容',
    social: '联机',
    system: '系统'
};
const navItems: Array<{ key: ViewName; label: string; icon: string; group: NavGroup }> = [
    {
        key: 'home',
        label: '首页',
        group: 'start',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V21h14V9.5"/><path d="M9 21v-6h6v6"/></svg>'
    },
    {
        key: 'game',
        label: '游戏版本',
        group: 'start',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="7" width="20" height="11" rx="5.5"/><path d="M7.5 10.8v3.4M5.8 12.5h3.4"/><circle cx="15.6" cy="11.9" r="0.6" fill="currentColor" stroke="none"/><circle cx="18" cy="13.6" r="0.6" fill="currentColor" stroke="none"/></svg>'
    },
    {
        key: 'community',
        label: '社区资源',
        group: 'content',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a13.5 13.5 0 0 1 0 18"/><path d="M12 3a13.5 13.5 0 0 0 0 18"/></svg>'
    },
    {
        key: 'skins',
        label: '皮肤',
        group: 'content',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 4-6 3 2 5 3-1v9h8v-9l3 1 2-5-6-3a3 3 0 0 1-6 0Z"/></svg>'
    },
    {
        key: 'friends',
        label: '联机',
        group: 'social',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="8" cy="8" r="3"/><path d="M2 21v-3a6 6 0 0 1 12 0v3M16 5a3 3 0 0 1 0 6M18 15a5 5 0 0 1 4 5"/></svg>'
    },
    {
        key: 'feedback',
        label: '反馈与建议',
        group: 'system',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 11.5a8.4 8.4 0 0 1-9 8.4 8.9 8.9 0 0 1-3.8-.8L3 20l1-4.5a8.2 8.2 0 0 1-1-4 8.4 8.4 0 0 1 8.5-8.5A8.4 8.4 0 0 1 21 11.5Z"/><path d="M9 10.5h6M9 14h4"/></svg>'
    },
    {
        key: 'settings',
        label: '设置',
        group: 'system',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06-.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06-.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/></svg>'
    }
];

/** 导航渲染顺序：把「资源管理」组插在「游戏版本」之后、其它内容项之前 */
const navGroupOrder: NavGroup[] = ['start', 'content', 'social', 'system'];

/** 内容组渲染序列：资源管理组排在本组最前，其余项按 navItems 顺序 */
type NavEntry = { kind: 'item'; item: (typeof navItems)[number] } | { kind: 'resources' };
const navEntries = computed<Array<{ group: NavGroup; entries: NavEntry[] }>>(() =>
    navGroupOrder
        .map((group) => {
            const items = visibleNavItems.value.filter((n) => n.group === group);
            const entries: NavEntry[] = [];
            if (group === 'content' && !isFeatureOff('resources'))
                entries.push({ kind: 'resources' });
            entries.push(...items.map((item) => ({ kind: 'item' as const, item })));
            return { group, entries };
        })
        .filter((section) => section.entries.length > 0)
);

/** 功能禁用判定 */
const isFeatureOff = (key: string): boolean =>
    (store.settings?.disabledFeatures ?? []).includes(key);

/** Android：联机（VoxLink 引擎仅 Windows）在移动端不可用，导航整组隐藏 */
const MOBILE_HIDDEN_NAV: readonly string[] = isAndroid ? ['friends'] : [];

/** 过滤禁用功能后的主导航 */
const visibleNavItems = computed(() =>
    navItems.filter((n) => !isFeatureOff(n.key) && !MOBILE_HIDDEN_NAV.includes(n.key))
);

/** 过滤禁用功能后的资源管理子项 */
const visibleResourceSubItems = computed(() =>
    resourceSubItems.filter((s) => !isFeatureOff(s.key))
);

/** 资源管理子级菜单（模组/资源包/光影包），按游戏版本管理对应目录 */
const resourceSubItems: Array<{ key: ViewName; label: string; icon: string }> = [
    {
        key: 'mods',
        label: '模组',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 8 12 3 3 8v8l9 5 9-5Z"/><path d="m3 8 9 5 9-5"/><path d="M12 13v8"/></svg>'
    },
    {
        key: 'packs',
        label: '资源包',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/></svg>'
    },
    {
        key: 'shaders',
        label: '光影包',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/></svg>'
    },

    {
        key: 'recordings',
        label: '录像',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="5" width="14" height="14" rx="3"/><path d="m17 10 4-3v10l-4-3"/></svg>'
    },
    {
        key: 'screenshots',
        label: '截图',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3l-2.5-3Z"/><circle cx="12" cy="13" r="3"/></svg>'
    },
    {
        key: 'projections',
        label: '投影',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="m12 3 9 5v8l-9 5-9-5V8zM3 8l9 5 9-5M12 13v8"/></svg>'
    },
    {
        key: 'seedmap',
        label: '种子地图',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="m16.24 7.76-1.804 5.411a2 2 0 0 1-1.265 1.265L7.76 16.24l1.804-5.411a2 2 0 0 1 1.265-1.265z"/></svg>'
    },
    {
        key: 'worldmap',
        label: '世界地图',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 4 3 6v14l6-2 6 2 6-2V4l-6 2-6-2Z"/><path d="M9 4v14M15 6v14"/></svg>'
    },
    {
        key: 'servers',
        label: '服务器',
        icon: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5h.01M7 16.5h.01"/></svg>'
    }
];

/** 资源管理组是否展开（默认折叠；当前在其中任一子页时强制展开高亮） */
const resourceExpanded = ref(localStorage.getItem('kamucl.resourceExpanded') === 'true');
watch(resourceExpanded, (value) => localStorage.setItem('kamucl.resourceExpanded', String(value)));
const inResourceGroup = computed(() =>
    [
        'mods',
        'packs',
        'shaders',
        'servers',
        'recordings',
        'screenshots',
        'projections',
        'seedmap',
        'worldmap'
    ].includes(store.currentView)
);

// Route timings also respect the OS preference when Vue uses explicit timeout fallback.
const motionQuery = window.matchMedia('(prefers-reduced-motion: reduce)');
const systemMotion = ref(motionQuery.matches);
const reducedMotion = computed(() => systemMotion.value || store.settings?.reduceMotion === true);
watch(
    reducedMotion,
    (value) => {
        document.documentElement.dataset.motion = value ? 'reduced' : 'full';
    },
    { immediate: true }
);
document.addEventListener('visibilitychange', () => {
    document.documentElement.dataset.visibility = document.hidden ? 'hidden' : 'visible';
});
const onMotionChange = () => {
    systemMotion.value = motionQuery.matches;
};
const {
    navEl,
    bubbleStyle,
    selectionStyle,
    retarget: retargetNav,
    reset: resetNav,
    focusOut: navFocusOut,
    measure: measureNav
} = useNavigationBubble(
    computed(() => store.currentView),
    computed(() => [
        resourceExpanded.value,
        inResourceGroup.value,
        visibleNavItems.value,
        visibleResourceSubItems.value
    ])
);

type NavigationHighlightStyle = {
    transform: string;
    width: string;
    height: string;
    opacity: number;
};

/** Keep the measured geometry in transform space so navigation never tweens width/height. */
function navigationHighlightStyle(style: NavigationHighlightStyle) {
    const baseWidth = navEl.value?.clientWidth ?? 0;
    const baseHeight = navEl.value?.querySelector<HTMLElement>('.nav-item')?.offsetHeight ?? 0;
    const scaleX = baseWidth > 0 ? Number.parseFloat(style.width) / baseWidth : 0;
    const scaleY = baseHeight > 0 ? Number.parseFloat(style.height) / baseHeight : 0;
    return {
        transform: `${style.transform} scale(${scaleX}, ${scaleY})`,
        opacity: style.opacity
    };
}
const navBubbleStyle = computed(() => navigationHighlightStyle(bubbleStyle.value));
const navSelectionStyle = computed(() => navigationHighlightStyle(selectionStyle.value));

/** 关闭启动器不影响游戏：游戏在跑时点关闭先提示一次，再真正关闭 */
let closeHintShown = false;
const win = async (action: 'minimize' | 'maximize' | 'close') => {
    if (action === 'close' && mascotRef.value) {
        try {
            await mascotRef.value.flush();
        } catch (error) {
            toast('互动次数尚未保存：' + errText(error), 'error');
            return;
        }
    }
    if (action === 'close' && store.launchState?.status === 'running' && !closeHintShown) {
        closeHintShown = true;
        toast('关闭启动器不影响游戏，游戏继续运行', 'info');
        setTimeout(() => window.kamucl.send('window:close'), 1300);
        return;
    }
    window.kamucl.send(`window:${action}`);
};

// ---------------- 启动器自更新弹窗 ----------------
const updateModal = reactive<{
    open: boolean;
    release: ReleaseInfo | null;
    state: 'found' | 'downloading' | 'done';
    taskId: string;
    slowHint: boolean;
    rollback: boolean;
}>({ open: false, release: null, state: 'found', taskId: '', slowHint: false, rollback: false });

/** 内测群号：设置覆盖优先，默认 shared/branding 常量 */
const qqGroup = computed(() => store.settings?.qqGroupNumber?.trim() || QQ_GROUP_NUMBER);

/** 更新下载任务进度（从下载中心任务列表取，含速度） */
const updateTask = computed(() => store.tasks.find((t) => t.id === updateModal.taskId));
const updatePercent = computed(() => updateTask.value?.progress ?? 0);
const updateSpeedText = computed(() =>
    updateTask.value?.speed ? formatSpeed(updateTask.value.speed) : ''
);

function openUpdateModal(release: ReleaseInfo, rollback = false) {
    updateModal.release = release;
    updateModal.state = 'found';
    updateModal.taskId = '';
    updateModal.slowHint = false;
    updateModal.rollback = rollback;
    updateModal.open = true;
}
/** 用户主动点顶栏提示：这时才开弹窗，并清掉红点（本会话不再提示） */
function openAvailableUpdate() {
    const release = store.availableUpdate;
    if (!release) return;
    store.availableUpdate = null;
    openUpdateModal(release, false);
}
/**
 * 「自动安装更新」开启时的静默下载：检测到新版直接在后台拉包，不弹窗。
 * 进度仍进下载中心；装好后再由 event:updateReady 提示一次。
 * 关掉这个开关（autoUpdate === false）就只亮红点，等玩家自己决定。
 */
let autoDownloadStarted = '';
async function autoDownloadIfEnabled(release: ReleaseInfo) {
    if (store.settings?.autoUpdate === false) return;
    if (!canAutoUpdate) return; // 非 Windows 无法应用内替换，静默下载没有意义
    if (!release.version || autoDownloadStarted === release.version) return;
    if (updateModal.open) return; // 玩家正在手动更新，别抢
    autoDownloadStarted = release.version;
    try {
        // 复用 update:start 的竞速下载；taskId 交给下载中心展示即可
        await startUpdateDownload(release, 'upgrade');
    } catch {
        // 静默路径失败不打扰：红点还在，玩家点开弹窗可以自己重试
        autoDownloadStarted = '';
    }
}
/** 应用内替换仅 Windows 便携版；macOS/Linux 弹窗按钮指向发布页 */
const canAutoUpdate = window.kamucl.platform === 'win32';
function onUpdateOpenReleases() {
    // 跟随 updateSource 设置：仅 GitHub 档（含旧值 direct）给 GitHub，其余（auto/gitee）给 Gitee
    const updateSource = store.settings?.updateSource as string | undefined;
    const url =
        updateSource === 'github' || updateSource === 'direct'
            ? 'https://github.com/AUGUHDAR/WUHUICL/releases/latest'
            : 'https://gitee.com/AUGUHDAR/WUHUICL/releases';
    window.open(url, '_blank');
    updateModal.open = false;
}
// 设置页手动检查/任意页面写入 store.updatePrompt → 统一在此打开弹窗
watch(
    () => store.updatePrompt,
    (req) => {
        if (req) {
            openUpdateModal(req.release, req.rollback);
            store.updatePrompt = null;
        }
    }
);

async function onUpdateNow() {
    const release = updateModal.release;
    if (!release) return;
    try {
        const { taskId } = await startUpdateDownload(
            release,
            updateModal.rollback ? 'rollback' : 'upgrade'
        );
        updateModal.taskId = taskId;
        updateModal.state = 'downloading';
    } catch (e) {
        toast('启动更新下载失败：' + errText(e), 'error');
        updateModal.open = false;
    }
}
function onUpdateLater() {
    updateModal.open = false;
}
async function onUpdateSkip() {
    const release = updateModal.release;
    updateModal.open = false;
    if (!release) return;
    try {
        await skipUpdateVersion(release.version);
        store.settings = { ...store.settings!, skipUpdateVersion: release.version };
        toast(`已跳过 v${release.version}，下个版本再提醒`, 'info');
    } catch (e) {
        toast('保存失败：' + errText(e), 'error');
    }
}
async function onUpdateCancelDownload() {
    if (updateModal.taskId) await cancelTask(updateModal.taskId);
    updateModal.open = false;
}
async function onUpdateInstallNow() {
    const release = updateModal.release;
    if (!release) return;
    try {
        await applyUpdate(release);
        updateModal.open = false;
        toast(updateReadyMessage(), 'success');
    } catch (e) {
        toast('安装更新失败：' + errText(e), 'error');
        updateModal.open = false;
    }
}

// 配置文件版本不兼容（回退后旧版读到新版配置）：继续尝试 / 重置设置
const configMismatch = ref(false);
async function checkConfigStatus() {
    try {
        const s = await getConfigStatus();
        if (s.mismatch === 'newer') configMismatch.value = true;
    } catch {
        /* 检查失败不打扰 */
    }
}
async function onConfigReset() {
    try {
        await resetSettingsToDefaults();
        configMismatch.value = false;
        toast('设置已重置为默认值（原配置已备份）', 'success');
        setTimeout(() => location.reload(), 800);
    } catch (e) {
        toast('重置失败：' + errText(e), 'error');
    }
}

// 自绘标题栏中的返回按钮使用真实视图历史；不伪造“返回”入口。
const viewHistory = ref<ViewName[]>([]);
let navigatingBack = false;
watch(
    () => store.currentView,
    (next, previous) => {
        if (navigatingBack) {
            navigatingBack = false;
            return;
        }
        if (previous && previous !== next) {
            viewHistory.value = [...viewHistory.value.slice(-19), previous];
        }
    },
    { flush: 'sync' }
);
const canGoBack = computed(() => viewHistory.value.length > 0);
function goBack() {
    const target = viewHistory.value.at(-1);
    if (!target) return;
    viewHistory.value = viewHistory.value.slice(0, -1);
    navigatingBack = true;
    store.currentView = target;
}

// ---------------- 全局拖拽导入整合包 ----------------
const dragActive = ref(false);
/** 进入/离开子元素会成对触发 dragenter/dragleave，用计数器避免遮罩闪烁 */
let dragDepth = 0;
let internalDrag = false;
/** 最近一次 dragover 时间戳：浏览器对拖出窗口/异常手势会停发事件，超时兜底防覆盖层残留 */
let lastDragoverAt = 0;
let dragWatchdog: ReturnType<typeof setInterval> | null = null;
function endDrag() {
    internalDrag = false;
    dragDepth = 0;
    dragActive.value = false;
}

/** 覆盖层激活期间启动看门狗：1.5s 没有任何拖拽事件即强制复位 */
function startDragWatchdog() {
    stopDragWatchdog();
    lastDragoverAt = Date.now();
    dragWatchdog = setInterval(() => {
        if (dragActive.value && Date.now() - lastDragoverAt > 1500) endDrag();
    }, 400);
}
function stopDragWatchdog() {
    if (dragWatchdog) {
        clearInterval(dragWatchdog);
        dragWatchdog = null;
    }
}
watch(dragActive, (active) => (active ? startDragWatchdog() : stopDragWatchdog()));

const dragHasFiles = (e: DragEvent) => Array.from(e.dataTransfer?.types ?? []).includes('Files');
const dragHasProviderText = (e: DragEvent) => {
    const types = Array.from(e.dataTransfer?.types ?? []);
    return types.includes('text/plain') || types.includes('text/uri-list');
};
const dragHasSupportedData = (e: DragEvent) =>
    acceptsImportDrag(Array.from(e.dataTransfer?.types ?? []), internalDrag);
const looksLikeYggdrasilProvider = (value: string): boolean => {
    const text = value.trim();
    return (
        /^authlib-injector:yggdrasil-server:/i.test(text) ||
        /^https?:\/\//i.test(text) ||
        /^\{[\s\S]*\}$/i.test(text) ||
        /(?:api\s*root|yggdrasil(?:\s*server)?)\s*[:=]/i.test(text) ||
        /^[\w.-]+\.[a-z]{2,}(?:[/:][^\s]*)?$/i.test(text)
    );
};

const resourceDropPage = () =>
    ['mods', 'packs', 'shaders', 'projections', 'screenshots'].includes(store.currentView);
function onDragEnter(e: DragEvent) {
    if (store.editMode) {
        e.preventDefault();
        e.stopImmediatePropagation();
        endDrag();
        return;
    }
    if (resourceDropPage()) {
        if (dragHasFiles(e)) e.preventDefault();
        endDrag();
        return;
    }
    if (!dragHasSupportedData(e)) return;
    e.preventDefault();
    dragDepth++;
    dragActive.value = showsImportOverlay(Array.from(e.dataTransfer?.types ?? []), internalDrag);
    if (dragActive.value) {
        dlOpen.value = false;
        noticeOpen.value = false;
    }
}

function onDragOver(e: DragEvent) {
    if (store.editMode) {
        e.preventDefault();
        e.stopImmediatePropagation();
        endDrag();
        return;
    }
    if (resourceDropPage()) {
        if (dragHasFiles(e)) e.preventDefault();
        endDrag();
        return;
    }
    if (!dragHasSupportedData(e)) return;
    e.preventDefault(); // 必须 preventDefault 才允许 drop
    lastDragoverAt = Date.now();
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    dragActive.value = showsImportOverlay(Array.from(e.dataTransfer?.types ?? []), internalDrag);
}

function onDragLeave(e: DragEvent) {
    if (!dragHasSupportedData(e)) return;
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) dragActive.value = false;
}

function onDrop(e: DragEvent) {
    if (store.editMode) {
        e.preventDefault();
        e.stopImmediatePropagation();
        endDrag();
        return;
    }
    // MRPACK is unambiguously a whole pack, even on a local resource page.
    // Ordinary ZIP/JAR drops retain that page's existing batch import behavior.
    const mrpackDrop =
        dragHasFiles(e) &&
        Array.from(e.dataTransfer?.files ?? []).some((file) => /\.mrpack$/i.test(file.name));
    if (mrpackDrop) e.stopPropagation();
    if (resourceDropPage() && !mrpackDrop) {
        // 渲染工坊子页有自己的拖放导入（拖入 .litematic/.schem 直接渲染），
        // 捕获阶段放行，不走路面级导入。
        if ((e.target as Element | null)?.closest?.('.schematic-page')) {
            endDrag();
            return;
        }
        endDrag();
        e.preventDefault();
        e.stopPropagation();
        if (dragHasFiles(e)) {
            if (store.resourceDropHandler) store.resourceDropHandler(e);
            else toast('页面正在加载，请稍后再拖入', 'info');
        }
        return;
    }
    // 覆盖层复位先于一切判定：任何 drop 发生都意味着拖拽手势已结束
    dragDepth = 0;
    dragActive.value = false;
    if (!dragHasSupportedData(e)) return;
    e.preventDefault();
    dlOpen.value = false;
    noticeOpen.value = false;
    const dropped = Array.from(e.dataTransfer?.files ?? []);
    if (!dropped.length) {
        // 文本拖拽：wry 补丁把 OS 文本（皮肤站卡片 authlib URI 等）放进 text/plain。
        // 读不到再回退剪贴板（老版本 / 非文本的空 drop）。
        const text =
            e.dataTransfer?.getData('text/plain') || e.dataTransfer?.getData('text/uri-list') || '';
        if (text && text !== 'wuhuicl:text-drop') {
            if (looksLikeYggdrasilProvider(text)) {
                routeYggdrasilImport({ kind: 'text', value: text });
            } else {
                toast('拖入的内容不是皮肤站链接或受支持的文件', 'info');
            }
            return;
        }
        void routeTextDropViaClipboard();
        return;
    }
    const paths = dropped.map((f) => window.kamucl.getFilePath(f));
    const names = dropped.map((f) => f.name.toLowerCase());

    if (names.length === 1 && /\.(json|txt|url|yggdrasil)$/.test(names[0])) {
        routeYggdrasilImport({ kind: 'file', value: paths[0] });
        return;
    }

    // 单项拖入先按内容识别：.mrpack 始终优先，ZIP/文件夹可能是世界存档。
    if (names.length === 1) {
        void routeSingleImport(paths[0], names[0]);
        return;
    }
    // 全部为非压缩包扩展（.jar 或文件夹）→ MOD 拖入即装流程
    if (names.every((n) => !/\.(mrpack|zip)$/.test(n))) {
        modDrop.files = paths;
        modDrop.open = true;
        return;
    }
    toast('压缩包请一次导入一个文件；混合文件请分开拖入', 'error');
}

/** 纯文本拖入（Tauri 拿不到文本）：读剪贴板当拖拽内容，命中提供商特征就直接开探测框。
 * 走后端 Win32 直读——navigator.clipboard 在 WebView2 会弹系统权限框，拖拽流程里不能有。 */
async function routeTextDropViaClipboard() {
    let text = '';
    try {
        text = await readClipboardText();
    } catch {
        toast('无法读取剪贴板，请手动在账号页粘贴皮肤站链接', 'info');
        return;
    }
    if (looksLikeYggdrasilProvider(text)) {
        routeYggdrasilImport({ kind: 'text', value: text });
        toast('已按剪贴板内容识别皮肤站链接', 'success');
    } else {
        toast('拖入的文本不像是皮肤站链接；可在账号页手动粘贴添加', 'info');
    }
}

function routeYggdrasilImport(input: YggdrasilProviderInput) {
    store.pendingYggdrasilImport = input;
    store.currentView = 'accounts';
    void nextTick(() => {
        const pending = store.pendingYggdrasilImport;
        if (pending && store.yggdrasilImportHandler) {
            store.pendingYggdrasilImport = null;
            store.yggdrasilImportHandler(pending);
        }
    });
}

// ---------------- MOD 拖入即装 ----------------
const modDrop = reactive({ open: false, files: [] as string[] });

const worldModal = reactive({
    open: false,
    filePath: '',
    info: null as WorldImportInfo | null
});

let importProbeRevision = 0;
async function routeSingleImport(filePath: string, _displayName: string) {
    const revision = ++importProbeRevision;
    try {
        const result = await probeImport(filePath);
        if (revision !== importProbeRevision) return;
        if (result.kind === 'modpack') void startModpackImport(filePath, result.info);
        else if (result.kind === 'world')
            Object.assign(worldModal, { filePath, info: result.info, open: true });
        else if (result.kind === 'mod') Object.assign(modDrop, { files: [filePath], open: true });
        else {
            // 后端现在会把「为什么认不出来」带回来（如「无法识别的整合包格式（支持…）」）。
            // 原来读的是不存在的 message 字段，用户只看到一个空 toast。
            const detail =
                ('message' in result && result.message) ||
                '无法识别这个文件。支持整合包（.mrpack / .zip）、世界存档（.zip / 文件夹）与模组（.jar）。';
            toast(detail, 'error');
        }
    } catch (e) {
        if (revision === importProbeRevision) toast('导入识别失败：' + errText(e), 'error');
    }
}

// ---------------- 整合包导入（无确认弹窗，选完即后台装） ----------------
//
// 为什么不再有确认弹窗：
// 1. 弹窗是模态的，导入期间把整个界面锁住，用户想切页都不行——这就是「点了就卡住、
//    退不出去」的直接来源（probing 态还没有关闭按钮，ESC 也失效）。
// 2. 实例名/目标目录这些选项绝大多数人不会改，默认值（包内名 + 默认文件夹）本来就对。
//    真名重名时后端会自动加后缀，不需要用户决策。
//
// 现在的流程：probe（顶部显示进度条，页面可继续用）→ 立刻 installModpack（后台）→
// 进度走任务中心 + 页面顶部进度条 → 完成 toast。
// 对应 PCL 的 `Loader.Start` + `LoaderTaskbarAdd`（ModModpack.vb:360-364）。

/** 正在探测的包（探测阶段没有 taskId，用这个驱动顶部进度条的不确定态） */
const mpProbing = ref(false);
/** 探测阶段的提示文案（如「正在解析 xxx.mrpack」） */
const mpProbingText = ref('');

/** 默认目标游戏文件夹：默认文件夹 → 活动文件夹 → 旧字段 */
function defaultPackFolder(): string {
    return (
        store.settings?.folders.find((folder) => folder.isDefault)?.path ||
        store.settings?.activeFolder ||
        store.settings?.gameDir ||
        ''
    );
}

/** 是否有进行中的导入任务（决定内容区顶部进度条容器是否占位） */
const hasPackTasks = computed(() =>
    store.tasks.some(
        (t) =>
            t.title.includes('导入整合包') &&
            (t.status === 'running' || t.status === 'paused' || t.status === 'cancelling')
    )
);

/**
 * 导入整合包：探测 + 立刻后台安装，全程无模态。
 *
 * `knownInfo` 由 `import:probe` 给出时跳过二次探测（正常路径）。
 * 实例名取包内名（nameSource='inner'），重名由后端 `unique_instance_id` 自动加后缀。
 */
async function startModpackImport(filePath: string, knownInfo?: ModpackInfo) {
    if (!filePath) return;
    const displayName = filePath.split(/[\\/]/).pop() || filePath;
    mpProbing.value = true;
    mpProbingText.value = `正在解析 ${displayName}…`;
    try {
        const info = knownInfo ?? (await probeModpack(filePath));
        mpProbing.value = false;
        // 提示一句包信息，让用户确认「认对了」（不打断，只是 toast）
        toast(
            `开始导入「${info.innerName}」（MC ${info.mcVersion}${
                info.loader ? ` · ${info.loader}` : ''
            }，${info.fileCount} 个文件）`,
            'info'
        );
        await installModpack(filePath, {
            nameSource: 'inner',
            targetFolder: defaultPackFolder(),
            // 不需要确认：默认新建，重名自动加 -2 后缀
            conflictAction: 'new'
        });
    } catch (e) {
        const text = errText(e);
        toast(`导入失败：${text}`, 'error');
    } finally {
        mpProbing.value = false;
        mpProbingText.value = '';
    }
}

/** 顶栏「导入」与拖入文件共用内容识别。 */
async function onImportClick() {
    try {
        const p = await selectFile();
        if (p) void routeSingleImport(p, p.split(/[\\/]/).pop() ?? p);
    } catch (e) {
        toast('导入失败：' + errText(e), 'error');
    }
}

// ---------------- 通知中心 ----------------
const noticeOpen = ref(false);

function toggleNotices() {
    noticeOpen.value = !noticeOpen.value;
    if (noticeOpen.value) markNoticesRead();
}

// ---------------- 启动失败日志导出 ----------------
// reasons 为空时弹窗只显示一句通用文案；有诊断结果时列出具体原因（内存/Java/缺依赖…）
const launchFail = reactive<{
    open: boolean;
    title: string;
    text: string;
    reasons: { title: string; details: string[] }[];
    fixes: {
        id: string;
        title: string;
        detail: string;
        payload: Record<string, unknown>;
        risk: string;
    }[];
    fixing: string;
    exporting: boolean;
}>({ open: false, title: '', text: '', reasons: [], fixes: [], fixing: '', exporting: false });

/** caution 档修复的二次确认（会禁用 mod，需要用户明确点头） */
const crashFixConfirm = reactive<{
    open: boolean;
    busy: boolean;
    fix: {
        id: string;
        payload: Record<string, unknown>;
        risk: string;
        title: string;
        detail: string;
    } | null;
}>({ open: false, busy: false, fix: null });

/** 执行一条崩溃自愈修复（后端 crashfix:apply） */
async function applyCrashFix(fix: { id: string; payload: Record<string, unknown> }) {
    if (launchFail.fixing) return;
    launchFail.fixing = fix.id;
    try {
        const r = await window.kamucl.invoke(
            'crashfix:apply',
            fix.id,
            fix.payload,
            store.launchingVersionId ?? '',
            store.launchingFolder ?? ''
        );
        const text = (r as { text?: string })?.text ?? '已执行';
        toast(text, 'success');
        // 执行过一条后关掉弹窗：剩下的建议基于旧状态，继续点会与实际情况脱节
        launchFail.open = false;
        void refreshInstalled().catch(() => undefined);
    } catch (e) {
        toast(errText(e), 'error');
    } finally {
        launchFail.fixing = '';
    }
}

/** caution 档（会禁用 mod）先弹确认；safe 档直接执行 */
function onApplyCrashFix(fix: {
    id: string;
    payload: Record<string, unknown>;
    risk: string;
    title: string;
    detail: string;
}) {
    if (fix.risk === 'caution') {
        crashFixConfirm.fix = fix;
        crashFixConfirm.open = true;
        return;
    }
    void applyCrashFix(fix);
}

async function confirmCrashFixApply() {
    const fix = crashFixConfirm.fix;
    if (!fix) return;
    crashFixConfirm.busy = true;
    try {
        await applyCrashFix(fix);
    } finally {
        crashFixConfirm.busy = false;
        crashFixConfirm.open = false;
        crashFixConfirm.fix = null;
    }
}

async function onExportLogs() {
    if (launchFail.exporting) return;
    launchFail.exporting = true;
    try {
        const p = await exportLaunchLogs(store.launchingVersionId, store.launchingFolder);
        if (p) {
            toast(`错误日志已导出：${p}`, 'success');
            launchFail.open = false;
        }
    } catch (e) {
        toast('导出失败：' + errText(e), 'error');
    } finally {
        launchFail.exporting = false;
    }
}

// ---------------- 下载中心 ----------------
const dlOpen = ref(false);
const notesOpen = ref(false);

/** 顶栏空白处点击关闭已展开的下拉面板（顶栏是 -webkit-app-region:drag 拖拽区，点击不会落到下拉遮罩上） */
function onTopbarPointerDown(event: PointerEvent) {
    const target = event.target as HTMLElement;
    if (!target.closest('button, input, select, textarea, a, [role="button"]')) closeTopDropdowns();
}
function closeTopDropdowns() {
    noticeOpen.value = false;
    dlOpen.value = false;
    notesOpen.value = false;
}
/** 操作习惯：下拉打开后点击面板与触发按钮之外的任意位置即关闭（全屏遮罩之外的兜底） */
function onGlobalPointerDown(event: PointerEvent) {
    if (!noticeOpen.value && !dlOpen.value && !notesOpen.value) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest?.('.notice-panel, .dl-toggle, [title="通知"]')) return;
    if (noticeOpen.value && target?.closest?.('.sidebar-health')) return;
    if (notesOpen.value && target?.closest?.('[aria-controls="update-notes-panel"]')) return;
    closeTopDropdowns();
}
const activeTaskCount = computed(
    () =>
        store.tasks.filter(
            (t) => t.status === 'running' || t.status === 'paused' || t.status === 'cancelling'
        ).length
);
const launcherHealth = computed(() => {
    if (store.launchState?.status === 'error') {
        return { tone: 'error', text: '最近启动出现异常' };
    }
    if (activeTaskCount.value) {
        return { tone: 'busy', text: `${activeTaskCount.value} 项后台任务进行中` };
    }
    return { tone: 'ok', text: '全部系统运行正常' };
});

async function onPauseTask(id: string) {
    const task = store.tasks.find((t) => t.id === id);
    if (!task || task.status !== 'running') return;
    try {
        if (await pauseTask(id)) task.status = 'paused';
    } catch (e) {
        toast('暂停失败：' + errText(e), 'error');
    }
}

async function onResumeTask(id: string) {
    const task = store.tasks.find((t) => t.id === id);
    if (!task || task.status !== 'paused') return;
    try {
        if (await resumeTask(id)) task.status = 'running';
    } catch (e) {
        toast('恢复失败：' + errText(e), 'error');
    }
}

async function onCancelTask(id: string) {
    const task = store.tasks.find((t) => t.id === id);
    if (!task || (task.status !== 'running' && task.status !== 'paused')) return;
    task.status = 'cancelling';
    try {
        const found = await cancelTask(id);
        if (!found) {
            finalizeTask({ taskId: id, ok: false, cancelled: true, error: '任务已结束' });
            toast('任务已结束或不存在', 'info');
        }
    } catch (e) {
        toast('取消失败：' + errText(e), 'error');
    }
}

/** 任务副标题：阶段标签与进度文本重复时只显示一次 */
function taskSubText(t: { stage: string; text: string }): string {
    if (t.stage === 'parallel') return '';
    const label = stageLabel(t.stage);
    return t.text.startsWith(label) ? t.text : `${label} · ${t.text}`;
}

function taskEtaText(seconds?: number): string {
    if (seconds == null || !Number.isFinite(seconds) || seconds <= 3) return '';
    if (seconds >= 3600) return ` · 本阶段约剩 ${Math.ceil(seconds / 3600)}h`;
    if (seconds >= 60) return ` · 本阶段约剩 ${Math.ceil(seconds / 60)}min`;
    return ` · 本阶段约剩 ${Math.round(seconds)}s`;
}

function fmtNoticeTime(ts: number): string {
    const d = new Date(ts);
    const hm = `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
    const today = new Date().toDateString() === d.toDateString();
    return today ? hm : `${d.getMonth() + 1}/${d.getDate()} ${hm}`;
}

const failedBackground = ref('');

/** 背景图列表：多图自动切换用 images；否则回退单张 image */
const bgImages = computed(() => {
    const bg = appearancePreview.value?.background;
    if (!bg || bg.mode !== 'image') return [] as string[];
    return bg.images?.length ? bg.images : bg.image ? [bg.image] : [];
});
const BG_INDEX_KEY = 'kamucl:bg-last-index';
const currentBgIndex = ref(0);
/** 本次会话里探测失败的背景图（文件被删/损坏）。只影响选择，不写回设置。 */
const brokenBgImages = ref(new Set<string>());
const currentBgImage = computed(() => {
    const list = bgImages.value;
    if (!list.length) return '';
    const start = ((currentBgIndex.value % list.length) + list.length) % list.length;
    const broken = brokenBgImages.value;
    // 坏图自动让位：从当前位向后找第一张可用的；全部坏掉才回落到主题背景
    for (let step = 0; step < list.length; step++) {
        const candidate = list[(start + step) % list.length];
        if (!broken.has(candidate)) return candidate;
    }
    return '';
});

/** 切换到下一张背景图（按顺序/随机）；off 模式不切换 */
function switchBackground() {
    const list = bgImages.value;
    const mode = appearancePreview.value?.background.switchMode ?? 'off';
    if (mode === 'off' || list.length < 2) return;
    if (mode === 'random') {
        let next = currentBgIndex.value;
        while (next === currentBgIndex.value) next = Math.floor(Math.random() * list.length);
        currentBgIndex.value = next;
    } else {
        currentBgIndex.value = (currentBgIndex.value + 1) % list.length;
    }
    localStorage.setItem(BG_INDEX_KEY, String(currentBgIndex.value));
}

/** 定时器间隔：非法值（NaN/0/负数）会让 setInterval 退化成 0ms 疯狂轮换，必须兜底 */
function bgIntervalMs(): number {
    const raw = Number(appearancePreview.value?.background.switchIntervalSec ?? 300);
    const sec = Number.isFinite(raw) ? Math.max(30, Math.min(86400, raw)) : 300;
    return sec * 1000;
}

let bgSwitchTimer: ReturnType<typeof setInterval> | undefined;
function armBgSwitchTimer() {
    clearInterval(bgSwitchTimer);
    bgSwitchTimer = undefined;
    const bg = appearancePreview.value?.background;
    const mode = bg?.switchMode ?? 'off';
    if (bg?.mode !== 'image' || mode === 'off' || bgImages.value.length < 2) return;
    // document.hidden 时跳过切换：页面不可见即暂停轮换，回到前台后下一拍继续
    bgSwitchTimer = setInterval(() => {
        if (document.hidden) return;
        switchBackground();
    }, bgIntervalMs());
}

watch(
    () => [appearancePreview.value?.background.mode, currentBgImage.value] as const,
    ([mode, imagePath]) => {
        failedBackground.value = '';
        if (mode !== 'image' || !imagePath) return;
        const probe = new Image();
        probe.onload = () => {
            // 之前失败过的图恢复可用时解除标记，让它能重新参与轮换
            if (brokenBgImages.value.has(imagePath)) {
                const next = new Set(brokenBgImages.value);
                next.delete(imagePath);
                brokenBgImages.value = next;
            }
            if (currentBgImage.value === imagePath) failedBackground.value = '';
        };
        probe.onerror = () => {
            if (currentBgImage.value !== imagePath) return;
            // 标记为坏图并前进一位，下一张自动顶上；只有全都坏掉才回退主题背景
            const next = new Set(brokenBgImages.value);
            next.add(imagePath);
            brokenBgImages.value = next;
            failedBackground.value = imagePath;
            const remaining = bgImages.value.filter((p) => !next.has(p));
            if (remaining.length) {
                currentBgIndex.value = (currentBgIndex.value + 1) % bgImages.value.length;
                toast('有一张背景图无法读取，已自动跳到下一张', 'info');
            } else {
                toast('自定义背景不可用，已回退到主题默认背景', 'error');
            }
        };
        probe.src = managedImageUrl(imagePath);
    },
    { immediate: true }
);

// 切换策略/图片列表变化时重排定时器；图片被删除导致越界时收敛索引
watch(
    [
        () => appearancePreview.value?.background.switchMode,
        () => appearancePreview.value?.background.switchIntervalSec,
        bgImages
    ],
    () => {
        if (currentBgIndex.value >= bgImages.value.length) currentBgIndex.value = 0;
        // 列表变了就清空坏图标记：用户可能刚换过文件，重新探测一次
        if (brokenBgImages.value.size) {
            const alive = new Set(bgImages.value);
            const next = new Set([...brokenBgImages.value].filter((p) => alive.has(p)));
            if (next.size !== brokenBgImages.value.size) brokenBgImages.value = next;
        }
        armBgSwitchTimer();
    }
);

/**
 * 用户显式选择的个性化背景层。默认不生成内部壁纸：桌面透视由透明
 * BrowserWindow + Windows DWM Acrylic 提供。
 */
const bgStyle = computed(() => {
    const bg = appearancePreview.value?.background;
    if (!bg || bg.mode === 'none') return null;
    if (bg.mode === 'color') {
        return {
            background: bg.color,
            opacity: String(bg.opacity)
        };
    }
    if (
        bg.mode === 'image' &&
        currentBgImage.value &&
        failedBackground.value !== currentBgImage.value
    ) {
        const size = bg.fit === 'fill' ? '100% 100%' : bg.fit === 'fit' ? 'contain' : 'cover';
        return {
            inset: bg.blur > 0 ? `${-Math.ceil(bg.blur * 1.5)}px` : '0',
            backgroundColor: bg.color,
            backgroundImage: `url("${managedImageUrl(currentBgImage.value)}")`,
            backgroundSize: size,
            backgroundPosition: 'center',
            backgroundRepeat: 'no-repeat',
            ...backgroundImageEffect(bg)
        };
    }
    return null;
});

// ---------------- 主题应用（亮 / 暗 / 自定义） ----------------
/** 自定义主题写入的全部 inline CSS 变量（切回亮/暗时需统一清除） */
const CUSTOM_VARS = [
    '--accent',
    '--accent-2',
    '--accent-deep',
    '--accent-grad',
    '--accent-soft',
    '--on-accent',
    '--bg',
    '--bg-2',
    '--card',
    '--card-solid',
    '--card-2',
    '--text',
    '--text-dim',
    '--border',
    '--sidebar-text',
    '--bn-text',
    '--border-strong',
    '--scroll',
    '--hover',
    '--mask',
    '--danger',
    '--danger-soft',
    '--danger-border',
    '--ok',
    '--ok-soft',
    '--cyan',
    '--cyan-soft',
    '--shadow',
    '--shadow-lg',
    '--shell-surface',
    '--glass-blur',
    '--sidebar-w',
    '--banner-h',
    '--radius'
];

/** 解析 #rrggbb 并计算相对亮度（0-1），非法输入按暗色处理 */
function hexLuminance(hex: string): number {
    const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
    if (!m) return 0;
    const n = parseInt(m[1], 16);
    const r = (n >> 16) & 255;
    const g = (n >> 8) & 255;
    const b = n & 255;
    return (0.299 * r + 0.587 * g + 0.114 * b) / 255;
}

const supportsColorMix = CSS.supports('color', 'color-mix(in srgb, red 50%, blue)');

function hexRgba(hex: string, alpha: number): string {
    const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
    if (!m) return `rgba(0, 0, 0, ${alpha})`;
    const n = parseInt(m[1], 16);
    return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`;
}

function mixHex(a: string, b: string, percent: number): string {
    const parse = (hex: string) => {
        const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
        if (!m) return [0, 0, 0];
        const n = parseInt(m[1], 16);
        return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
    };
    const ca = parse(a);
    const cb = parse(b);
    const t = percent / 100;
    const channel = (i: number) => Math.round(ca[i] * t + cb[i] * (1 - t));
    return `rgb(${channel(0)}, ${channel(1)}, ${channel(2)})`;
}

function clearCustomVars() {
    const st = document.documentElement.style;
    CUSTOM_VARS.forEach((v) => st.removeProperty(v));
}

/** 把 settings.custom 映射为 documentElement 上的 inline CSS 变量覆盖 */
function applyCustomVars(custom: CustomTheme, theme: ThemeName) {
    const st = document.documentElement.style;
    const colors = theme === 'custom' ? readableCustomColors(custom.colors) : custom.colors;
    const accent = colors.accent;
    const onAccent =
        colorContrast(accent, '#ffffff') >= colorContrast(accent, '#000000')
            ? '#ffffff'
            : '#000000';
    const dark = hexLuminance(colors.bg) < 0.46;
    const cardOpacity = dark ? 88 : 94;
    const raisedOpacity = dark ? 82 : 91;
    const sideOpacity = dark ? 26 : 38;
    const accent2 = supportsColorMix
        ? `color-mix(in srgb, ${accent} ${dark ? 72 : 84}%, ${dark ? 'white' : 'black'})`
        : mixHex(accent, dark ? '#ffffff' : '#000000', dark ? 72 : 84);
    const accentDeep = supportsColorMix
        ? `color-mix(in srgb, ${accent} 78%, black)`
        : mixHex(accent, '#000000', 78);
    st.setProperty('--accent', accent);
    st.setProperty('--accent-2', accent2);
    st.setProperty('--accent-deep', accentDeep);
    st.setProperty(
        '--accent-grad',
        `linear-gradient(135deg, ${accent2} 0%, ${accent} 55%, ${accentDeep} 100%)`
    );
    st.setProperty(
        '--accent-soft',
        supportsColorMix ? `color-mix(in srgb, ${accent} 14%, transparent)` : hexRgba(accent, 0.14)
    );
    st.setProperty('--on-accent', onAccent);
    st.setProperty('--bg', colors.bg);
    st.setProperty(
        '--card',
        supportsColorMix
            ? `color-mix(in srgb, ${colors.card} ${cardOpacity}%, transparent)`
            : hexRgba(colors.card, cardOpacity / 100)
    );
    st.setProperty('--card-solid', colors.card);
    st.setProperty(
        '--card-2',
        supportsColorMix
            ? `color-mix(in srgb, ${colors.card} ${raisedOpacity}%, transparent)`
            : hexRgba(colors.card, raisedOpacity / 100)
    );
    st.setProperty('--text', colors.text);
    st.setProperty('--text-dim', colors.textDim);
    st.setProperty('--border', colors.border);
    st.setProperty(
        '--bg-2',
        supportsColorMix
            ? `color-mix(in srgb, ${colors.sidebarBg} ${sideOpacity}%, transparent)`
            : hexRgba(colors.sidebarBg, sideOpacity / 100)
    );
    st.setProperty('--sidebar-text', colors.sidebarText);
    st.setProperty('--bn-text', colors.bannerText);
    st.setProperty(
        '--border-strong',
        supportsColorMix
            ? `color-mix(in srgb, ${colors.border} 65%, ${colors.text})`
            : mixHex(colors.border, colors.text, 65)
    );
    st.setProperty(
        '--scroll',
        supportsColorMix
            ? `color-mix(in srgb, ${colors.textDim} 32%, transparent)`
            : hexRgba(colors.textDim, 0.32)
    );
    st.setProperty(
        '--hover',
        supportsColorMix
            ? `color-mix(in srgb, ${colors.text} ${dark ? 7 : 5}%, transparent)`
            : hexRgba(colors.text, dark ? 0.07 : 0.05)
    );
    st.setProperty('--mask', dark ? 'rgba(2, 5, 6, 0.72)' : 'rgba(27, 36, 55, 0.42)');
    st.setProperty('--danger', dark ? '#ff6b73' : '#dc2626');
    st.setProperty('--danger-soft', dark ? 'rgba(255, 107, 115, 0.13)' : 'rgba(220, 38, 38, 0.08)');
    st.setProperty(
        '--danger-border',
        dark ? 'rgba(255, 107, 115, 0.34)' : 'rgba(220, 38, 38, 0.3)'
    );
    st.setProperty('--ok', dark ? '#68dc88' : '#168a42');
    st.setProperty('--ok-soft', dark ? 'rgba(104, 220, 136, 0.13)' : 'rgba(22, 138, 66, 0.1)');
    st.setProperty('--cyan', dark ? '#9ed7e9' : '#0e7490');
    st.setProperty('--cyan-soft', dark ? 'rgba(158, 215, 233, 0.13)' : 'rgba(14, 116, 144, 0.1)');
    st.setProperty(
        '--shadow',
        dark ? '0 2px 8px rgba(0, 0, 0, 0.16)' : '0 2px 8px rgba(31, 50, 85, 0.045)'
    );
    st.setProperty(
        '--shadow-lg',
        dark ? '0 20px 55px rgba(0, 0, 0, 0.42)' : '0 20px 55px rgba(31, 50, 85, 0.18)'
    );
    st.setProperty(
        '--shell-surface',
        supportsColorMix
            ? `color-mix(in srgb, ${colors.bg} ${dark ? 55 : 62}%, transparent)`
            : hexRgba(colors.bg, dark ? 0.55 : 0.62)
    );
    st.setProperty('--glass-blur', '28px');
    // 图一布局是全部主题共享的固定骨架；旧 layout 字段只保留兼容，不再改变结构。
    st.setProperty('--sidebar-w', '208px');
    // 手机横屏可视高度 ~360px，横幅等比压缩；桌面保持 430px 不变
    st.setProperty('--banner-h', isAndroid ? '200px' : '430px');
    st.setProperty('--radius', '14px');
}

/**
 * 所有正式主题共用玻璃变量与布局；个性化只替换用户色板。
 */
function applyTheme(theme?: ThemeName, custom?: CustomTheme) {
    const root = document.documentElement;
    const selected = theme ?? 'transparent';
    clearCustomVars();
    root.dataset.theme = selected;
    if (selected === 'custom') {
        applyCustomVars(custom ?? DEFAULT_CUSTOM_THEME, selected);
        return;
    }
    const preset = THEME_PRESETS[selected] ?? THEME_PRESETS.transparent;
    applyCustomVars({ colors: preset.colors, layout: DEFAULT_CUSTOM_THEME.layout }, selected);
}

// settings 未加载时按亮色应用；加载完成 / 修改后 watch 触发立即生效
// deep: true 保证 custom.colors / custom.layout 内部字段变化也重新应用（即改即生效）
watch(
    () => [appearancePreview.value?.theme, appearancePreview.value?.custom] as const,
    ([t, c]) => applyTheme(t, c),
    { immediate: true, deep: true }
);

// ---------------- 个性化点选编辑模式 ----------------
function onEditKeydown(e: KeyboardEvent) {
    if (e.isComposing || e.defaultPrevented) return;
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === 'e') {
        e.preventDefault();
        void enterEditMode();
    }
}

/** 顶栏浮层（通知/更新日志/下载中心）响应 ESC 关闭；弹窗打开时交给 modalFocus 处理 */
function onGlobalKeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented) return;
    if (document.querySelector('.modal-mask')) return;
    closeTopDropdowns();
}

// ---------------- 初始化与事件订阅 ----------------
const offs: Array<() => void> = [];
const minecraft2ShellNotices = new Set<string>();

onMounted(async () => {
    void pollTickets();
    offs.push(installVisualDesign());
    void loadExitNotices();
    applyTheme(store.settings?.theme, store.settings?.custom);
    motionQuery.addEventListener('change', onMotionChange);
    // 每次上线自动切换一张背景图（按顺序/随机）；off 模式固定第一张
    {
        const mode = appearancePreview.value?.background.switchMode ?? 'off';
        if (
            appearancePreview.value?.background.mode === 'image' &&
            mode !== 'off' &&
            bgImages.value.length > 1
        ) {
            const last = Number(localStorage.getItem(BG_INDEX_KEY) ?? -1);
            currentBgIndex.value =
                Number.isInteger(last) && last >= 0 && last < bgImages.value.length ? last : 0;
            switchBackground();
        }
        armBgSwitchTimer();
    }
    void import('./plugins').then((m) => m.loadEnabledPlugins());
    window.addEventListener('keydown', onEditKeydown);
    window.addEventListener('keydown', onGlobalKeydown);
    // Teleports are outside .shell; capture above their masks without accepting
    // internal text/image drags or invoking the import handler twice.
    const dragStart = () => {
        internalDrag = true;
    };
    const dragEvents = {
        dragenter: onDragEnter,
        dragover: onDragOver,
        dragleave: onDragLeave,
        drop: onDrop,
        dragstart: dragStart,
        dragend: endDrag
    };
    for (const [type, listener] of Object.entries(dragEvents)) {
        window.addEventListener(type, listener as EventListener, true);
        offs.push(() => window.removeEventListener(type, listener as EventListener, true));
    }
    // 所有通用导入入口使用同一内容分类，避免整合包内的存档抢占流程。
    store.importHandler = (filePath: string) =>
        void routeSingleImport(filePath, filePath.split(/[\\/]/).pop() ?? filePath);
    window.addEventListener('pointerdown', onGlobalPointerDown, true);
    offs.push(() => window.removeEventListener('pointerdown', onGlobalPointerDown, true));
    offs.push(
        window.kamucl.on('window:caption-pointerdown', closeTopDropdowns),
        window.kamucl.on('files:dragError', (error) =>
            toast('无法拖出文件：' + String(error), 'error')
        ),
        onProgress((e) => {
            if (
                e.manualFiles &&
                !store.tasks.some((t) => t.manualFiles?.token === e.manualFiles?.token)
            )
                dlOpen.value = true;
            store.progress = e;
            if (e.versionId) store.installProgress[e.versionId] = e;
            upsertTaskProgress(e);
            // 导出完成：末条事件带落盘路径，直接告诉用户文件在哪
            // （导出走 taskDone，不带结果体，所以路径从这条进度事件取）
            if (e.exportResult && e.taskId) {
                const r = e.exportResult;
                toast(
                    `已导出 ${r.path}` +
                        (r.overrides > 0
                            ? `（${r.listed} 个写进清单，${r.overrides} 个随包附带）`
                            : ''),
                    'success'
                );
            }
        }),
        onTaskDone((r) => {
            finalizeTask(r);
            resetProgressMono(r.taskId);
            // 更新下载完成 → 弹窗切到「下载完成」待安装态
            if (updateModal.open && updateModal.taskId && r.taskId === updateModal.taskId) {
                if (r.ok) {
                    updateModal.state = 'done';
                } else {
                    updateModal.open = false;
                    if (!r.cancelled) toast('更新下载失败：' + (r.error || '未知错误'), 'error');
                }
            }
            if (r.cancelled) toast('任务已取消', 'info');
        }),
        onUpdatePrompt((payload) => {
            // 回滚通知（更新失败自动还原后备份）
            if ((payload as { rollbackNotice?: boolean }).rollbackNotice) {
                toast(
                    '上次更新未完成，已停止自动重试。可在设置中重新下载或选择备份恢复。',
                    'error'
                );
                return;
            }
            // 后台静默检测：只点亮顶栏提示，不打断当前操作。
            // 玩家点顶栏才开弹窗（见 openAvailableUpdate）。
            store.availableUpdate = payload as ReleaseInfo;
            void autoDownloadIfEnabled(payload as ReleaseInfo);
        }),
        onUpdateSlowHint((r) => {
            if (updateModal.open && r.taskId === updateModal.taskId) updateModal.slowHint = true;
        }),
        onUpdateReady((r) => {
            toast(updateReadyMessage(`新版本 v${r.version} 已下载完成`), 'success');
        }),
        onInstallDone((r) => {
            store.installing.delete(r.versionId);
            delete store.installProgress[r.versionId];
            if (store.progress?.taskId === r.taskId) store.progress = null;
            finalizeTask(r);
            resetProgressMono(r.taskId);
            if (r.ok) {
                store.failedInstalls.delete(r.versionId);
                const favorites = r.favoriteModsResult;
                toast(
                    favorites
                        ? `版本 ${r.versionId} 安装完成；${favorites.baseOnly ? '已按确认不安装收藏模组' : `已安装 ${favorites.installed} 项收藏模组及 ${favorites.dependencies} 项必要前置，跳过 ${favorites.skipped.length} 项`}。模组目录：${favorites.modsDirectory}`
                        : `版本 ${r.versionId} 安装完成`,
                    'success'
                );
                void refreshInstalled();
            } else if (r.cancelled) {
                // 用户主动取消：不记失败、不弹错误（taskDone 已提示）
                void refreshInstalled();
            } else {
                store.failedInstalls.add(r.versionId);
                toast(
                    `安装失败${r.stage ? `（${stageLabel(r.stage)}）` : ''}：` +
                        (r.error ?? '未知错误'),
                    'error'
                );
            }
        }),
        // 游戏目录迁移完成：立即全局刷新（版本列表/最近游戏/资源管理），全程无需重启
        onGameDirDone((r) => {
            store.progress = null;
            resetProgressMono();
            if (r.ok) {
                void refreshInstalled().then(() => {
                    store.fsRefreshTick++;
                });
            }
        }),
        onLaunchLog((line) => {
            store.logs.push(line);
            if (store.logs.length > 1000) store.logs.splice(0, store.logs.length - 1000);
        }),
        onMinecraft2ShellAlert((alert) => {
            // A fingerprint is evidence of a known malicious font family, not proof of compromise.
            const files = alert.files?.length ? ` 涉及文件：${alert.files.join('、')}` : '';
            const notice = `${alert.title}：${alert.message}${files}。仅发现已知恶意字体家族特征，不代表已确认入侵；未自动删除文件。`;
            // Keep a session-local fingerprint so repeated background scans do not spam toasts.
            if (minecraft2ShellNotices.has(notice)) return;
            minecraft2ShellNotices.add(notice);
            toast(notice, 'error');
        }),
        onLaunchState((s) => {
            const focused = applyLaunchState(s);
            // 启动成功（进入 running）时记录该版本的最近游玩时间
            if (s.status === 'running' && store.launchingVersionId) {
                recordLastPlayed(s.versionId || store.launchingVersionId);
            }
            if (focused && (s.status === 'exited' || s.status === 'error')) store.progress = null;
            if (s.status === 'error') {
                // 启动失败：弹窗提示并提供「导出错误日志」
                launchFail.open = true;
                launchFail.title = '游戏启动失败';
                launchFail.reasons = [];
                launchFail.fixes = [];
                launchFail.text = s.text;
            } else if (s.status === 'exited') {
                if (
                    s.savedWindowSize?.scope === 'global' &&
                    store.settings &&
                    JSON.stringify(store.settings.resolution) ===
                        JSON.stringify(s.savedWindowSize.previous)
                ) {
                    store.settings.resolution = { ...s.savedWindowSize.resolution };
                }
                if (s.savedWindowSize?.scope === 'instance')
                    void refreshInstalled().catch(() => undefined);
                if (shouldReportGameCrash(s)) {
                    launchFail.open = true;
                    launchFail.title = `游戏异常退出（代码 ${signedExitCode(s.code ?? null) ?? '未知'}）`;
                    // 后端已分析出具体原因时直接摆出来，用户不必再去诊断页翻
                    const reasons = s.crashAnalysis?.reasons ?? [];
                    launchFail.reasons = reasons;
                    launchFail.fixes = (s.crashFixes ?? []) as typeof launchFail.fixes;
                    launchFail.text = reasons.length
                        ? '已分析出以下可能原因，可导出错误日志用于排查。'
                        : '游戏进程崩溃或被异常终止。可导出错误日志（含 crash-report 与 latest.log）用于排查。';
                } else {
                    toast(s.exitKind === 'shutdown-timeout' ? s.text : '游戏已退出', 'info');
                }
                // 游戏退出后只扫描刚运行的实例，避免共享 servers.dat 被错误关联到其他版本。
                const exitedVersionId = s.versionId || store.launchingVersionId;
                const exitedFolder =
                    s.folder ||
                    store.launchingFolder ||
                    (store.settings?.activeFolder ?? store.settings?.gameDir);
                void import('./api').then(({ syncServersFromDat }) =>
                    syncServersFromDat(exitedVersionId || undefined, exitedFolder).catch(
                        () => undefined
                    )
                );
            }
        })
    );
    offs.push(
        window.kamucl.on('boot:landed', () => {
            // 闪屏那头像刚缩到左上角位置：立刻显形，正好接上同一个位置。
            // 不能等 boot:finished —— 闪屏还要让加载卡掉完、淡出，那要好几秒，
            // 期间左上角会一直是空的。
            brandFacePending.value = false;
        })
    );
    offs.push(
        window.kamucl.on('boot:finished', () => {
            brandFacePending.value = false;
        })
    );

    try {
        store.settings = await getSettings();
        // 眼神归位动画会把头像缩到左上角这个位置；动画期间先藏起来，
        // 否则会同时看到"正在飞的头像"和"已经在那里的头像"。
        if (store.settings?.splashAnimation === 'gaze') brandFacePending.value = true;
        await refreshBrandFace();
        window.kamucl.send('boot:stage', 'settings');
        void checkConfigStatus();
        await Promise.all([
            refreshAccounts().then(() => window.kamucl.send('boot:stage', 'accounts')),
            refreshInstalled().then(() => window.kamucl.send('boot:stage', 'instances'))
        ]);
        // 启动自检：发现上次下载未完成的残缺版本，提示去已安装页处理
        const broken = store.installed.filter((v) => v.incomplete);
        if (broken.length) {
            toast(
                `检测到 ${broken.length} 个版本下载未完成（${broken.map((b) => b.id).join('、')}），可在「游戏版本 → 已安装」继续下载或删除残留`,
                'info'
            );
        }
    } catch (e) {
        toast('初始化失败：' + errText(e), 'error');
    } finally {
        store.initialized = true;
        await nextTick();
        await waitForBootTasks();
        await nextTick();
        await document.fonts.ready;
        // Decode rendered assets after async account/skin/thumbnail bindings have settled.
        await Promise.all([...document.images].map((img) => img.decode().catch(() => undefined)));
        await nextTick();
        await waitForBootTasks();
        sealBootTasks();
        window.kamucl.send('boot:stage', 'assets');
        await new Promise<void>((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
        );
        const brand = document.querySelector<HTMLElement>('.brand-head')?.getBoundingClientRect();
        if (brand && brand.width > 0 && brand.height > 0) {
            window.kamucl.send('boot:brand-geometry', {
                x: brand.x,
                y: brand.y,
                width: brand.width,
                height: brand.height
            });
        }
        window.kamucl.send('boot:stage', 'paint');
        window.kamucl.send('boot:renderer-ready');
    }
});

onUnmounted(() => {
    motionQuery.removeEventListener('change', onMotionChange);
    stopDragWatchdog();
    clearInterval(bgSwitchTimer);
    window.removeEventListener('keydown', onEditKeydown);
    window.removeEventListener('keydown', onGlobalKeydown);
    offs.forEach((off) => off());
});
</script>

<template>
    <SupplementalModsResult />
    <LaunchNotice />
    <Minecraft2ShellWarningModal />
    <InstanceCenter
        v-if="instanceCenter.target"
        :key="instanceCenter.target.folder + instanceCenter.target.id"
    />
    <Teleport
        :to="designStageReady ? '#design-preview-host' : 'body'"
        :disabled="!designStageReady"
    >
        <!-- 自定义背景层（纯色/图片 + 透明度 + 模糊） -->
        <div data-ui="App:870373af1ab7" v-if="bgStyle" class="app-bg" :style="bgStyle"></div>
        <div
            data-ui="App:e8c1fdc22711"
            class="shell"
            :class="{
                'edit-mode': store.editMode,
                'has-bg': !!bgStyle,
                'mascots-active': mascotOpen,
                'mascots-software': mascotOpen && mascotSoftware
            }"
        >
            <!-- ============ 左侧边栏（宽度 --sidebar-w） ============ -->
            <aside data-ui="App:25064d2bb910" class="sidebar" data-edit="sidebar">
                <!-- Logo 区 -->
                <div data-ui="App:fc5fc8ba7e96" class="logo-area">
                    <div class="brand-slot">
                        <button
                            class="brand-avatar"
                            :class="{
                                'avatar-open': mascotOpen && mascotReady,
                                'avatar-preparing': mascotOpen && !mascotReady,
                                'avatar-pending': brandFacePending
                            }"
                            :tabindex="mascotOpen ? -1 : 0"
                            aria-label="打开 AUGUHDAR 互动彩蛋"
                            :aria-expanded="mascotOpen"
                            :aria-busy="mascotOpen && !mascotReady"
                            :title="
                                mascotOpen && !mascotReady
                                    ? '正在准备 AUGUHDAR…'
                                    : '打开 AUGUHDAR 互动彩蛋'
                            "
                            @click="openMascots"
                        >
                            <img
                                data-ui="App:0f39bd9dbfd2"
                                class="brand-head"
                                :src="brandFaceSrc"
                                alt="AUGUHDAR 的 Minecraft 头像"
                            />
                        </button>
                        <MascotStage
                            v-if="mascotOpen"
                            ref="mascotRef"
                            :focus-on-ready="mascotKeyboard"
                            @ready="mascotReady = true"
                            @activity="mascotBusy = $event"
                            @render-mode="mascotSoftware = $event"
                            @close="closeMascots"
                        />
                    </div>
                    <div data-ui="App:7494cda29e47" class="logo-text">
                        <span data-ui="App:c396a9ff34cb" class="logo-name">WUHUICL</span>
                        <span data-ui="App:31accf043a9a" class="logo-version"
                            >v{{ appVersion }}</span
                        >
                    </div>
                </div>

                <!-- 导航 -->
                <nav
                    data-ui="App:adafe645f766"
                    ref="navEl"
                    class="nav"
                    aria-label="主导航"
                    @pointerover="retargetNav"
                    @pointerleave="resetNav"
                    @focusin="retargetNav"
                    @focusout="navFocusOut"
                    @scroll.passive="measureNav"
                >
                    <div
                        data-ui="App:763b7368d7c7"
                        class="nav-bubble"
                        :style="navBubbleStyle"
                        aria-hidden="true"
                    ></div>
                    <div class="nav-selection" :style="navSelectionStyle" aria-hidden="true"></div>
                    <template v-for="section in navEntries" :key="section.group">
                        <!-- 分组标题（对齐 PCL 的分节小标题） -->
                        <span class="nav-group-title" aria-hidden="true">{{
                            navGroupLabels[section.group]
                        }}</span>
                        <template
                            v-for="entry in section.entries"
                            :key="entry.kind === 'item' ? entry.item.key : 'resources'"
                        >
                            <!-- 资源管理组（内容组首位）：父项可展开，子项是内容页（模组/资源包/光影/录像/截图/投影/种子地图/服务器） -->
                            <template v-if="entry.kind === 'resources'">
                                <button
                                    data-ui="App:7080ad4eb8e0"
                                    class="nav-item nav-parent"
                                    data-nav="resources"
                                    :class="{ 'group-active': inResourceGroup }"
                                    :aria-expanded="resourceExpanded || inResourceGroup"
                                    aria-controls="resource-navigation"
                                    @click="resourceExpanded = !resourceExpanded"
                                >
                                    <span data-ui="App:48f397d463e5" class="nav-icon">
                                        <svg
                                            viewBox="0 0 24 24"
                                            fill="none"
                                            stroke="currentColor"
                                            stroke-width="2"
                                            stroke-linecap="round"
                                            stroke-linejoin="round"
                                        >
                                            <path
                                                d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"
                                            />
                                            <path d="M3 11h18" />
                                        </svg>
                                    </span>
                                    <span data-ui="App:215ddb49217f" class="nav-label"
                                        >资源管理</span
                                    >
                                    <svg
                                        class="nav-caret"
                                        :class="{ open: resourceExpanded || inResourceGroup }"
                                        viewBox="0 0 24 24"
                                        fill="none"
                                        stroke="currentColor"
                                        stroke-width="2"
                                        stroke-linecap="round"
                                        stroke-linejoin="round"
                                    >
                                        <path d="m9 6 6 6-6 6" />
                                    </svg>
                                </button>
                                <!-- 收起时 inert，键盘导航不会落入隐藏的资源菜单。 -->
                                <div
                                    data-ui="App:60e2cab1729e"
                                    id="resource-navigation"
                                    class="nav-sub"
                                    :class="{ open: resourceExpanded || inResourceGroup }"
                                    :inert="!(resourceExpanded || inResourceGroup)"
                                >
                                    <div data-ui="App:23fdfa0f7cd4" class="nav-sub-inner">
                                        <button
                                            data-ui="App:98aaad3e10e8"
                                            v-for="sub in visibleResourceSubItems"
                                            :key="sub.key"
                                            class="nav-item nav-sub-item"
                                            :data-nav="sub.key"
                                            :class="{ active: store.currentView === sub.key }"
                                            :aria-current="
                                                store.currentView === sub.key ? 'page' : undefined
                                            "
                                            @click="store.currentView = sub.key"
                                        >
                                            <span
                                                data-ui="App:1025aa4e9a68"
                                                class="nav-icon"
                                                v-html="sub.icon"
                                            ></span>
                                            <span data-ui="App:6f84d207dfdd" class="nav-label">{{
                                                sub.label
                                            }}</span>
                                        </button>
                                    </div>
                                </div>
                            </template>
                            <!-- 普通导航项 -->
                            <button
                                v-else
                                data-ui="App:e2cd389fbd0f"
                                class="nav-item"
                                :data-nav="entry.item.key"
                                :class="{ active: store.currentView === entry.item.key }"
                                :aria-current="
                                    store.currentView === entry.item.key ? 'page' : undefined
                                "
                                @click="store.currentView = entry.item.key"
                            >
                                <span
                                    data-ui="App:1480740577df"
                                    class="nav-icon"
                                    v-html="entry.item.icon"
                                ></span>
                                <span data-ui="App:f8a0bfe85bf9" class="nav-label">{{
                                    entry.item.label
                                }}</span>
                            </button>
                        </template>
                    </template>
                </nav>

                <button
                    data-ui="App:f81b37b0f9eb"
                    class="sidebar-health"
                    :class="`is-${launcherHealth.tone}`"
                    :aria-expanded="noticeOpen"
                    aria-controls="notice-center-panel"
                    title="打开通知中心"
                    @click="toggleNotices"
                >
                    <i data-ui="App:8534bb11ef26"></i>
                    <span data-ui="App:8c2f3c89a0dd">{{ launcherHealth.text }}</span>
                    <svg
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                    >
                        <path d="m9 18 6-6-6-6" />
                    </svg>
                </button>
            </aside>

            <!-- ============ 右侧（顶栏 + 内容） ============ -->
            <div data-ui="App:f900e94b908a" class="main-area">
                <!-- 顶部栏（可拖拽） -->
                <header
                    data-ui="App:db645f1637b0"
                    class="topbar"
                    data-edit="topbar"
                    @pointerdown="onTopbarPointerDown"
                >
                    <button
                        data-ui="App:3cd32ab47022"
                        v-if="canGoBack && store.currentView !== 'home'"
                        class="top-back"
                        :disabled="!canGoBack"
                        title="返回上一个页面"
                        @click="goBack"
                    >
                        <UiGlyph name="chevron-left" :size="16" />
                    </button>
                    <div class="topbar-spacer"><button class="modern-brand" type="button" title="WUHUICL" @click="openMascots"><img :src="appIcon" alt="" /><b>WUHUICL</b><span>v{{ appVersion }}</span></button></div>

                    <div data-ui="App:5f4d42b34aae" class="top-actions">
                        <button
                            data-ui="App:e7efd70d16b8"
                            v-if="store.currentView !== 'home'"
                            class="top-btn dl-toggle"
                            :aria-expanded="dlOpen"
                            aria-controls="task-center-panel"
                            title="任务中心（下载 / 导入 / 导出）"
                            @click="dlOpen = !dlOpen"
                        >
                            <UiGlyph name="download" :size="16" />
                            任务
                            <span
                                data-ui="App:1585a95f110a"
                                v-if="activeTaskCount"
                                class="dl-badge"
                                >{{ activeTaskCount }}</span
                            >
                        </button>
                        <button
                            data-ui="App:0995359279d1"
                            v-if="store.currentView !== 'home'"
                            class="top-btn"
                            @click="onImportClick"
                        >
                            <UiGlyph name="upload" :size="16" />
                            导入
                        </button>
                        <button
                            data-ui="App:50549c4d6612"
                            v-if="store.currentView === 'home'"
                            class="top-icon-btn dl-toggle"
                            :aria-expanded="dlOpen"
                            aria-controls="task-center-panel"
                            :aria-label="
                                activeTaskCount
                                    ? `任务中心，${activeTaskCount} 项任务进行中`
                                    : '任务中心（下载 / 导入 / 导出）'
                            "
                            title="任务中心（下载 / 导入 / 导出）"
                            @click="dlOpen = !dlOpen"
                        >
                            <UiGlyph name="download" :size="16" />
                            <span
                                v-if="activeTaskCount"
                                data-ui="App:34ac91e6ba07"
                                class="dl-badge compact"
                                aria-hidden="true"
                                >{{ activeTaskCount }}</span
                            >
                        </button>
                        <button
                            data-ui="App:update-available"
                            v-if="store.availableUpdate"
                            class="top-icon-btn upd-avail-btn"
                            :title="'新版本 v' + store.availableUpdate.version + ' 可用'"
                            @click="openAvailableUpdate"
                        >
                            <UiGlyph name="download" :size="16" />
                            <span data-ui="App:update-available-dot" class="upd-avail-dot"></span>
                        </button>
                        <button
                            data-ui="App:0a28f190d06e"
                            v-if="store.currentView === 'home'"
                            class="top-icon-btn dl-toggle"
                            :aria-expanded="notesOpen"
                            aria-controls="update-notes-panel"
                            title="更新日志"
                            @click="notesOpen = !notesOpen"
                        >
                            <UiGlyph name="clock" :size="16" />
                        </button>
                        <button
                            data-ui="App:b3baec2490ab"
                            class="top-icon-btn"
                            :aria-expanded="noticeOpen"
                            aria-controls="notice-center-panel"
                            title="通知"
                            @click="toggleNotices"
                        >
                            <UiGlyph name="bell" :size="16" />
                            <span
                                data-ui="App:9fb26325a181"
                                v-if="store.noticesUnread"
                                class="bell-dot"
                            ></span>
                        </button>

                        <template v-if="!isMac && !isAndroid">
                            <span data-ui="App:2d64ba8e392c" class="top-divider"></span>

                            <button
                                data-ui="App:e3e46a2d0aaf"
                                class="win-btn"
                                title="最小化"
                                @click="win('minimize')"
                            >
                                <svg
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    stroke-width="2"
                                    stroke-linecap="round"
                                >
                                    <path d="M5 12h14" />
                                </svg>
                            </button>
                            <button
                                data-ui="App:bd7bf1eb0182"
                                class="win-btn"
                                title="最大化/还原"
                                @click="win('maximize')"
                            >
                                <svg
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    stroke-width="2"
                                    stroke-linecap="round"
                                >
                                    <rect x="6" y="6" width="12" height="12" rx="1.5" />
                                </svg>
                            </button>
                            <button
                                data-ui="App:f3cf1f9c86a5"
                                class="win-btn win-close"
                                title="关闭"
                                @click="win('close')"
                            >
                                <svg
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    stroke-width="2"
                                    stroke-linecap="round"
                                >
                                    <path d="M6 6l12 12M18 6 6 18" />
                                </svg>
                            </button>
                        </template>
                    </div>

                    <!-- 通知中心下拉 -->
                    <Teleport to="body">
                        <div
                            data-ui="App:8e1aef347238"
                            v-if="noticeOpen"
                            class="notice-mask"
                            @click="noticeOpen = false"
                        ></div>
                        <div
                            data-ui="App:9730228f244a"
                            v-if="noticeOpen"
                            id="notice-center-panel"
                            class="notice-panel"
                        >
                            <div data-ui="App:e6028868bd80" class="notice-head">
                                <span data-ui="App:43feec7b6fd3" class="notice-title">通知</span>
                                <button
                                    data-ui="App:da706702d37c"
                                    class="btn btn-ghost btn-sm"
                                    :disabled="!store.notices.length"
                                    :title="
                                        store.notices.length ? '清空全部通知' : '暂无通知可清空'
                                    "
                                    @click="clearNotices"
                                >
                                    清空
                                </button>
                            </div>
                            <div
                                data-ui="App:84df1441fafa"
                                v-if="!store.notices.length"
                                class="notice-empty"
                            >
                                暂无通知
                            </div>
                            <div data-ui="App:b4daafdb8870" v-else class="notice-list">
                                <div
                                    data-ui="App:a73122485a3f"
                                    v-for="n in store.notices"
                                    :key="n.id"
                                    class="notice-item"
                                    :class="[
                                        'notice-' + n.type,
                                        { 'is-actionable': !!n.exitTarget }
                                    ]"
                                >
                                    <span data-ui="App:adb2057c5de6" class="notice-dot"></span>
                                    <div data-ui="App:2278766c3c3f" class="notice-body">
                                        <p data-ui="App:e0e95443c7b4" class="notice-text">
                                            {{ n.text }}
                                        </p>
                                        <button
                                            v-if="n.exitTarget"
                                            class="btn btn-sm"
                                            @click="
                                                openInstanceCenter(n.exitTarget, 'diagnostics');
                                                noticeOpen = false;
                                            "
                                        >
                                            查看原因
                                        </button>
                                        <span data-ui="App:9f929a457637" class="notice-time">{{
                                            fmtNoticeTime(n.time)
                                        }}</span>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </Teleport>

                    <!-- 更新日志下拉（首页标题栏秒表入口）：内置各版本改动，无网络依赖 -->
                    <Teleport to="body">
                        <div
                            data-ui="App:c07fadcedfba"
                            v-if="notesOpen"
                            class="notice-mask"
                            @click="notesOpen = false"
                        ></div>
                        <div
                            data-ui="App:8e6f6e3d72b8"
                            v-if="notesOpen"
                            id="update-notes-panel"
                            class="notice-panel notes-panel"
                        >
                            <div data-ui="App:aeac05a751bf" class="notice-head">
                                <span data-ui="App:6919eb62e967" class="notice-title"
                                    >更新日志</span
                                >
                                <span data-ui="App:632f2221de5a" class="muted"
                                    >{{ latestUpdateNote()?.version }} ·
                                    {{ latestUpdateNote()?.date }}</span
                                >
                            </div>
                            <div data-ui="App:27bd32aa001a" class="notes-list">
                                <section
                                    data-ui="App:f14cd0f7ca63"
                                    v-for="note in updateNotes"
                                    :key="note.version"
                                    class="note-version"
                                >
                                    <h4 data-ui="App:7f4b6a7ad79d" class="note-head">
                                        <span data-ui="App:5860d27f0ee9" class="note-ver">{{
                                            note.version
                                        }}</span>
                                        <span data-ui="App:21f2f31213b2" class="muted">{{
                                            note.date
                                        }}</span>
                                    </h4>
                                    <ul data-ui="App:2ce63f856bef" class="note-changes">
                                        <li
                                            data-ui="App:f7a2ec78fb95"
                                            v-for="(c, i) in note.changes"
                                            :key="i"
                                        >
                                            {{ c }}
                                        </li>
                                    </ul>
                                </section>
                            </div>
                        </div>
                    </Teleport>

                    <!-- 任务中心下拉：版本安装/整合包导入导出/资源下载统一任务列表，支持取消 -->
                    <Teleport to="body">
                        <div
                            data-ui="App:32e6a4482be2"
                            v-if="dlOpen"
                            class="notice-mask"
                            @click="dlOpen = false"
                        ></div>
                        <div
                            data-ui="App:17d738b19ef5"
                            v-if="dlOpen"
                            id="task-center-panel"
                            class="notice-panel dl-panel"
                        >
                            <div data-ui="App:1960026275b2" class="notice-head">
                                <span data-ui="App:9bb15b429862" class="notice-title"
                                    >任务中心</span
                                >
                                <button
                                    data-ui="App:93f5c2a356cd"
                                    class="btn btn-ghost btn-sm"
                                    @click="
                                        dlOpen = false;
                                        store.currentView = 'game';
                                    "
                                >
                                    去版本下载
                                </button>
                            </div>
                            <div
                                data-ui="App:61130e12d278"
                                v-if="!store.tasks.length"
                                class="notice-empty"
                            >
                                没有进行中的任务
                            </div>
                            <div data-ui="App:9f518a7bbb67" v-else class="notice-list">
                                <div
                                    data-ui="App:ac5c4222257f"
                                    v-for="t in store.tasks"
                                    :key="t.id"
                                    :data-task-id="t.id"
                                    class="dl-item"
                                    :class="'dl-' + t.status"
                                >
                                    <div data-ui="App:1147e17bfe61" class="dl-item-head">
                                        <span
                                            data-ui="App:a4f0a4d42456"
                                            class="dl-title"
                                            :title="t.title"
                                            >{{ t.title }}</span
                                        >
                                        <span
                                            data-ui="App:7faad0b50853"
                                            v-if="t.status === 'running'"
                                            class="dl-actions"
                                        >
                                            <button
                                                data-ui="App:4db86123aef2"
                                                class="btn btn-ghost btn-sm"
                                                @click="onPauseTask(t.id)"
                                            >
                                                暂停
                                            </button>
                                            <button
                                                data-ui="App:4f9c2f515cb9"
                                                class="btn btn-ghost btn-sm"
                                                @click="onCancelTask(t.id)"
                                            >
                                                取消
                                            </button>
                                        </span>
                                        <span
                                            data-ui="App:03cdc173529c"
                                            v-else-if="t.status === 'paused'"
                                            class="dl-actions"
                                        >
                                            <button
                                                data-ui="App:7cae05871ea8"
                                                class="btn btn-ghost btn-sm"
                                                @click="onResumeTask(t.id)"
                                            >
                                                继续
                                            </button>
                                            <button
                                                data-ui="App:13a915056e72"
                                                class="btn btn-ghost btn-sm"
                                                @click="onCancelTask(t.id)"
                                            >
                                                取消
                                            </button>
                                        </span>
                                        <button
                                            data-ui="App:ea8947fe4164"
                                            v-else-if="t.status === 'cancelling'"
                                            class="btn btn-ghost btn-sm"
                                            disabled
                                        >
                                            正在取消…
                                        </button>
                                        <button
                                            data-ui="App:d19e1566b2b8"
                                            v-else
                                            class="dl-dismiss"
                                            title="移除记录"
                                            @click="dismissTask(t.id)"
                                        >
                                            <UiGlyph name="close" :size="14" />
                                        </button>
                                    </div>
                                    <div data-ui="App:a1b294f53a4e" class="dl-sub muted">
                                        <template v-if="t.status === 'running'">
                                            {{ taskSubText(t) ? taskSubText(t) + ' · ' : ''
                                            }}{{
                                                t.indeterminate
                                                    ? '正在计算总量'
                                                    : '总进度 ' + taskProgressPercent(t) + '%'
                                            }}{{ taskEtaText(t.etaSeconds) }}
                                            <span v-if="t.speed && t.speed > 0">
                                                · {{ formatSpeed(t.speed) }}</span
                                            >
                                        </template>
                                        <template v-else-if="t.status === 'paused'"
                                            >已暂停 ·
                                            {{
                                                t.indeterminate
                                                    ? '总量未知'
                                                    : taskProgressPercent(t) + '%'
                                            }}</template
                                        >
                                        <template v-else-if="t.status === 'cancelling'"
                                            >正在停止网络与后台任务…</template
                                        >
                                        <template v-else-if="t.status === 'done'">已完成</template>
                                        <template v-else-if="t.status === 'cancelled'"
                                            >已取消</template
                                        >
                                        <template v-else>
                                            失败于「{{ stageLabel(t.stage || 'error') }}」阶段：{{
                                                t.error
                                            }}
                                        </template>
                                    </div>
                                    <ModpackSupplement
                                        v-if="
                                            t.manualFiles &&
                                            (t.status === 'running' || t.status === 'paused')
                                        "
                                        :request="t.manualFiles"
                                        :paused="t.status === 'paused'"
                                    />
                                    <div
                                        data-ui="App:c299fc9739a0"
                                        v-if="
                                            t.status === 'running' ||
                                            t.status === 'paused' ||
                                            t.status === 'cancelling'
                                        "
                                        class="dl-bar"
                                        :class="{
                                            'is-indeterminate':
                                                t.indeterminate && t.status === 'running'
                                        }"
                                    >
                                        <div
                                            data-ui="App:21050ee2a501"
                                            class="dl-bar-fill"
                                            :style="{
                                                width: t.indeterminate
                                                    ? '35%'
                                                    : taskProgressPercent(t) + '%'
                                            }"
                                        ></div>
                                    </div>
                                    <div
                                        data-ui="download.parallel-stages"
                                        v-if="
                                            t.parallelStages?.length &&
                                            (t.status === 'running' || t.status === 'paused')
                                        "
                                        class="dl-stages"
                                    >
                                        <div
                                            v-for="lane in t.parallelStages"
                                            :key="lane.id"
                                            :data-ui="'download.stage.' + lane.id"
                                            class="dl-stage"
                                            :class="{ 'is-done': lane.state === 'done' }"
                                        >
                                            <div class="dl-stage-heading">
                                                <span>{{ lane.label }}</span>
                                                <span class="muted">{{
                                                    lane.state === 'done'
                                                        ? '已就绪'
                                                        : lane.state === 'waiting'
                                                          ? '准备中'
                                                          : lane.indeterminate
                                                            ? '处理中'
                                                            : taskProgressPercent({
                                                                  status: 'running',
                                                                  progress: lane.progress
                                                              }) + '%'
                                                }}</span>
                                            </div>
                                            <div class="dl-stage-detail muted" :title="lane.text">
                                                {{ lane.text }}
                                            </div>
                                            <div v-if="!lane.indeterminate" class="dl-bar">
                                                <div
                                                    class="dl-bar-fill"
                                                    :style="{
                                                        width:
                                                            taskProgressPercent({
                                                                status:
                                                                    lane.state === 'done'
                                                                        ? 'done'
                                                                        : 'running',
                                                                progress: lane.progress
                                                            }) + '%'
                                                    }"
                                                ></div>
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </Teleport>
                </header>

                <!-- 内容区（:duration 显式给出过渡时长：窗口被遮挡/最小化时 transitionend 不会触发，setTimeout 兜底防切换卡死） -->
                <main data-ui="App:4f03b68b3168" class="content">
                    <!-- 整合包导入进度：非模态吸附在内容区顶部，切页也不打断。
                         导入现在是「选完即后台装」，不再有模态确认框。 -->
                    <div v-if="mpProbing || hasPackTasks" class="content-pack-progress">
                        <section
                            v-if="mpProbing"
                            class="import-progress"
                            role="status"
                            aria-live="polite"
                        >
                            <div class="ip-head">
                                <UiGlyph name="download" :size="15" />
                                <strong class="ip-title">导入整合包</strong>
                                <span class="ip-pct">解析中</span>
                            </div>
                            <div class="progress-bar is-indeterminate">
                                <div class="progress-bar-fill"></div>
                            </div>
                            <p class="ip-text">
                                <span class="ip-stage">{{ mpProbingText }}</span>
                            </p>
                        </section>
                        <ImportProgressBar v-else scope="import" />
                    </div>
                    <Transition
                        name="fade"
                        mode="out-in"
                        :duration="{
                            enter: reducedMotion ? 0 : 180,
                            leave: reducedMotion ? 0 : 80
                        }"
                    >
                        <!-- 不要用 Suspense 直接包 Transition 的子节点：
                             `mode="out-in"` 要求每次只有一个可辨识的 el 参与过渡，
                             而 Suspense 在首帧只挂出注释节点（内容与 fallback 都还没
                             提交），Transition 等不到 el 进入就永远停在那里——表现
                             就是切页后面板全空。当前所有视图都是同步组件（含懒加载
                             的 defineAsyncComponent 自身带 loading 处理），不需要
                             Suspense；真要恢复骨架屏，用视图内的 loading 状态。 -->
                        <div
                            data-ui="App:ece4739a5266"
                            :key="store.currentView"
                            class="route-view"
                        >
                            <component :is="currentComponent" />
                        </div>
                    </Transition>
                </main>
            </div>

            <ModernDock />

            <Toasts />

            <!-- 启动器自更新弹窗（发现新版本/下载中/下载完成三态） -->
            <Transition name="update-dialog" mode="out-in">
                <UpdateModal
                    v-if="updateModal.open && updateModal.release"
                    :release="updateModal.release"
                    :current-version="appVersion"
                    :state="updateModal.state"
                    :percent="updatePercent"
                    :speed-text="updateSpeedText"
                    :slow-hint="updateModal.slowHint"
                    :qq-group="qqGroup"
                    :rollback="updateModal.rollback"
                    :can-auto-update="canAutoUpdate"
                    @update-now="onUpdateNow"
                    @later="onUpdateLater"
                    @skip="onUpdateSkip"
                    @cancel-download="onUpdateCancelDownload"
                    @install-now="onUpdateInstallNow"
                    @open-releases="onUpdateOpenReleases"
                    @close="updateModal.open = false"
                />
            </Transition>

            <!-- 配置文件版本不兼容（回退后旧版读到新版配置） -->
            <div
                data-ui="App:78cc4acb6895"
                v-if="configMismatch"
                class="menu-overlay cfg-mismatch-mask"
            >
                <div
                    data-ui="App:242f0b62f9c2"
                    class="card cfg-mismatch-modal"
                    role="dialog"
                    aria-label="配置不兼容"
                >
                    <h3 data-ui="App:02fbfeb3a028" class="upd-modal-title">配置文件版本不兼容</h3>
                    <p data-ui="App:4de81003067a" class="muted">
                        当前配置文件由更新版本的启动器创建，可能包含本版本不认识的格式。可以继续尝试使用（可能异常），或重置为默认设置（原配置会自动备份）。
                    </p>
                    <div data-ui="App:296426110d1e" class="upd-modal-actions">
                        <button
                            data-ui="App:84897164b21e"
                            class="btn btn-ghost"
                            @click="configMismatch = false"
                        >
                            继续尝试
                        </button>
                        <button
                            data-ui="App:889590063f51"
                            class="btn btn-danger"
                            @click="onConfigReset"
                        >
                            重置设置
                        </button>
                    </div>
                </div>
            </div>
        </div>
    </Teleport>
    <EditPanel v-if="store.editMode" />

    <!-- 整合包拖入：全屏遮罩（pointer-events:none 保证不干扰拖拽事件） -->
    <Teleport to="body">
        <div data-ui="App:81cc45ec3106" v-if="dragActive" class="drop-mask">
            <div data-ui="App:2a94454a8409" class="drop-box">
                <svg
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="2"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                >
                    <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
                    <path d="m7 8 5-5 5 5" />
                    <path d="M12 3v12" />
                </svg>
                <p data-ui="App:d7601e4e4d82" class="drop-title">
                    松开导入：存档 / 整合包 / MOD / 外置登录提供商
                </p>
            </div>
        </div>
    </Teleport>

    <!-- MOD 拖入即装确认弹窗 -->
    <ModDropModal :open="modDrop.open" :files="modDrop.files" @close="modDrop.open = false" />

    <WorldImportModal
        :open="worldModal.open"
        :file-path="worldModal.filePath"
        :info="worldModal.info"
        @close="worldModal.open = false"
    />

    <!-- 启动失败：提示 + 导出错误日志 -->
    <Teleport to="body">
        <div
            data-ui="App:9d63fadc1ed6"
            v-if="launchFail.open"
            class="modal-mask"
            @pointerdown.self="launchFail.open = false"
        >
            <div data-ui="App:a55c730a5660" class="modal launchfail-modal">
                <h3 data-ui="App:ffddaed1dca5" class="modal-title">{{ launchFail.title }}</h3>
                <p data-ui="App:9ede176a5a84" class="launchfail-text">{{ launchFail.text }}</p>
                <ul
                    v-if="launchFail.reasons.length"
                    data-ui="App:crashReasons"
                    class="crash-reasons"
                >
                    <li v-for="(r, i) in launchFail.reasons" :key="i">
                        <strong>{{ r.title }}</strong>
                        <span v-if="r.details.length">{{ r.details.join('；') }}</span>
                    </li>
                </ul>
                <!-- 可执行的修复建议：safe 档直接执行，caution 档二次确认（会禁用 mod，文件名可还原） -->
                <div v-if="launchFail.fixes.length" data-ui="App:crashFixes" class="crash-fixes">
                    <div class="crash-fixes-head">可以试试这些修复（都会备份原值，可还原）</div>
                    <button
                        v-for="f in launchFail.fixes"
                        :key="f.id"
                        class="crash-fix"
                        :class="{ 'crash-fix-caution': f.risk === 'caution' }"
                        :disabled="launchFail.fixing !== ''"
                        @click="onApplyCrashFix(f)"
                    >
                        <span class="crash-fix-title">
                            {{ f.title }}
                            <span v-if="f.risk === 'caution'" class="crash-fix-risk">需确认</span>
                        </span>
                        <span class="crash-fix-detail">{{ f.detail }}</span>
                    </button>
                </div>
                <div data-ui="App:b5caea38dc55" class="modal-actions">
                    <button
                        class="btn btn-ghost"
                        @click="
                            openInstanceCenter(
                                { id: store.launchingVersionId, folder: store.launchingFolder },
                                'diagnostics'
                            );
                            launchFail.open = false;
                        "
                    >
                        查看原因
                    </button>
                    <button
                        data-ui="App:bbc871d022c8"
                        class="btn btn-ghost"
                        @click="launchFail.open = false"
                    >
                        关闭
                    </button>
                    <button
                        data-ui="App:43f37fe4338f"
                        class="btn btn-gold"
                        :disabled="launchFail.exporting"
                        @click="onExportLogs"
                    >
                        <svg
                            viewBox="0 0 24 24"
                            width="14"
                            height="14"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="2"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                        >
                            <path d="M12 3v11" />
                            <path d="m7 10 5 5 5-5" />
                            <path d="M4 21h16" />
                        </svg>
                        {{ launchFail.exporting ? '导出中…' : '导出错误日志' }}
                    </button>
                </div>
            </div>
        </div>
    </Teleport>

    <!-- 崩溃自愈 caution 档二次确认：会禁用 mod，必须用户明确点头 -->
    <ConfirmModal
        :open="crashFixConfirm.open"
        title="确认执行这条修复？"
        :message="
            crashFixConfirm.fix
                ? `${crashFixConfirm.fix.title}\n\n${crashFixConfirm.fix.detail}`
                : ''
        "
        confirm-text="执行修复"
        :busy="crashFixConfirm.busy"
        @cancel="
            crashFixConfirm.open = false;
            crashFixConfirm.fix = null;
        "
        @confirm="confirmCrashFixApply"
    />
</template>

<style scoped>
/* Repeated background blur joins unrelated panes to the tiny animated LOGO's
   compositor dependency graph, including native GPU paths. Defer only web blur
   while the interaction is open; theme alpha/colors and native material stay.
   The original glass rules resume immediately when the LOGO is restored. */
.shell.mascots-active,
.shell.mascots-active :deep(*) {
    -webkit-backdrop-filter: none !important;
    backdrop-filter: none !important;
}
.brand-slot {
    position: relative;
    z-index: 5;
    width: 48px;
    height: 72px;
    flex-shrink: 0;
    display: grid;
    place-items: center;
}
.brand-avatar {
    display: block;
    background: transparent;
    border: 0;
    padding: 0;
    border-radius: 12px;
    cursor: pointer;
    transition:
        opacity 0.38s,
        transform 0.38s;
    flex-shrink: 0;
}
.brand-avatar:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 4px;
}
.brand-avatar.avatar-preparing {
    opacity: 0.75;
    transform: scale(0.94);
}
/* 眼神归位动画进行中：头像位置先空着（保留占位）。
 * 关闭过渡是必须的——闪屏那头像已经缩到这个位置，这里要立刻接上，
 * 一旦淡入就会和轨道上的头像叠成两个。 */
.brand-avatar.avatar-pending {
    opacity: 0;
    pointer-events: none;
    transition: none;
}
.brand-avatar.avatar-open {
    opacity: 0;
    transform: translateY(-14px) scale(0.65);
    pointer-events: none;
}
/* 配置不兼容弹窗 */
@media (prefers-reduced-motion: reduce) {
    .brand-avatar {
        transition-duration: 0.1s;
    }
}
.cfg-mismatch-mask {
        z-index: var(--z-modal);
    display: grid;
    place-items: center;
}
.cfg-mismatch-modal {
    width: min(460px, 90vw);
    padding: 20px 22px;
    display: flex;
    flex-direction: column;
    gap: 12px;
}
.upd-modal-title {
    margin: 0;
    font-size: 17px;
}
.upd-modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
}
.shell {
    --topbar-h: 72px;
    display: flex;
    width: 100%;
    height: 100%;
    background: var(--shell-surface);
    /* 全站唯一一层玻璃模糊（缝隙模糊更深 bug 的根修）：此前 blur 只存在于各卡片
     * 自身的 backdrop-filter，卡与卡之间的缝隙无模糊层 → 直接透出 DWM Acrylic
     * 的原始桌面像素（更暗/更清晰），卡面却是模糊后的——「缝隙透出更深的一层」。
     * 模糊上收到壳层一次，卡面与缝隙透过同一层玻璃，亮度/纹理完全一致；
     * 卡片从此只做半透色（见 ui-system.css 的 .card 规则），不再自带 blur。 */
    -webkit-backdrop-filter: blur(16px) saturate(85%);
    backdrop-filter: blur(16px) saturate(85%);
    position: relative;
    z-index: 1;
    overflow: hidden;
    border: 1px solid color-mix(in srgb, var(--border) 80%, transparent);
    border-radius: var(--radius-md);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.12);
}
/* 自定义背景层：垫底铺满，不拦截交互 */
.app-bg {
    position: fixed;
    inset: 0;
    z-index: 0;
    pointer-events: none;
}
/* 激活自定义背景时界面底色透出背景层 */
.shell.has-bg {
    background: var(--shell-surface);
}
@supports not ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px))) {
    .shell {
        background: var(--bg);
    }
}

/* ---------------- 左侧边栏 ---------------- */
.sidebar {
    width: var(--sidebar-w);
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    background: color-mix(in srgb, var(--bg-2) 92%, transparent);
    border-right: 1px solid var(--border);
    /* Let Chromium compose the sidebar normally. Forcing a translated,
     backface-hidden surface retains stale navigation pixels after scrolling
     and minimum-window layout changes. The moving highlight keeps its own
     transform and transition below. */
}

.logo-area {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: var(--topbar-h);
    padding: 0 var(--space-4);
    flex-shrink: 0;
}
.brand-head {
    width: 42px;
    height: 42px;
    flex-shrink: 0;
    image-rendering: pixelated;
    border-radius: var(--radius-md);
    border: 1px solid rgba(255, 255, 255, 0.26);
    box-shadow: 0 3px 12px rgba(0, 0, 0, 0.18);
}
.logo-text {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
}
.logo-name {
    font-family: 'Segoe UI Variable Display', 'Segoe UI', sans-serif;
    font-size: var(--text-xl);
    font-weight: 700;
    letter-spacing: 2px;
    line-height: 1.2;
    color: var(--text);
}
.logo-version {
    align-self: flex-end;
    padding-right: 2px;
    font-size: var(--text-xs);
    color: var(--accent-2);
    opacity: 0.85;
}

.nav {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-1) var(--space-3) var(--space-3);
    overflow-y: auto;
    position: relative;
}
.nav-item {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    height: var(--row-h);
    padding: 0 var(--space-4);
    border: none;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--sidebar-text);
    font-size: var(--text-md);
    font-family: inherit;
    cursor: pointer;
    transition:
        color var(--motion-fast) ease,
        background var(--motion-fast) ease;
    flex-shrink: 0;
    position: relative;
    z-index: 1;
}
.nav-item:hover {
    background: transparent;
    color: var(--text);
}
.nav-item.active {
    background: transparent;
    color: color-mix(in srgb, var(--text) 84%, var(--accent));
}
.nav-bubble,
.nav-selection {
    width: 100%;
    height: var(--row-h);
    transform-origin: top left;
    transition:
        transform var(--motion-normal) var(--ease-out),
        opacity var(--motion-fast) ease;
    will-change: transform, opacity;
}
.nav-bubble {
    position: absolute;
    top: 0;
    left: 0;
    pointer-events: none;
    border-radius: var(--radius-md);
    background: linear-gradient(
        135deg,
        color-mix(in srgb, var(--accent-soft) 80%, transparent),
        var(--hover)
    );
    border: none;
    box-shadow: 0 3px 12px #00000008;
}
.nav-selection {
    position: absolute;
    top: 0;
    left: 0;
    pointer-events: none;
    border-radius: var(--radius-md);
    box-shadow: inset 3px 0 0 var(--accent);
    z-index: 2;
}
@media (prefers-reduced-motion: reduce) {
    .nav-bubble,
    .nav-selection {
        transition: none;
    }
}
.nav-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    flex-shrink: 0;
}
.nav-icon :deep(svg) {
    width: 16px;
    height: 16px;
    display: block;
}
.nav-label {
    font-weight: 500;
}
.nav-item.active .nav-label {
    font-weight: 600;
}
.nav-parent.group-active {
    color: var(--text);
}

/* 资源管理子级菜单 */
.nav-parent .nav-caret {
    width: 16px;
    height: 16px;
    margin-left: auto;
    flex-shrink: 0;
    transition: transform var(--motion-normal) var(--ease-out);
    opacity: 0.7;
}
.nav-parent .nav-caret.open {
    transform: rotate(90deg);
}
/* 分组小标题：低对比、小字，只做分节提示不抢焦点（对齐 PCL 的分节标题） */
.nav-group-title {
    display: block;
    margin: var(--space-4) 0 var(--space-1);
    padding: 0 var(--space-3);
    font-size: var(--text-xs);
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--text-dim);
    opacity: 0.72;
    text-transform: none;
    user-select: none;
}
.nav > .nav-group-title:first-of-type {
    margin-top: var(--space-1);
}
/* 子菜单统一展开，避免多次延迟让最后几项迟迟不可用。 */
.nav-sub {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    margin: 0;
    transition:
        grid-template-rows var(--motion-normal) var(--ease-out),
        opacity 0.22s ease,
        margin var(--motion-normal) var(--ease-out);
}
.nav-sub.open {
    grid-template-rows: 1fr;
    opacity: 1;
    margin: var(--space-1) 0;
}
.nav-sub-inner {
    overflow: hidden;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-height: 0;
}
.nav-sub .nav-sub-item {
    opacity: 0;
    transform: translateY(-4px);
    transition:
        opacity var(--motion-fast) ease,
        transform var(--motion-normal) var(--ease-out);
    transition-delay: 0s;
}
.nav-sub.open .nav-sub-item {
    opacity: 1;
    transform: translateY(0) scale(1);
    transition-delay: 0s;
}
@media (prefers-reduced-motion: reduce) {
    .nav-sub,
    .nav-sub .nav-sub-item {
        transition: none;
    }
}
.nav-sub-item {
    height: var(--ctl-h);
    padding-left: var(--space-6);
    font-size: var(--text-sm);
    position: relative;
}
.nav-sub-item .nav-icon {
    width: 17px;
    height: 17px;
}

.sidebar-health {
    display: grid;
    grid-template-columns: 8px minmax(0, 1fr) 14px;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--row-h);
    margin: var(--space-3);
    padding: 0 var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--card) 48%, transparent);
    color: var(--text-dim);
    font-family: inherit;
    font-size: var(--text-xs);
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    -webkit-app-region: no-drag;
}
.sidebar-health:hover {
    background: var(--card-2);
    color: var(--text);
}
.sidebar-health i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
    box-shadow: 0 0 0 3px var(--ok-soft);
}
.sidebar-health.is-busy i {
    background: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
}
.sidebar-health.is-error i {
    background: var(--danger);
    box-shadow: 0 0 0 3px var(--danger-soft);
}
.sidebar-health span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.sidebar-health svg {
    width: 14px;
    height: 14px;
}

/* ---------------- 右侧区域 ---------------- */
.main-area {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
}

/* 顶部栏 */
.topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    height: var(--topbar-h);
    flex-shrink: 0;
    padding: 0 var(--space-5);
    border-bottom: 1px solid var(--border);
    background: color-mix(in srgb, var(--bg-2) 78%, transparent);
    -webkit-app-region: drag;
}
/* 个性化编辑模式：顶栏不再是拖拽区，点击可落到 DOM 选中顶栏板块（退出编辑恢复拖拽） */
.shell.edit-mode .topbar {
    -webkit-app-region: no-drag;
}

.top-back {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    border: 1px solid color-mix(in srgb, var(--border) 70%, transparent);
    border-radius: var(--radius-sm);
    background: var(--card-2);
    color: var(--text-dim);
    cursor: pointer;
    -webkit-app-region: no-drag;
}
.top-back:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--border-strong);
}
.top-back:disabled {
    opacity: 0.62;
    cursor: default;
}
.top-back svg {
    /* 顶栏图标统一 16px：此前 back=16 / btn=15 / icon-btn=17 / win=15 四套，高低不齐 */
    width: 16px;
    height: 16px;
}

.topbar-spacer {
    flex: 1;
    min-width: 0;
    align-self: stretch;
}
@media (max-width: 1050px) {
    .topbar-spacer {
        overflow: hidden;
    }
    .topbar-spacer > .creator-motto {
        visibility: hidden;
    }
    .top-actions {
        flex-shrink: 0;
    }
    .top-actions .top-btn {
        white-space: nowrap;
        flex-shrink: 0;
        padding-inline: 6px;
        gap: 4px;
    }
}
.top-actions {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    -webkit-app-region: no-drag;
}
.top-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    height: 32px;
    padding: 0 var(--space-3);
    border: none;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-dim);
    font-size: var(--text-sm);
    font-family: inherit;
    cursor: pointer;
    transition:
        background 0.15s ease,
        color 0.15s ease;
}
.top-btn:hover {
    background: var(--card-2);
    color: var(--accent-2);
}
.top-btn svg {
    width: 16px;
    height: 16px;
}

.top-icon-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border: none;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
    transition:
        background 0.15s ease,
        color 0.15s ease;
}
.top-icon-btn:hover {
    background: var(--card-2);
    color: var(--text);
}
.top-icon-btn svg {
    width: 16px;
    height: 16px;
}
.bell-dot {
    position: absolute;
    top: 7px;
    right: 8px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    border: 1.5px solid var(--bg-2);
}
/* 后台发现的更新：与铃铛同一套红点语言，但用强调色描边区分「有可做的事」 */
.upd-avail-btn {
    position: relative;
    color: var(--accent-2);
}
.upd-avail-btn:hover:not(:disabled) {
    color: var(--accent);
}
.upd-avail-dot {
    position: absolute;
    top: 7px;
    right: 8px;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    border: 1.5px solid var(--bg-2);
}
.dl-badge.compact {
    position: absolute;
    top: 2px;
    right: 0;
    min-width: 14px;
    height: 14px;
    font-size: var(--text-xs);
}

/* 通知中心面板（Teleport 到 body，fixed 定位） */
.notice-mask {
    position: fixed;
    inset: 0;
        z-index: var(--z-drawer);
}
.notes-panel {
    width: 380px;
    max-height: 480px;
}
.notes-list {
    overflow-y: auto;
    padding: 2px var(--space-4) var(--space-4);
}
.note-version + .note-version {
    margin-top: var(--space-3);
    border-top: 1px dashed var(--border);
    padding-top: var(--space-3);
}
.note-head {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
    margin: 0 0 var(--space-2);
}
.note-ver {
    font-weight: 700;
    font-size: var(--text-sm);
}
.note-changes {
    margin: 0;
    padding-left: var(--space-4);
    line-height: 1.7;
    font-size: var(--text-xs);
    color: var(--text);
}
.notice-panel {
    --notice-panel-inset: max(
        var(--space-4),
        env(safe-area-inset-left, 0px),
        env(safe-area-inset-right, 0px)
    );
    position: fixed;
    top: 82px;
    right: var(--notice-panel-inset);
    width: 360px;
    max-height: 520px;
        z-index: var(--z-drawer);
    display: flex;
    flex-direction: column;
    background: color-mix(in srgb, var(--card-solid, var(--card)) 94%, transparent);
    -webkit-backdrop-filter: blur(16px) saturate(85%);
    backdrop-filter: blur(16px) saturate(85%);
    -webkit-app-region: no-drag;
    isolation: isolate;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: var(--shadow-lg);
    overflow: hidden;
    max-width: calc(
        100vw - var(--notice-panel-inset) - var(--notice-panel-inset)
    );
}
.notice-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-4) var(--space-5);
    border-bottom: 1px solid var(--border);
}
.notice-title {
    font-size: var(--text-md);
    font-weight: 700;
}
.notice-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 96px;
    padding: var(--space-4);
    text-align: center;
    color: var(--text-dim);
    font-size: var(--text-sm);
}
.notice-list {
    overflow-y: auto;
}
/* 下载中心 */
.dl-toggle {
    position: relative;
}
.dl-badge {
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: var(--text-xs);
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
}
.dl-panel {
    width: 440px;
    max-height: 560px;
}
.dl-item {
    padding: var(--space-4) var(--space-5);
    border-bottom: 1px solid var(--border);
    transition: background var(--motion-fast) ease;
}
.dl-item:hover {
    background: var(--hover);
}
.dl-item-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
}
.dl-actions {
    display: inline-flex;
    gap: 4px;
    flex: none;
}
.dl-title {
    font-size: var(--text-sm);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.dl-sub {
    margin-top: var(--space-1);
    font-size: var(--text-xs);
    line-height: 1.5;
    word-break: break-all;
}
.dl-error .dl-title {
    color: var(--danger);
}
.dl-bar {
    margin-top: var(--space-2);
    height: 5px;
    border-radius: 999px;
    background: var(--card-2);
    overflow: hidden;
}
.dl-bar-fill {
    height: 100%;
    border-radius: 999px;
    background: linear-gradient(90deg, var(--accent-2), var(--accent));
    transition: width 0.3s ease;
}
.dl-stages {
    display: grid;
    gap: var(--space-3);
    margin-top: var(--space-4);
}
.dl-stage {
    min-width: 0;
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    /* 面板内子区块：描边分组即可，不再叠一层底（同页内一致的「块上有块」问题） */
    background: transparent;
}
.dl-stage-heading {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: var(--text-xs);
    font-weight: 600;
}
.dl-stage-detail {
    overflow-wrap: anywhere;
    white-space: normal;
    line-height: 1.5;
    font-size: var(--text-xs);
    margin-top: 3px;
}
.dl-stage .dl-bar {
    height: 3px;
    margin-top: 6px;
}
.dl-stage.is-done .dl-stage-heading {
    color: var(--accent);
}
.dl-bar.is-indeterminate .dl-bar-fill {
    animation: dl-indeterminate 1.25s ease-in-out infinite;
}
@keyframes dl-indeterminate {
    from {
        transform: translateX(-120%);
    }
    to {
        transform: translateX(320%);
    }
}
.dl-dismiss {
    border: none;
    background: transparent;
    color: var(--text-dim);
    font-size: var(--text-md);
    cursor: pointer;
    padding: 0 4px;
    line-height: 1;
}
.dl-dismiss:hover {
    color: var(--text);
}
/* 启动失败弹窗 */
.launchfail-modal {
    width: 480px;
}
.launchfail-text {
    font-size: var(--text-sm);
    line-height: 1.7;
    color: var(--text-dim);
    word-break: break-all;
    max-height: 220px;
    overflow-y: auto;
    white-space: pre-wrap;
}
/* 崩溃诊断原因列表：与通用文案同区，逐条列出可能原因 */
.crash-reasons {
    margin: 0;
    padding: 0;
    list-style: none;
    max-height: 220px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
}
.crash-reasons li {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card);
    font-size: var(--text-sm);
    line-height: 1.6;
}
.crash-reasons strong {
    color: var(--text);
    font-weight: 600;
}
.crash-reasons span {
    color: var(--text-dim);
    word-break: break-all;
}
/* 崩溃自愈建议：卡片式按钮，标题 + 影响说明 */
.crash-fixes {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    max-height: 200px;
    overflow-y: auto;
}
.crash-fixes-head {
    font-size: var(--text-xs);
    color: var(--text-dim);
}
.crash-fix {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card);
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: border-color 0.15s ease, background 0.15s ease;
}
.crash-fix:hover:not(:disabled) {
    border-color: var(--accent);
    background: var(--card-2);
}
.crash-fix:disabled {
    opacity: 0.5;
    cursor: default;
}
.crash-fix-title {
    font-size: var(--text-sm);
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: var(--space-2);
}
/* caution 档标记：会禁用 mod，点击后还要二次确认 */
.crash-fix-risk {
    font-size: var(--text-xs);
    font-weight: 400;
    color: var(--danger);
    border: 1px solid currentColor;
    border-radius: 999px;
    padding: 0 6px;
    line-height: 1.5;
}
.crash-fix-detail {
    font-size: var(--text-xs);
    color: var(--text-dim);
    word-break: break-all;
}
.notice-item {
    display: flex;
    gap: var(--space-3);
    min-height: var(--row-h);
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border);
    font-size: var(--text-sm);
    cursor: default;
}
/* 只有带「查看原因」的通知行表达可操作语义；普通通知不呈现点击反馈。 */
.notice-item.is-actionable {
    cursor: pointer;
    transition: background var(--motion-fast) ease;
}
.notice-item.is-actionable:hover,
.notice-item.is-actionable:focus-within {
    background: var(--hover);
}
.notice-item:last-child {
    border-bottom: none;
}
.notice-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    margin-top: var(--space-1);
    flex-shrink: 0;
    background: var(--accent);
}
.notice-success .notice-dot {
    background: var(--ok);
}
.notice-error .notice-dot {
    background: var(--danger);
}
.notice-body {
    min-width: 0;
}
.notice-text {
    line-height: 1.5;
    word-break: break-all;
}
.notice-time {
    font-size: var(--text-xs);
    color: var(--text-dim);
}

.top-divider {
    width: 1px;
    height: 20px;
    background: var(--border);
    margin: 0 8px;
    flex-shrink: 0;
}

.win-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 38px;
    height: var(--ctl-h);
    border: none;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
    transition:
        background 0.15s ease,
        color 0.15s ease;
}
.win-btn svg {
    width: 16px;
    height: 16px;
}
.win-btn:hover {
    background: var(--card-2);
    color: var(--text);
}
.win-close:hover {
    background: var(--danger);
    color: #fff;
}

/* 内容区 */
.content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-gutter: stable;
    padding: var(--space-5);
}
.route-loading-head {
    display: grid;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
}
.route-loading-head span,
.route-loading-head i {
    display: block;
    height: 18px;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--text) 9%, var(--card));
}
.route-loading-head span {
    width: 180px;
    height: 26px;
}
.route-loading-head i {
    width: min(420px, 60%);
}

/* 整合包导入进度：吸附在内容区顶部，与页内容同宽（不浮在页面上，不遮挡操作） */
.content-pack-progress {
    position: sticky;
    top: 0;
    z-index: 2;
    margin: calc(var(--space-1) * -1) 0 var(--space-3);
    padding-bottom: var(--space-1);
    background: linear-gradient(to bottom, var(--bg) 70%, transparent);
}
.import-progress {
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--surface-content);
    -webkit-backdrop-filter: blur(16px) saturate(85%);
    backdrop-filter: blur(16px) saturate(85%);
}
.ip-head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
    font-size: var(--text-sm);
}
.ip-title {
    font-weight: 600;
}
.ip-pct {
    margin-left: auto;
    color: var(--text-dim);
    font-size: var(--text-xs);
    font-variant-numeric: tabular-nums;
}
.ip-text {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: var(--space-2) 0 0;
    color: var(--text-dim);
    font-size: var(--text-xs);
}
.ip-stage {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
}

@media (max-width: 1080px) {
    .shell {
        --topbar-h: 68px;
    }
    .content {
        padding: var(--space-4);
    }
}

/* ---------------- 整合包拖入遮罩 ---------------- */
.drop-mask {
    position: fixed;
    inset: 0;
        z-index: var(--z-modal);
    display: flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    -webkit-backdrop-filter: blur(16px) saturate(85%);
    backdrop-filter: blur(16px) saturate(85%);
    pointer-events: none; /* 遮罩不拦截拖拽事件，避免 dragleave 闪烁 */
}
.drop-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-7);
    border: 2px dashed var(--accent);
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--accent) 8%, var(--card));
    color: var(--accent);
}
.drop-box svg {
    width: 48px;
    height: 48px;
}
.drop-title {
    font-size: var(--text-lg);
    font-weight: 600;
}

/* ---------------- 移动端适配（Android 横屏手机） ----------------
   设计原则：应用感 = 固定一屏 + 常驻侧栏 + 局部滚动。
   侧栏常驻为 64px 图标竖条（FCL/ZL2 同款），不做折叠抽屉；
   资源管理子项以浮层 popover 展开（局部交互）。
   桌面端不受影响：本块全部挂在 html[data-platform='android'] 下。 */
.nav-toggle,
.nav-backdrop {
    display: none;
}

html[data-platform='android'] .shell {
    border: none;
    border-radius: 0;
}
/* 侧栏常驻：图标 + 文字（对应桌面端左侧选择条，宽度收敛） */
html[data-platform='android'] .sidebar {
    width: 168px;
    flex-shrink: 0;
    /* 背景延伸进状态栏后面（全屏），logo 避开挖孔/时钟——随主题变色，无割裂 */
    padding-top: var(--sat, 0px);
}
html[data-platform='android'] .logo-area {
    height: 52px;
    padding: 0 var(--space-3);
    gap: var(--space-2);
}
html[data-platform='android'] .brand-head {
    width: 28px;
    height: 28px;
}
html[data-platform='android'] .logo-text .logo-name {
    font-size: var(--text-md);
}
html[data-platform='android'] .logo-text .logo-version {
    font-size: 10px;
}
html[data-platform='android'] .nav {
    padding: 4px 8px;
}
html[data-platform='android'] .nav-group-title {
    display: none;
}
html[data-platform='android'] .nav-item {
    height: 40px;
    padding: 0 12px;
    gap: var(--space-2);
}
html[data-platform='android'] .nav-label {
    font-size: var(--text-sm);
}
html[data-platform='android'] .nav-caret {
    display: none;
}
/* 资源管理子菜单：侧栏内联展开（桌面同款交互，不做覆盖式 popover） */
html[data-platform='android'] .nav {
    overflow-y: auto;
    scrollbar-width: none;
}
/* 状态条在竖条里放不下，通知入口已在顶栏铃铛 */
html[data-platform='android'] .sidebar-health {
    display: none;
}
/* 顶栏：48px 窄条 + 账号 chip */
html[data-platform='android'] .topbar {
    height: calc(48px + var(--sat, 0px));
    padding: var(--sat, 0px) var(--space-2) 0;
    gap: var(--space-1);
    -webkit-app-region: no-drag;
}
html[data-platform='android'] .top-btn {
    padding: 0 var(--space-2);
}
html[data-platform='android'] .topbar-spacer {
    visibility: hidden;
}
html[data-platform='android'] .top-back {
    width: 40px;
    height: 40px;
}
/* 账号 chip（仅 Android 模板渲染） */
.top-account .top-account-name {
    max-width: 110px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: var(--text-sm);
    font-weight: 650;
}
html[data-platform='android'] .content {
    position: relative;
    padding: 8px;
    /* 底部让出手势条区域（背景为页面底色，随主题） */
    padding-bottom: calc(var(--space-2) + var(--sab, 0px));
}
/* 功能页页头压缩：手机横屏高度宝贵，标题降级、页头占高减半 */
html[data-platform='android'] .page-title {
    font-size: var(--text-lg);
}
html[data-platform='android'] .page-head {
    margin-bottom: 8px;
}
/* 控件高度回落到 40px（保持触控下限，给列表更多可视行数） */
html[data-platform='android'] {
  --ctl-h: 40px;
  --row-h: 40px;
}
</style>
