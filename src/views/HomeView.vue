<script setup lang="ts">
import { openInstanceCenter } from '../instanceCenter';
import { appearancePreview } from '../visualDesign';
import BrandMicrosoft from '../components/BrandMicrosoft.vue';
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch } from 'vue';
import { activeCarouselKeys, carouselDuration } from '@shared/appearancePolicy';
import { useMotion } from '../motion';
import { CarouselPlayback } from '@shared/carouselPlayback';
import {
    errText,
    exportLaunchLogs,
    exportLaunchScript,
    shareLogsToMclogs,
    getSkinProfile,
    getSettings,
    saveSettings,
    launchGame,
    restartGame,
    cancelGameRestart,
    listJava,
    setVersionJava,
    openDir,
    removeVersion,
    renameVersion,
    selectDir,
    setDownloadFolder,
    showFolderContextMenu
} from '../api';
import {
    selectedInstance,
    activeInstalled,
    selectInstance,
    displayVersionName,
    displayVersionSub,
    fmtLastPlayed,
    isFavorite,
    openSettings,
    progressMono,
    refreshInstalled,
    renameLastPlayed,
    sortWithFavorite,
    store,
    toast,
    toggleFavorite,
    versionIconUrl
} from '../store';
import Avatar from '../components/Avatar.vue';
import { skinSiteIconUrl } from '../skinSiteIcons';
import AppMenu, { type AppMenuItem } from '../components/AppMenu.vue';
import AppModal from '../components/AppModal.vue';
import ConfirmModal from '../components/ConfirmModal.vue';
import EmptyState from '../components/EmptyState.vue';
import UiGlyph from '../components/UiGlyph.vue';
import HeroSceneCanvas from '../components/HeroSceneCanvas.vue';
import type { HeroSceneEntry } from '../heroScenes';
import SkinViewer3D from '../components/SkinViewer3D.vue';
import CreatorCard from '../components/CreatorCard.vue';
import LaunchHeatmap from '../components/LaunchHeatmap.vue';
// 手机触屏没有 hover 引导，死按钮等于断路：无实例时按钮保持可点并给出引导
const isAndroid = window.kamucl.platform === 'android';
import type {
    GameFolder,
    ImageFit,
    InstalledVersion,
    JavaInfo,
    ProfileSkins,
    SkinVariant
} from '@shared/types';
import { trackBootTask } from '../bootTasks';
import { managedImageUrl } from '../managedAssets';
import { builtInLaunchImages } from '../launchImages';
import { launchWithMinecraft2ShellCheck } from '../minecraft2ShellLaunch';

const LAST_VERSION_KEY = 'kamucl.lastVersion';

// ---------------- 当前实例与展示图 ----------------
const selectedId = computed({
    get: () => store.resourceVersionId,
    set: (id) => {
        store.resourceVersionId = id;
    }
});
const currentVersion = selectedInstance;
const versionLabel = (version: InstalledVersion) => displayVersionName(version);
const cap = (value: string) => value.charAt(0).toUpperCase() + value.slice(1);
const loaderText = (version: InstalledVersion) =>
    version.loader
        ? `${version.loader === 'neoforge' ? 'NeoForge' : cap(version.loader)} ${version.loaderVersion ?? ''}`.trim()
        : // 原版实例按版本形态判型：快照挂「正式版」徽章=自相矛盾（26.4-snapshot-5 / 23w14a / rc）
          vanillaTypeText(version.mcVersion);
const vanillaTypeText = (mcVersion?: string) => {
    const v = mcVersion ?? '';
    if (/snapshot/i.test(v) || /^\d{2}w\d{1,2}[a-z]/i.test(v)) return '快照版';
    if (/-pre\d/i.test(v) || /-rc\d/i.test(v)) return '预发布版';
    return '正式版';
};
// 与下方实例卡片共用命名规则；技术版本只读真实元数据，不从名称推断。
const heroName = computed(() =>
    currentVersion.value ? versionLabel(currentVersion.value) : '选择游戏实例'
);
const heroVersion = computed(() => currentVersion.value?.mcVersion || '版本未知');

function fitCss(fit: ImageFit): 'fill' | 'contain' | 'cover' {
    return fit === 'fill' ? 'fill' : fit === 'fit' ? 'contain' : 'cover';
}

const failedBanners = ref(new Set<string>());
const globalBanners = computed(() => {
    const global = appearancePreview.value?.launchThumbnail;
    return activeCarouselKeys(global).map((path) => {
        const bundled = builtInLaunchImages.find((image) => image.key === path);
        return {
            path,
            src: bundled?.src ?? managedImageUrl(path),
            fit: fitCss(global?.fit ?? 'crop'),
            custom: !bundled
        };
    });
});
const instanceBanners = computed(() => {
    const version = currentVersion.value;
    if (version?.thumbnail) {
        return [
            {
                path: version.thumbnail,
                src: managedImageUrl(version.thumbnail),
                fit: fitCss(version.thumbnailFit ?? 'crop'),
                custom: true
            }
        ];
    }
    return [];
});

const banners = computed(() => {
    const instance = instanceBanners.value.filter((item) => !failedBanners.value.has(item.path));
    return instance.length
        ? instance
        : globalBanners.value.filter((item) => !failedBanners.value.has(item.path));
});
const { decorativeActive } = useMotion();
watch(decorativeActive, (active) => (active ? startBannerTimer() : stopBannerTimer()));
const bannerIndex = ref(0);
const outgoingBanner = ref<number | null>(null);
const upcomingBanner = ref(0);
const bannerLayers = computed(() =>
    [...new Set([bannerIndex.value, upcomingBanner.value, outgoingBanner.value])]
        .filter((index): index is number => index !== null && !!banners.value[index])
        .sort((a, b) => a - b)
        .map((index) => ({ ...banners.value[index], index }))
);
let bannerTimer: ReturnType<typeof setInterval> | null = null;
let playback: CarouselPlayback | null = null;
let playbackKey = '';
/** Only current/next/outgoing DOM images own decoded resources. */
const readyBanners = new Set<string>();
function syncBannerResources() {
    upcomingBanner.value = playback?.upcomingIndex() ?? bannerIndex.value;
    const retained = new Set(bannerLayers.value.map((item) => item.src));
    for (const src of readyBanners) if (!retained.has(src)) readyBanners.delete(src);
}
function finishBannerExit(index: number, event: TransitionEvent) {
    if (
        event.propertyName === 'opacity' &&
        outgoingBanner.value === index &&
        bannerIndex.value !== index
    ) {
        outgoingBanner.value = null;
        syncBannerResources();
    }
}
const bannerScope = computed(() =>
    instanceBanners.value.some((item) => !failedBanners.value.has(item.path))
        ? `instance:${currentVersion.value?.folder}:${currentVersion.value?.id}`
        : 'global'
);

function stopBannerTimer() {
    if (playback && playbackKey) {
        try {
            localStorage.setItem(playbackKey, JSON.stringify(playback.bookmark(Date.now())));
        } catch {
            /* read-only storage */
        }
    }
    if (bannerTimer) clearInterval(bannerTimer);
    bannerTimer = null;
}

function startBannerTimer() {
    stopBannerTimer();
    outgoingBanner.value = null;
    if (showHeroAnimation.value) {
        // 动画模式不渲染图片层；书签在切回图片模式时由下方 watch 重启轮播续播。
        return;
    }
    if (!banners.value.length) {
        playback = null;
        playbackKey = '';
        bannerIndex.value = 0;
        upcomingBanner.value = 0;
        readyBanners.clear();
        return;
    }
    playbackKey =
        'kamucl.carousel.' +
        bannerScope.value +
        (appearancePreview.value?.launchThumbnail.randomPlayback ? '.random' : '');
    let saved;
    try {
        saved = JSON.parse(localStorage.getItem(playbackKey) ?? 'null');
    } catch {
        /* invalid bookmark */
    }
    const settings = appearancePreview.value?.launchThumbnail;
    playback = new CarouselPlayback(
        banners.value.map((item) => ({
            path: item.path,
            durationMs:
                1000 *
                carouselDuration(settings?.durations?.[item.path] ?? settings?.intervalSeconds)
        })),
        Date.now(),
        saved,
        settings?.randomPlayback === true
    );
    bannerIndex.value = playback.index;
    syncBannerResources();
    if (banners.value.length < 2 || !decorativeActive.value) return;
    bannerTimer = setInterval(() => {
        if (document.hidden || !playback) return;
        const nextIdx = playback.peekNext(Date.now());
        if (nextIdx !== playback.index && !readyBanners.has(banners.value[nextIdx]?.src ?? ''))
            return; // 下一张未就绪，下一拍再试
        const index = playback.tick(Date.now());
        if (index !== bannerIndex.value) {
            outgoingBanner.value = bannerIndex.value;
            bannerIndex.value = index;
            syncBannerResources();
        }
    }, 100);
}

watch(
    () =>
        JSON.stringify([
            instanceBanners.value,
            globalBanners.value,
            appearancePreview.value?.launchThumbnail.intervalSeconds,
            appearancePreview.value?.launchThumbnail.durations,
            appearancePreview.value?.launchThumbnail.randomPlayback
        ]),
    () => {
        failedBanners.value = new Set();
        startBannerTimer();
    }
);

function onBannerError(item: { custom: boolean; path: string }) {
    if (failedBanners.value.has(item.path)) return;
    failedBanners.value = new Set([...failedBanners.value, item.path]);
    bannerIndex.value = 0;
    startBannerTimer();
    toast('已跳过不可用的启动卡图片；仅显示已勾选且可用的图片', 'error');
}

// ---------------- 启动、设置与日志 ----------------
const launching = computed(() => store.launchState?.status === 'launching');
const running = computed(() => store.launchState?.status === 'running');
// 进程已拉起、游戏窗口尚未出现（PCL 同款阶段）
const waitingWindow = computed(() => store.launchState?.status === 'waiting-window');
const launchFailed = computed(
    () =>
        store.launchState?.status === 'error' ||
        (store.launchState?.status === 'exited' && store.launchState.code !== 0)
);
const percent = computed(() =>
    store.progress ? Math.round(progressMono(store.progress) * 100) : 0
);
const launchText = computed(() => {
    if (launching.value || waitingWindow.value) return store.progress?.text || '正在启动…';
    return running.value ? '再次启动' : launchFailed.value ? '重新启动' : '开始游戏';
});

// ---------------- 首页启动卡像素动画（背景类型 = 像素动画时替代图片轮播） ----------------
// 场景渲染在后端 hero_scenes（vendor 自 LumilioCL，起飞为 WUHUICL 原创）；
// HeroSceneCanvas 持有时钟并画帧，这里只决定模式、联动悬停/启动进度。
const heroAnimationMode = computed(() => appearancePreview.value?.launchThumbnail?.mode !== 'image');
const heroFallback = ref(false);
const showHeroAnimation = computed(() => heroAnimationMode.value && !heroFallback.value);
const heroHovered = ref(false);
const launchHovered = ref(false);
/** 当前场景信息行（HeroSceneCanvas 上报；背景类型为像素动画时显示在卡片左侧）。 */
const heroSceneInfo = ref<HeroSceneEntry | null>(null);
const heroLoading = computed(() => ({
    active: launching.value || waitingWindow.value,
    progress: Math.min(1, Math.max(0, percent.value / 100))
}));
const heroDimmed = computed(() => running.value);
const heroAnimationSpeed = computed(() => {
    const speed = appearancePreview.value?.launchThumbnail.animation?.speed;
    return typeof speed === 'number' && speed > 0 ? Math.min(3, speed) : 1;
});
const heroDwellSeconds = computed(() => {
    const dwell = appearancePreview.value?.launchThumbnail.animation?.dwellSeconds;
    return typeof dwell === 'number' && dwell > 0 ? Math.min(60, dwell) : 9.5;
});
const heroInstanceKey = computed(
    () => `${currentVersion.value?.folder ?? ''}/${currentVersion.value?.id ?? ''}`
);
function onHeroFallback(reason: string) {
    heroFallback.value = true;
    toast('像素动画暂不可用，已切回图片轮播：' + reason, 'error');
}
watch(showHeroAnimation, (active) => {
    // 动画↔图片模式切换：回到图片模式时重启轮播（含书签续播）。
    if (!active) startBannerTimer();
});
watch(heroAnimationMode, (mode) => {
    if (mode) heroFallback.value = false; // 切回动画模式时重置，给渲染器一次重试
});

// ---------------- 快捷行悬浮浮块（跟随指针在三格间平滑滑动） ----------------
const runtimeHover = ref(-1);
const runtimeStrip = ref<HTMLElement | null>(null);
const runtimeBlob = reactive({ left: 0, width: 0 });
function updateRuntimeBlob() {
    const strip = runtimeStrip.value;
    if (!strip || runtimeHover.value < 0) return;
    const items = strip.querySelectorAll<HTMLElement>('.runtime-item');
    const target = items[runtimeHover.value];
    if (!target) return;
    runtimeBlob.left = target.offsetLeft;
    runtimeBlob.width = target.offsetWidth;
}
watch(runtimeHover, () => nextTick(updateRuntimeBlob));
const runtimeBlobStyle = computed(() => ({
    left: runtimeBlob.left + 'px',
    width: runtimeBlob.width + 'px'
}));

const heroStatus = computed(() => {
    const version = currentVersion.value;
    if (!version) return { text: '等待选择', tone: 'idle' };
    if (running.value) return { text: '游戏运行中', tone: 'running' };
    if (waitingWindow.value) return { text: '正在等待窗口出现', tone: 'running' };
    if (launching.value) return { text: '正在准备', tone: 'running' };
    if (launchFailed.value || version.failed || version.incomplete) {
        return { text: '需要检查', tone: 'error' };
    }
    return { text: '就绪', tone: 'ready' };
});

const relaunchConfirm = ref<{ version: InstalledVersion; createCommandWorld: boolean } | null>(
    null
);
const instanceFolder = (version: InstalledVersion) =>
    version.folder ?? store.settings?.activeFolder ?? store.settings?.gameDir ?? '';
const sameInstance = (
    left: Pick<InstalledVersion, 'id' | 'folder'> | null | undefined,
    right: Pick<InstalledVersion, 'id' | 'folder'>
) => !!left && left.id === right.id && (left.folder ?? '') === (right.folder ?? '');
async function confirmRelaunch() {
    const confirmation = relaunchConfirm.value;
    if (!confirmation || launching.value || waitingWindow.value) return;
    relaunchConfirm.value = null;
    await startVersion(confirmation.version, confirmation.createCommandWorld, true);
}

async function startVersion(
    version: InstalledVersion,
    createCommandWorld = false,
    force = false
) {
    if (!version.id) return;
    // 多开支持：「正在启动/等待窗口」重复点击拦截；已有游戏运行中再启动需二次确认
    if (launching.value || waitingWindow.value) {
        toast('正在启动中，请稍候', 'info');
        return;
    }
    if (running.value && !force) {
        if (!relaunchConfirm.value) relaunchConfirm.value = { version, createCommandWorld };
        return;
    }
    if (!store.selectedAccount) {
        toast('请先在账户页选择或添加账号', 'error');
        store.currentView = 'accounts';
        return;
    }
    const folder = instanceFolder(version);
    await launchWithMinecraft2ShellCheck(
        { id: version.id, folder, createCommandWorld },
        async () => {
            // 非当前目录的卡片也必须先切到目标目录，再把同一组 id+folder 交给启动通道。
            await selectInstance(version.id, folder);
            store.launchingVersionId = version.id;
            store.launchingFolder = folder;
            store.launchState = { status: 'launching', text: '正在准备启动…' };
            try {
                await launchGame(version.id, undefined, folder, createCommandWorld);
            } catch (error) {
                store.launchState = { status: 'error', text: errText(error) };
                throw error;
            }
        }
    );
}

const restartBusy = ref(false);
const restartConfirm = ref<{ id: string; folder: string; token: string } | null>(null);
async function quickRestart(version: InstalledVersion, token?: string) {
    if (restartBusy.value) return;
    restartBusy.value = true;
    closeCardMenu();
    try {
        const folder = instanceFolder(version);
        const result = await restartGame(version.id, folder, token);
        restartConfirm.value = result.requiresForce
            ? { id: version.id, folder, token: result.forceToken! }
            : null;
        if (!result.requiresForce) toast('已确认退出并重新启动同一实例', 'success');
    } catch (e) {
        toast('重启失败：' + errText(e), 'error');
        restartConfirm.value = null;
    } finally {
        restartBusy.value = false;
    }
}
async function cancelRestartPrompt() {
    await cancelGameRestart();
    restartConfirm.value = null;
}

async function onLaunchClick() {
    if (launching.value || waitingWindow.value) return;
    const version = currentVersion.value;
    // 移动端：未选实例不做静默 disabled，给出提示并直接带到版本管理
    if (!version && isAndroid) {
        toast('请先选择或下载一个游戏实例', 'info');
        openVersionSettings();
        return;
    }
    if (version) await startVersion(version);
}

function openVersionSettings() {
    if (selectedId.value) localStorage.setItem(LAST_VERSION_KEY, selectedId.value);
    store.currentView = 'game';
}

const logOpen = ref(false);
const logBody = ref<HTMLElement | null>(null);
const exportingLogs = ref(false);

watch(
    () => store.logs.length,
    async () => {
        if (!logOpen.value) return;
        await nextTick();
        if (logBody.value) logBody.value.scrollTop = logBody.value.scrollHeight;
    }
);

async function exportFailureLogs() {
    if (exportingLogs.value) return;
    exportingLogs.value = true;
    try {
        const saved = await exportLaunchLogs(
            store.launchingVersionId || selectedId.value,
            store.launchingFolder || currentVersion.value?.folder
        );
        if (saved) toast(`错误日志已导出：${saved}`, 'success');
    } catch (error) {
        toast(`导出失败：${errText(error)}`, 'error');
    } finally {
        exportingLogs.value = false;
    }
}

/** 分享 latest.log 到 mclo.gs：成功后复制链接到剪贴板 */
const sharingLogs = ref(false);
async function shareLogs() {
    if (sharingLogs.value) return;
    sharingLogs.value = true;
    try {
        const result = await shareLogsToMclogs(
            store.launchingVersionId || selectedId.value,
            store.launchingFolder || currentVersion.value?.folder
        );
        const copied = await navigator.clipboard.writeText(result.url).then(
            () => true,
            () => false
        );
        toast(
            copied
                ? `已上传 mclo.gs，链接已复制：${result.url}`
                : `已上传 mclo.gs，请手动复制链接：${result.url}`,
            copied ? 'success' : 'info'
        );
    } catch (error) {
        toast(errText(error), 'error');
    } finally {
        sharingLogs.value = false;
    }
}

/** 导出最近一次启动的完整命令为 .bat（HMCL/PCL 同款排障利器） */
const exportingScript = ref(false);
async function exportScript(version: InstalledVersion) {
    if (exportingScript.value) return;
    exportingScript.value = true;
    try {
        const saved = await exportLaunchScript(version.id, instanceFolder(version));
        if (saved) toast(`启动脚本已导出：${saved}`, 'success');
    } catch (error) {
        toast(errText(error), 'error');
    } finally {
        exportingScript.value = false;
    }
}

// ---------------- Java 与内存摘要 ----------------
const javas = ref<JavaInfo[]>([]);
const javaChecked = ref(false);
const javaText = computed(() => {
    if (currentVersion.value?.javaAuto) return '自动选择';
    const versionJava =
        currentVersion.value?.javaPath ||
        (!store.settings?.javaAuto ? store.settings?.javaPath : '');
    if (versionJava) {
        const match = javas.value.find((java) => java.path === versionJava);
        return match
            ? `Java ${match.version} (${match.architecture ?? (match.is64Bit ? '64-bit' : '32-bit')})`
            : versionJava;
    }
    return '自动选择';
});
const javaPicker = ref<{ id: string; folder?: string; name: string; choice: string } | null>(null);
const javaSaving = ref(false);
function openJavaPicker() {
    const version = currentVersion.value;
    if (!version) {
        openSettings('java');
        return;
    }
    javaPicker.value = {
        id: version.id,
        folder: version.folder,
        name: versionLabel(version),
        choice: version.javaAuto ? '@auto' : version.javaPath || '@inherit'
    };
    void loadJavaSummaryImpl();
}
async function saveJavaChoice() {
    const target = javaPicker.value;
    if (!target || javaSaving.value) return;
    javaSaving.value = true;
    try {
        await setVersionJava(
            target.id,
            target.choice.startsWith('@') ? '' : target.choice,
            target.choice === '@auto',
            target.folder
        );
        await refreshInstalled();
        javaPicker.value = null;
        toast('已更新此实例的 Java 选择', 'success');
    } catch (error) {
        toast('保存失败：' + errText(error), 'error');
    } finally {
        javaSaving.value = false;
    }
}
const memoryText = computed(() => {
    // 与设置实时同步：开启自动分配显示「自动」，关闭显示手动数值
    if (store.settings?.memoryAuto === true) return '自动';
    const mb = store.settings?.memoryMB ?? 0;
    if (!mb) return '—';
    return mb % 1024 === 0 ? `${mb / 1024} GB` : `${(mb / 1024).toFixed(1)} GB`;
});

function loadJavaSummary() {
    return trackBootTask(loadJavaSummaryImpl, 800);
}
async function loadJavaSummaryImpl() {
    try {
        javas.value = await listJava();
    } catch {
        javas.value = [];
    } finally {
        javaChecked.value = true;
    }
}

// ---------------- 账户与 3D 皮肤 ----------------
const accountName = computed(() => store.selectedAccount?.username ?? '未登录');
const accountTypeLabel = computed(() => {
    const account = store.selectedAccount;
    if (!account) return '添加账户后开始游戏';
    if (account.type === 'microsoft') return 'Microsoft 正版账户';
    if (account.type === 'yggdrasil') return account.providerName ?? '外置 Yggdrasil';
    return '离线账户';
});
/** 外置登录卡的真实皮肤站图标（按 apiRoot/站名匹配官方 favicon，未收录回退字母） */
const providerIcon = computed(() =>
    store.selectedAccount?.type === 'yggdrasil'
        ? skinSiteIconUrl(store.selectedAccount.apiRoot, store.selectedAccount.providerName)
        : null
);

const skinProfile = ref<ProfileSkins | null>(null);
const skinLoading = ref(false);
const skinError = ref('');
let skinRequestToken = 0;

const currentSkin = computed(() => skinProfile.value?.skins[0] ?? null);
const skinSrc = computed(() => currentSkin.value?.dataUrl ?? '');
const skinVariant = computed<SkinVariant>(() =>
    currentSkin.value?.variant === 'slim' ? 'slim' : 'classic'
);
/** 首页 3D 预览与皮肤页共用披风渲染：有披风则显示，无则不显示（无手动开关） */
const activeCape = computed(() => skinProfile.value?.capes?.find((c) => c.active)?.dataUrl ?? '');

function reloadSkin(refresh = false) {
    return trackBootTask(() => reloadSkinImpl(refresh), 800);
}
async function reloadSkinImpl(refresh = false) {
    const request = ++skinRequestToken;
    skinError.value = '';
    if (!store.selectedAccount) {
        skinProfile.value = null;
        skinLoading.value = false;
        return;
    }
    skinLoading.value = true;
    try {
        const profile = await getSkinProfile(refresh);
        if (request === skinRequestToken) skinProfile.value = profile;
    } catch (error) {
        if (request === skinRequestToken) skinError.value = errText(error);
    } finally {
        if (request === skinRequestToken) skinLoading.value = false;
    }
}

watch(
    () => store.selectedAccount?.id,
    () => {
        skinProfile.value = null;
        void reloadSkin();
    }
);

// ---------------- 最近游戏与菜单 ----------------
// 收藏优先 + 最近游玩排序；启动某实例后 recordLastPlayed 更新使其自然提前。
// 选中实例不再直接置顶——只有启动过才排到第一个。
//
// 响应式统一（用户拍板「内容组成不随窗口尺寸跳变」）：废除上一轮 ≥1500w / ≤900h / ≤700h
// 的 recent 散碎分档——卡数在 2/3/4/8 四档间跳变、右栏打卡卡凭空消失的根因就在这里。
// 收敛为两个断点，且与 CSS 一一对应：
//   1) 行数：视口高 ≥800px → 2 行、<800px → 1 行（唯一高度断点，唯一会翻转的量）；
//   2) 列数：完全交给 .instance-grid 的 auto-fill 轨道公式按容器宽度自然决定
//      （最小轨宽 max(240px, 33.333% - 8px) ⇒ 任何宽度都封顶 3 列，2560 宽也不扩张），
//      JS 不按宽度分档，只读网格解析后的列轨道数（getComputedStyle().gridTemplateColumns），
//      卡数 = 列数 × 行数，恰好填满网格。
// 于是「全屏 3×2=6、非全屏 3×1=3、960 窄屏 1×1=1」成立：相邻宽度只有列数的连续渐变，
// 内容组成恒定不跳变，宽卡实例名完整；实例少于格子时 auto-fill 轨道恒在，
// 网格尾部自然留白对齐（不塌陷、不拉伸）。
const twoRowViewport = ref(window.innerHeight >= 800);
const instanceGridEl = ref<HTMLElement | null>(null);
const gridColumns = ref(0);
let gridColumnsObserver: ResizeObserver | null = null;
/** 读网格解析后的列轨道数：auto-fill 的分列结果由布局决定，JS 不复算宽度公式 */
function measureGridColumns() {
    const grid = instanceGridEl.value;
    if (!grid) return;
    gridColumns.value = getComputedStyle(grid)
        .gridTemplateColumns.split(' ')
        .filter(Boolean).length;
}
watch(instanceGridEl, (grid, _prev, onCleanup) => {
    gridColumnsObserver?.disconnect();
    gridColumnsObserver = null;
    if (!grid) return;
    gridColumnsObserver = new ResizeObserver(measureGridColumns);
    gridColumnsObserver.observe(grid);
    measureGridColumns(); // 挂载当下同步读一次，避免首帧只渲染 1 张卡
    onCleanup(() => {
        gridColumnsObserver?.disconnect();
        gridColumnsObserver = null;
    });
});
const recentRows = computed(() => (twoRowViewport.value ? 2 : 1));
const recentSlots = computed(() => Math.max(1, gridColumns.value * recentRows.value));
const recent = computed(() =>
    sortWithFavorite(activeInstalled.value).slice(0, recentSlots.value)
);
const updateViewportTier = () => {
    twoRowViewport.value = window.innerHeight >= 800;
};
onMounted(() => window.addEventListener('resize', updateViewportTier));
onUnmounted(() => window.removeEventListener('resize', updateViewportTier));
const sortedInstalled = computed(() => sortWithFavorite(store.installed));

/** 版本切换抽屉（用户实测否决 float-menu 下拉：实例多时挤压 banner 且内滚体验差）——
 *  右侧滑出全高面板：搜索过滤 + 按文件夹分组（组头可折叠/可拖拽排序，WCAG 配上移/下移按钮）+ 管理版本金钮收尾。
 *  唯一入口 = hero 左上当前版本大卡（launch 小箭头已砍，消灭重复入口）。
 *  注意：面板故意不用 role="dialog" aria-modal——modalFocus.ts 会接管这类元素并把焦点
 *  归还到"打开者"（程序化打开时是 body），与抽屉自己的焦点管理打架；对齐 notice-panel
 *  家族的非模态口径，焦点全部由 onVersionMenuKey 手动管理。 */
const versionDrawer = reactive({ open: false });
const drawerSearch = ref('');
const drawerSearchEl = ref<HTMLInputElement | null>(null);
const folderSaving = ref(false);
/** 版本菜单唯一入口 = hero 左上当前版本大卡；再点大卡或 ESC/点外关闭 */
const versionMenuButton = ref<HTMLElement | null>(null);

function toggleVersionMenu() {
    versionDrawer.open = !versionDrawer.open;
    if (versionDrawer.open) {
        drawerSearch.value = '';
        // 打开即聚焦搜索框：可直接输入过滤，↑↓ 随时进入列表（键盘契约对齐 AppMenu）
        void nextTick(() => drawerSearchEl.value?.focus());
    }
}

async function chooseVersion(version: InstalledVersion) {
    versionDrawer.open = false;
    try {
        await selectInstance(version.id, version.folder);
    } catch (error) {
        toast('切换实例失败：' + errText(error), 'error');
    }
}

/** 抽屉内选中：选完归还焦点到大卡（AppMenu choose 同款纪律） */
async function pickFromDrawer(version: InstalledVersion) {
    await chooseVersion(version);
    versionMenuButton.value?.focus({ preventScroll: true });
}

/** 抽屉行实例图标：与 GameView 已安装列表同一套逻辑（versionIconUrl 同函数直接复用，不许各显示各的）——
 *  自定义图标/整合包 icon.png/加载器 logo 素材/mob 头像走 versionIconUrl（img）；
 *  无存档图标时按 加载器真实素材 → 版本类型（vanilla 草方块 / snapshot 命令方块 / 远古 石头）→ UiGlyph cube 兜底。 */
function menuVersionGlyph(v: InstalledVersion): string {
    if (v.loader) return v.loader;
    const mc = v.mcVersion || '';
    if (!mc) return 'cube';
    if (/^(c0|a1|b1|inf)/i.test(mc)) return 'stone';
    if (/^\d{2}w\d{2}[a-z]/i.test(mc)) return 'snapshot';
    return 'vanilla';
}

/** 抽屉分组：组序 = settings.folders 持久顺序（拖拽/上下移的落点），未登记文件夹的实例组追加在后；
 *  搜索词过滤实例名/id，搜索时隐藏空组 */
const drawerGroups = computed(() => {
    const kw = drawerSearch.value.trim().toLowerCase();
    const byFolder = new Map<string, InstalledVersion[]>();
    for (const v of sortedInstalled.value) {
        if (
            kw &&
            !versionLabel(v).toLowerCase().includes(kw) &&
            !v.id.toLowerCase().includes(kw)
        )
            continue;
        const key = v.folder || '';
        const list = byFolder.get(key);
        if (list) list.push(v);
        else byFolder.set(key, [v]);
    }
    const known = (store.settings?.folders ?? []).map((f) => f.path);
    const extra = [...byFolder.keys()].filter((k) => k && !known.includes(k));
    const groups = [...known, ...extra].map((folder) => ({
        folder,
        items: byFolder.get(folder) ?? []
    }));
    return kw ? groups.filter((g) => g.items.length) : groups;
});
const drawerFolderName = (folder: string) =>
    store.settings?.folders.find((f) => f.path === folder)?.name ||
    folder.split(/[\\/]/).filter(Boolean).pop() ||
    '游戏文件夹';

/** 分组折叠：默认「有实例的组展开、空文件夹组折叠」，记忆只记用户手动折叠/展开过的组
 *  （kamucl.homever.folded）——「不想下滑就折叠前面的文件夹找后面的版本」。
 *  记忆格式：「f:路径」= 手动折叠、「!路径」= 手动展开（覆盖空组默认折叠）、
 *  裸「路径」= 旧格式手动折叠（语义不变）。
 *  旧数据自愈（用户实测：抽屉只见 3 个组头、实例全藏 =「上次全折叠」被固化成默认态）：
 *  检测到全部有实例的组都被记忆折叠且未迁移过时，清空记忆一次（打迁移标记，之后
 *  用户再手动全折叠属于真实意愿，不再干预）。 */
const FOLD_KEY = 'kamucl.homever.folded';
const FOLD_MIGRATED_KEY = 'kamucl.homever.folded.allFoldedMigrated';
const foldedFolders = ref<Set<string>>(
    new Set(JSON.parse(localStorage.getItem(FOLD_KEY) || '[]') as string[])
);
/** 全折叠固化自愈：installed 就绪后（含异步加载完成）检查一次 */
function migrateAllFoldedLegacy() {
    if (localStorage.getItem(FOLD_MIGRATED_KEY)) return;
    const instanceFolders = [...new Set(store.installed.map((v) => v.folder || ''))];
    if (instanceFolders.length < 2) return;
    if (
        instanceFolders.every(
            (f) => foldedFolders.value.has(f) || foldedFolders.value.has(`f:${f}`)
        )
    ) {
        foldedFolders.value = new Set();
        localStorage.removeItem(FOLD_KEY);
    }
    localStorage.setItem(FOLD_MIGRATED_KEY, '1');
}
migrateAllFoldedLegacy();
watch(
    () => store.installed.map((v) => v.folder || '').join('|'),
    () => migrateAllFoldedLegacy()
);

/** ---------------- 抽屉实例行轻量操作（悬浮三小钮） ----------------
 *  重命名/删除走已有后端通道（versions:rename / versions:remove，删除走 ConfirmModal 二次确认）；
 *  「移动到其他文件夹」无专用后端通道（versions:* 无 move；folders:setActive 只切活动根），
 *  该钮降级为「去版本管理页」——目标行操作的完整形态由总管接线 versions:move 后回补。 */
const drawerRowMenu = ref<{ id: string; folder: string } | null>(null);
const drawerRename = reactive({
    open: false,
    id: '',
    folder: '',
    name: '',
    busy: false,
    error: ''
});
const drawerRemove = reactive({ open: false, id: '', folder: '', busy: false });
/** 记录悬浮操作来源行：操作完成后把焦点归还该行（键盘路径不迷路） */
const drawerActionRow = ref<string>('');

function openDrawerRename(version: InstalledVersion) {
    drawerActionRow.value = version.id;
    drawerRename.id = version.id;
    drawerRename.folder = version.folder;
    drawerRename.name = version.id;
    drawerRename.error = '';
    drawerRename.open = true;
}

function submitDrawerRenameOnEnter(event: KeyboardEvent) {
    if (event.isComposing || event.defaultPrevented) return;
    event.preventDefault();
    void confirmDrawerRename();
}

async function confirmDrawerRename() {
    if (drawerRename.busy) return;
    const oldId = drawerRename.id;
    const newId = drawerRename.name.trim();
    if (!newId || newId === oldId) {
        drawerRename.open = false;
        return;
    }
    drawerRename.busy = true;
    drawerRename.error = '';
    try {
        await renameVersion(oldId, newId, drawerRename.folder);
        renameLastPlayed(oldId, newId);
        await refreshInstalled();
        if (sameInstance(currentVersion.value, { id: oldId, folder: drawerRename.folder })) {
            selectedId.value = newId;
        }
        drawerRename.open = false;
        toast('实例已重命名', 'success');
    } catch (e) {
        drawerRename.error = errText(e);
    } finally {
        drawerRename.busy = false;
    }
}

function openDrawerRemove(version: InstalledVersion) {
    drawerActionRow.value = version.id;
    drawerRemove.id = version.id;
    drawerRemove.folder = version.folder;
    drawerRemove.open = true;
}

async function confirmDrawerRemove() {
    if (drawerRemove.busy) return;
    drawerRemove.busy = true;
    try {
        await removeVersion(drawerRemove.id, drawerRemove.folder);
        await refreshInstalled();
        if (sameInstance(currentVersion.value, drawerRemove)) {
            const next = sortWithFavorite(
                store.installed.filter(
                    (version) => (version.folder ?? '') === (drawerRemove.folder ?? '')
                )
            )[0];
            selectedId.value = next?.id ?? '';
        }
        drawerRemove.open = false;
        toast(`已删除 ${drawerRemove.id}`, 'success');
    } catch (error) {
        toast('删除失败：' + errText(error), 'error');
    } finally {
        drawerRemove.busy = false;
    }
}

/** 「移动」降级入口：无 versions:move 通道，带意图跳版本管理页 */
function gotoVersionManagerForMove(version: InstalledVersion) {
    drawerRowMenu.value = null;
    versionDrawer.open = false;
    versionMenuButton.value?.focus({ preventScroll: true });
    store.currentView = 'game';
    toast(`移动实例需在版本管理页操作（${version.id}）`, 'info');
}
/** 悬浮操作行点击后的焦点归还（对齐 pickFromDrawer 纪律） */
function refocusDrawerRow() {
    void nextTick(() => {
        const root = versionMenuEl.value;
        if (!root) return;
        if (drawerActionRow.value) {
            const row = root.querySelector<HTMLButtonElement>(
                `.drawer-item[data-version-id="${CSS.escape(drawerActionRow.value)}"]`
            );
            if (row) {
                row.focus({ preventScroll: true });
                return;
            }
        }
        drawerSearchEl.value?.focus({ preventScroll: true });
    });
}

/** ---------------- 抽屉「添加版本文件夹」次级钮 ----------------
 *  通道现状：selectDir（app:selectDir 选目录）+ setDownloadFolder（folders:setDownload
 *  登记/切换默认下载根）+ refreshInstalled 重扫——与 GameView addGameFolder 同一套，
 *  无需新后端。加文件夹后抽屉分组自动多一组（settings.folders 驱动）。 */
const drawerFolderBusy = ref(false);
async function addVersionFolderFromDrawer() {
    if (drawerFolderBusy.value) return;
    try {
        const selected = await selectDir();
        if (!selected) return; // 用户取消
        drawerFolderBusy.value = true;
        const folders = await setDownloadFolder(selected);
        if (store.settings)
            store.settings = {
                ...store.settings,
                folders,
                activeFolder: store.settings.activeFolder
            };
        store.settings = await getSettings();
        await refreshInstalled();
        toast('已添加游戏文件夹，实例分组已刷新', 'success');
    } catch (error) {
        toast('添加游戏文件夹失败：' + errText(error), 'error');
    } finally {
        drawerFolderBusy.value = false;
    }
}
const isFolded = (folder: string, hasItems = true) => {
    const mem = foldedFolders.value;
    if (mem.has(`f:${folder}`) || mem.has(folder)) return true; // 手动折叠（含旧格式）
    if (mem.has(`!${folder}`)) return false; // 手动展开
    return !hasItems; // 默认：有实例展开、空文件夹组折叠
};
function toggleFold(folder: string, hasItems = true) {
    const mem = new Set(foldedFolders.value);
    mem.delete(`f:${folder}`);
    mem.delete(`!${folder}`);
    mem.delete(folder);
    mem.add(isFolded(folder, hasItems) ? `!${folder}` : `f:${folder}`);
    foldedFolders.value = mem;
    localStorage.setItem(FOLD_KEY, JSON.stringify([...mem]));
}

/** 文件夹顺序：settings.folders 数组顺序即分组顺序，set 全量保存（无新后端通道）。
 *  拖拽（Pointer 自制）与上移/下移按钮（WCAG 2.2 AA 单指针替代）两套并存，落到同一函数。 */
const dragFolder = ref('');
const dragOverFolder = ref('');
async function persistFolderOrder(folders: GameFolder[]) {
    folderSaving.value = true;
    try {
        store.settings = await saveSettings({ folders });
        toast('文件夹顺序已保存', 'success');
    } catch (e) {
        toast('保存文件夹顺序失败：' + errText(e), 'error');
        store.settings = await getSettings(); // 失败回滚到服务端真相
    } finally {
        folderSaving.value = false;
    }
}
function reorderFolderTo(from: string, to: string) {
    const folders = store.settings?.folders;
    if (!folders || folderSaving.value) return;
    const fromIdx = folders.findIndex((f) => f.path === from);
    const toIdx = folders.findIndex((f) => f.path === to);
    if (fromIdx < 0 || toIdx < 0 || fromIdx === toIdx) return;
    const next = [...folders];
    const [moved] = next.splice(fromIdx, 1);
    // 目标索引在移除后回正；向下拖 = 插到目标之后，向上拖 = 插到目标之前
    const insertAt = fromIdx < toIdx ? toIdx : toIdx;
    next.splice(insertAt, 0, moved);
    void persistFolderOrder(next);
}
function moveFolder(folder: string, dir: -1 | 1) {
    const folders = store.settings?.folders;
    if (!folders || folderSaving.value) return;
    const idx = folders.findIndex((f) => f.path === folder);
    const to = idx + dir;
    if (idx < 0 || to < 0 || to >= folders.length) return;
    const next = [...folders];
    [next[idx], next[to]] = [next[to], next[idx]];
    void persistFolderOrder(next);
}
/** 分组拖拽排序：Pointer 事件自制拖拽（用户实测真鼠标拖不动的根因修复）——
 *  Tauri/wry 的 dragDropEnabled 在 OS 层接管拖放（见 shim.ts：HTML5 拖放事件被整段拦截、
 *  只转写 tauri://drag-* 文件/文本拖入），页面内 HTML5 dnd（dragstart/dragover/drop）
 *  在打包壳里从未真正启动过；Chrome 里能测通造成误判。改用 pointerdown/move/up 自制拖拽：
 *  不进浏览器拖拽管线，壳内外都工作，CDP 合成鼠标可测。
 *  监听挂 window（pointerdown 不做 setPointerCapture——捕获会把 click 重定向到组头、
 *  吞掉折叠钮的 click）；过 6px 位移阈值才「起拖」并补 setPointerCapture（此时吞 click
 *  正是想要的），按下不动仍是普通点击，折叠钮不受影响。上移/下移按钮不作为拖拽把手，
 *  仍是键盘替代路径。 */
let armedFolder = ''; // pointerdown 已按下、未过位移阈值
let armedEl: HTMLElement | null = null;
let dragPointerId = -1;
let dragStartX = 0;
let dragStartY = 0;
let dragClickGuard = false; // 起拖后为 true：吞掉本次手势的 click
function releaseGroupDragListeners() {
    window.removeEventListener('pointermove', onGroupPointerMove);
    window.removeEventListener('pointerup', onGroupPointerUp);
    window.removeEventListener('pointercancel', endGroupDrag);
    window.removeEventListener('blur', endGroupDrag);
}
function endGroupDrag() {
    releaseGroupDragListeners();
    armedFolder = '';
    armedEl = null;
    dragPointerId = -1;
    dragFolder.value = '';
    dragOverFolder.value = '';
}
function onGroupPointerDown(folder: string, event: PointerEvent) {
    if (event.button !== 0) return;
    if ((event.target as Element | null)?.closest('.drawer-move')) return; // 上移/下移按钮不拖
    armedFolder = folder;
    armedEl = event.currentTarget as HTMLElement;
    dragPointerId = event.pointerId;
    dragStartX = event.clientX;
    dragStartY = event.clientY;
    window.addEventListener('pointermove', onGroupPointerMove);
    window.addEventListener('pointerup', onGroupPointerUp);
    window.addEventListener('pointercancel', endGroupDrag);
    window.addEventListener('blur', endGroupDrag);
}
function onGroupPointerMove(event: PointerEvent) {
    if (!armedFolder || event.pointerId !== dragPointerId) return;
    if (!dragFolder.value) {
        if (Math.hypot(event.clientX - dragStartX, event.clientY - dragStartY) < 6) return;
        dragFolder.value = armedFolder; // 过阈值，正式起拖
        dragClickGuard = true;
        // 起拖后捕获指针：移出抽屉/窗口也能持续收 move/up；此后 click 重定向到组头，
        // 正好被 dragClickGuard 吞掉
        try {
            armedEl?.setPointerCapture(event.pointerId);
        } catch {
            /* 指针已释放等瞬时错误：忽略 */
        }
    }
    const hovered = document
        .elementFromPoint(event.clientX, event.clientY)
        ?.closest('.drawer-group-head')
        ?.getAttribute('data-folder');
    dragOverFolder.value = hovered && hovered !== armedFolder ? hovered : '';
}
function onGroupPointerUp(event: PointerEvent) {
    if (!armedFolder || event.pointerId !== dragPointerId) return;
    const from = dragFolder.value;
    const to = dragOverFolder.value;
    const dragged = !!from;
    endGroupDrag();
    if (!dragged) return; // 未过阈值 = 普通点击，交给折叠钮
    dragClickGuard = true; // click 在 pointerup 之后派发，必须继续吞
    setTimeout(() => (dragClickGuard = false), 0);
    if (to) reorderFolderTo(from, to);
}
/** 起拖手势的 follow-up click 在捕获阶段吞掉，避免松手误触折叠 */
function onGroupClickCapture(event: MouseEvent) {
    if (!dragClickGuard) return;
    event.preventDefault();
    event.stopPropagation();
    dragClickGuard = false;
}

/** 抽屉键盘支持（与 AppMenu/SelectMenu 同一套纪律）：↑↓/Home/End 在实例行间移动、Enter 选中、
 *  ESC 关闭并归还焦点大卡、Tab 在抽屉内循环不漏焦到被遮页面 */
const versionMenuEl = ref<HTMLElement | null>(null);
function onVersionMenuKey(event: KeyboardEvent) {
    const root = versionMenuEl.value;
    if (!root) return;
    if (event.key === 'Escape') {
        event.preventDefault();
        event.stopImmediatePropagation();
        versionDrawer.open = false;
        versionMenuButton.value?.focus({ preventScroll: true });
        return;
    }
    if (event.key === 'Tab') {
        const focusables = [
            ...root.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled)')
        ];
        if (!focusables.length) return;
        const index = focusables.indexOf(document.activeElement as HTMLElement);
        const last = focusables.length - 1;
        if (!event.shiftKey && index >= last) {
            event.preventDefault();
            focusables[0].focus();
        } else if (event.shiftKey && index <= 0) {
            event.preventDefault();
            focusables[last].focus();
        }
        return;
    }
    if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
    const items = [...root.querySelectorAll<HTMLButtonElement>('.drawer-item:not(:disabled)')];
    if (!items.length) return;
    event.preventDefault();
    const index = items.indexOf(document.activeElement as HTMLButtonElement);
    const next =
        event.key === 'Home'
            ? 0
            : event.key === 'End'
              ? items.length - 1
              : index < 0
                ? event.key === 'ArrowDown'
                  ? 0
                  : items.length - 1
                : Math.max(
                      0,
                      Math.min(items.length - 1, index + (event.key === 'ArrowDown' ? 1 : -1))
                  );
    items[next].focus();
}

// ---------------- 实例卡 ⋯ 菜单（AppMenu：去重 + 分组；启动实例与卡片 play 按钮重复，删除） ----------------
const cardMenu = reactive({ id: '', folder: '', anchor: null as HTMLElement | null });
const cardMenuVersion = computed(() =>
    store.installed.find((version) => sameInstance(version, cardMenu))
);
function closeCardMenu() {
    cardMenu.id = '';
    cardMenu.folder = '';
    cardMenu.anchor = null;
}

function openCardMenu(event: MouseEvent, version: InstalledVersion) {
    // 再点同一颗 ⋯ 收起；定位/翻转/点击外部关闭交给 AppMenu
    if (sameInstance(version, cardMenu)) {
        closeCardMenu();
        return;
    }
    cardMenu.anchor = event.currentTarget as HTMLElement;
    cardMenu.id = version.id;
    cardMenu.folder = version.folder ?? '';
}

/** 分组：实例管理 → 启动与排障 → 危险区（对齐 GameView 实例 ⋯ 菜单的三段式） */
const cardMenuItems = computed<AppMenuItem[]>(() => {
    const v = cardMenuVersion.value;
    if (!v) return [];
    return [
        { id: 'manage', label: '管理实例', group: '' },
        {
            id: 'favorite',
            label: isFavorite(v.id, v.folder) ? '取消收藏' : '收藏实例',
            group: ''
        },
        { id: 'folder', label: '打开文件夹', group: '' },
        {
            id: 'cmdworld',
            label: '启动并创建命令世界',
            group: '启动与排障',
            disabled: running.value || launching.value || waitingWindow.value || restartBusy.value,
            disabledReason: '有实例正在启动或运行，结束后再试'
        },
        {
            id: 'restart',
            label: '快速重启游戏',
            group: '启动与排障',
            disabled: !running.value || restartBusy.value,
            disabledReason: running.value ? undefined : '游戏未在运行，无需重启'
        },
        { id: 'script', label: '导出启动脚本（.bat）', group: '启动与排障' },
        { id: 'remove', label: '删除实例', group: '危险区', danger: true }
    ];
});

function onCardMenuSelect(id: string) {
    const v = cardMenuVersion.value;
    if (!v) return;
    if (id === 'manage') openInstanceCenter(v);
    else if (id === 'favorite') toggleFavorite(v.id, v.folder);
    else if (id === 'folder') {
        void openVersionFolder(v);
        return; // openVersionFolder / requestRemove 内部已收起菜单
    } else if (id === 'cmdworld') void startVersion(v, true);
    else if (id === 'restart') void quickRestart(v);
    else if (id === 'script') void exportScript(v);
    else if (id === 'remove') {
        requestRemove(v);
        return;
    }
    closeCardMenu();
}

async function openVersionFolder(version: InstalledVersion) {
    closeCardMenu();
    try {
        await openDir(`versions/${version.id}`, version.folder);
    } catch (error) {
        toast('打开文件夹失败：' + errText(error), 'error');
    }
}

const removeModal = reactive({
    open: false,
    target: null as InstalledVersion | null,
    busy: false
});

function requestRemove(version: InstalledVersion) {
    closeCardMenu();
    removeModal.target = version;
    removeModal.open = true;
}

async function confirmRemove() {
    const version = removeModal.target;
    if (!version || removeModal.busy) return;
    removeModal.busy = true;
    try {
        await removeVersion(version.id, version.folder);
        await refreshInstalled();
        removeModal.open = false;
        toast(`已删除 ${version.id}`, 'success');
    } catch (error) {
        toast('删除失败：' + errText(error), 'error');
    } finally {
        removeModal.busy = false;
    }
}

onMounted(() => {
    startBannerTimer();
    void loadJavaSummary();
    void reloadSkin();
});

onUnmounted(() => {
    stopBannerTimer();
    readyBanners.clear();
    skinRequestToken++;
});
</script>

<template>
    <!-- ================= Android 启动台（移动端专属信息架构，参照 ZL2/FCL：
         一屏一个主题：当前实例 + 启动 + 账号；其余功能各归各屏，不做桌面布局压缩） ================= -->
    <div v-if="isAndroid" data-ui="HomeView:m000launchpad" class="m-launchpad">
        <!-- 中：舞台 = 桌面首页横幅卡的移动化（背景图 + 版本元素 + 两角操作） -->
        <section
            data-ui="HomeView:m005stage"
            class="m-stage"
            :class="{
                'has-bg': banners.length || showHeroAnimation,
                'no-version': !currentVersion
            }"
            @mouseenter="heroHovered = true"
            @mouseleave="heroHovered = false"
        >
            <HeroSceneCanvas
                v-if="showHeroAnimation"
                data-ui="HomeView:m005scene"
                compact
                :hover-paused="heroHovered"
                :flare-target="launchHovered"
                :loading="heroLoading"
                :dimmed="heroDimmed"
                :instance-key="heroInstanceKey"
                @fallback="onHeroFallback"
            />
            <img
                data-ui="HomeView:m024bg"
                v-if="!showHeroAnimation && banners.length"
                class="m-stage-bg"
                :src="banners[0]?.src"
                alt=""
            />
            <div
                data-ui="HomeView:m025shade"
                v-if="banners.length || showHeroAnimation"
                class="m-stage-shade"
            ></div>

            <!-- 左上：当前版本 + 框起的版本名元素 -->
            <div data-ui="HomeView:m006head" class="m-stage-head">
                <span data-ui="HomeView:m007kicker" class="m-kicker">当前版本</span>
                <button
                    data-ui="HomeView:m008namechip"
                    class="m-namechip"
                    @click="openVersionSettings"
                >
                    {{ currentVersion ? heroName : '尚未选择实例' }}
                </button>
            </div>

            <!-- 右上：运行状态 pill（一行紧凑） -->
            <span
                data-ui="HomeView:m018status"
                class="m-status"
                :class="`is-${heroStatus.tone}`"
            >
                <i></i>{{ heroStatus.text }} · {{ javaText }} · {{ memoryText }}
            </span>

            <!-- 左下：版本设置 / 右下：更改版本 -->
            <div data-ui="HomeView:m040corner" class="m-stage-corner left">
                <button
                    data-ui="HomeView:m041settings"
                    class="m-corner-btn"
                    @click="openVersionSettings"
                >
                    <!-- 手绘齿轮 SVG 收编 UiGlyph gear -->
                    <UiGlyph name="gear" :size="16" />
                    版本设置
                </button>
            </div>
            <div data-ui="HomeView:m042corner" class="m-stage-corner right">
                <button
                    data-ui="HomeView:m043change"
                    class="m-corner-btn"
                    @click="openVersionSettings"
                >
                    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z" />
                        <path d="M3 11h18" />
                    </svg>
                    更改版本
                </button>
            </div>
        </section>

        <!-- 右：操作坞（账号卡 → 皮肤预览 → 启动） -->
        <aside data-ui="HomeView:m030dock" class="m-dock">
            <button
                data-ui="HomeView:m036account"
                class="m-account"
                @click="store.currentView = 'accounts'"
            >
                <Avatar :size="34" />
                <span data-ui="HomeView:m037accinfo" class="m-account-info">
                    <b>{{ accountName }}</b>
                    <i>{{
                        store.selectedAccount
                            ? store.selectedAccount.type === 'offline'
                                ? '离线账号'
                                : '已登录'
                            : '点击添加或选择账户'
                    }}</i>
                </span>
            </button>

            <div
                data-ui="HomeView:m031skin"
                class="m-skin"
                @click="store.currentView = 'skins'"
            >
                <div data-ui="HomeView:m033stage2" class="m-skin-stage">
                    <SkinViewer3D :src="skinSrc" :variant="skinVariant" :cape="activeCape" />
                    <div data-ui="HomeView:m034loading" v-if="skinLoading" class="m-skin-overlay">
                        <span class="spin"></span>
                    </div>
                </div>
                <span data-ui="HomeView:m038hint" class="m-skin-hint">
                    {{ currentSkin ? (skinVariant === 'slim' ? '纤细模型' : '经典模型') : '动态角色' }}
                    · 拖动旋转 · 点击编辑
                </span>
            </div>

            <button
                data-ui="HomeView:m011launch"
                class="m-launch"
                :class="{ launching }"
                @click="onLaunchClick"
                @mouseenter="launchHovered = true"
                @mouseleave="launchHovered = false"
            >
                <span
                    data-ui="HomeView:m012progress"
                    v-if="launching"
                    class="launch-progress"
                    :style="{ width: percent + '%' }"
                ></span>
                <!-- 手绘播放三角 SVG 收编 UiGlyph play（inventory H） -->
                <UiGlyph
                    data-ui="HomeView:m013icon"
                    name="play"
                    :size="20"
                    filled
                />
                <span data-ui="HomeView:m014text">{{
                    currentVersion ? launchText : '选择实例启动'
                }}</span>
            </button>
        </aside>
    </div>

    <!-- ================= 桌面端原布局（Android 不渲染，互不影响） ================= -->
    <div v-else data-ui="HomeView:a32c099bc136" class="home-dashboard">
        <div data-ui="HomeView:5fc354f9fa6d" class="home-main">
            <section
                data-ui="HomeView:53555cbc5ab3"
                class="hero-card"
                :class="{ 'no-banner': !banners.length && !showHeroAnimation }"
                data-edit="banner"
                @mouseenter="heroHovered = true"
                @mouseleave="heroHovered = false"
            >
                <HeroSceneCanvas
                    v-if="showHeroAnimation"
                    data-ui="HomeView:heroScene"
                    :hover-paused="heroHovered"
                    :flare-target="launchHovered"
                    :loading="heroLoading"
                    :dimmed="heroDimmed"
                    :instance-key="heroInstanceKey"
                    :speed="heroAnimationSpeed"
                    :dwell-seconds="heroDwellSeconds"
                    @scene="heroSceneInfo = $event"
                    @fallback="onHeroFallback"
                />
                <template v-if="!showHeroAnimation">
                    <img
                        data-ui="HomeView:1182a4262184"
                        v-for="item in bannerLayers"
                        :key="item.path"
                        :src="item.src"
                        class="hero-image"
                        :class="{ active: item.index === bannerIndex }"
                        :style="{ objectFit: item.fit }"
                        alt=""
                        aria-hidden="true"
                        @error="onBannerError(item)"
                        @load="readyBanners.add(item.src)"
                        @transitionend="finishBannerExit(item.index, $event)"
                    />
                </template>
                <div
                    data-ui="HomeView:5838d59b9e2a"
                    v-if="banners.length || showHeroAnimation"
                    class="hero-shade"
                ></div>

                    <div data-ui="HomeView:2e850cf13849" class="hero-content" data-edit="bannerText">
                        <div data-ui="HomeView:027bc7e292dc" class="hero-metadata-slot">
                            <Transition name="instance-switch" mode="out-in">
                                <div
                                    data-ui="HomeView:e8ce122328e6"
                                    :key="
                                        JSON.stringify([
                                            currentVersion?.folder,
                                            selectedId,
                                            heroName,
                                            heroVersion,
                                            currentVersion?.loader,
                                            currentVersion?.loaderVersion
                                        ])
                                    "
                                    class="hero-metadata"
                                >
                                    <!-- 版本管理一级化（用户拍板）：当前版本大卡一行式紧凑形态 =
                                         图标 30px + 实例名(--text-lg) + 加载器/MC tag 同行内联 + chevron 行尾；
                                         原眉标「当前版本」并入 title 属性（少一层占位，高度 ≤64px）。 -->
                                    <div
                                        ref="versionMenuButton"
                                        class="hero-version-card"
                                        role="button"
                                        tabindex="0"
                                        :aria-expanded="versionDrawer.open"
                                        aria-haspopup="dialog"
                                        :title="
                                            (currentVersion
                                                ? '当前版本：' + heroName
                                                : '尚未选择实例') + '（点击切换实例）'
                                        "
                                        @click="toggleVersionMenu()"
                                        @keydown.enter.prevent="toggleVersionMenu()"
                                        @keydown.space.prevent="toggleVersionMenu()"
                                    >
                                        <span class="hero-version-icon">
                                            <img
                                                v-if="
                                                    currentVersion && versionIconUrl(currentVersion)
                                                "
                                                :src="versionIconUrl(currentVersion)"
                                                alt=""
                                            />
                                            <UiGlyph v-else name="cube" :size="20" />
                                        </span>
                                        <h1
                                            data-ui="HomeView:d209b16cd00e"
                                            :class="{ 'long-name': heroName.length > 16 }"
                                        >
                                            {{ heroName }}
                                        </h1>
                                        <span data-ui="HomeView:273ef3354188" class="hero-edition">
                                            <span
                                                data-ui="HomeView:cbc929d650f0"
                                                v-if="
                                                    currentVersion && !heroName.includes(heroVersion)
                                                "
                                                class="hero-game-version"
                                                :title="`Minecraft ${heroVersion}`"
                                                >{{ heroVersion }}</span
                                            >
                                            <span
                                                data-ui="HomeView:323afa8d269b"
                                                v-if="
                                                    currentVersion &&
                                                    !heroName.includes(loaderText(currentVersion))
                                                "
                                                class="loader-badge"
                                                >{{ loaderText(currentVersion) }}</span
                                            >
                                        </span>
                                        <UiGlyph
                                            class="hero-version-chevron"
                                            name="chevron-down"
                                            :size="15"
                                        />
                                    </div>
                                </div>
                            </Transition>
                        </div>

                    <!-- 像素动画场景文案块（色点 + 眉标 + 标题 + 注），随场景切换淡入 -->
                    <Transition v-if="showHeroAnimation && heroSceneInfo" name="hero-scene-copy" mode="out-in">
                        <div :key="heroSceneInfo.id" class="hero-scene-copy">
                            <span class="hero-scene-eyebrow">
                                <i :style="{ background: heroSceneInfo.accent }"></i>{{ heroSceneInfo.eyebrow }}
                            </span>
                            <strong class="hero-scene-title">{{ heroSceneInfo.title }}</strong>
                            <span class="hero-scene-caption">{{ heroSceneInfo.caption
                            }}<em v-if="heroSceneInfo.note"> · {{ heroSceneInfo.note }}</em></span>
                        </div>
                    </Transition>

                    <div data-ui="HomeView:b9457a1e78a6" class="hero-actions">
                        <div data-ui="HomeView:8079f9c9866a" class="hero-secondary-actions">
                            <button
                                data-ui="HomeView:f170f5154efb"
                                class="hero-settings"
                                :disabled="!currentVersion"
                                @click="openVersionSettings"
                            >
                                <!-- 手绘齿轮 SVG 收编 UiGlyph gear（inventory H；素材已补） -->
                                <UiGlyph name="gear" :size="18" />
                                版本设置
                            </button>
                            <button
                                data-ui="HomeView:8389ad960143"
                                class="hero-more"
                                :disabled="!currentVersion"
                                title="更多实例操作"
                                @click="currentVersion && openCardMenu($event, currentVersion)"
                            >
                                <!-- 手绘三点 SVG 收编 UiGlyph more（inventory H） -->
                                <UiGlyph name="more" :size="19" />
                            </button>
                        </div>

                        <div
                            data-ui="HomeView:27feb55000dd"
                            class="launch-combo"
                            data-edit="accent"
                        >
                            <button
                                data-ui="HomeView:3fed5eb9ac9e"
                                class="launch-main"
                                :class="{ launching }"
                                :disabled="launching || waitingWindow || (!currentVersion && !isAndroid)"
                                @click="onLaunchClick"
                                @mouseenter="launchHovered = true"
                                @mouseleave="launchHovered = false"
                            >
                                <span
                                    data-ui="HomeView:62395e18f043"
                                    v-if="launching"
                                    class="launch-progress"
                                    :style="{ width: percent + '%' }"
                                ></span>
                                <span data-ui="HomeView:57cbf5d7ee2f" class="launch-content">
                                    <!-- 手绘播放三角 SVG 收编 UiGlyph play（inventory H） -->
                                    <UiGlyph name="play" :size="22" filled />
                                    <span>{{ launchText }}</span>
                                </span>
                            </button>
                        </div>
                    </div>
                </div>
            </section>

            <section
                data-ui="HomeView:a9a31ca336dd"
                ref="runtimeStrip"
                class="runtime-strip"
                data-edit="card"
                @mouseleave="runtimeHover = -1"
            >
                <span
                    data-ui="HomeView:43baf1da9a9d"
                    class="runtime-blob"
                    :class="{ on: runtimeHover >= 0 }"
                    :style="runtimeBlobStyle"
                    aria-hidden="true"
                ></span>
                <button
                    data-ui="HomeView:5d665ee0e06b"
                    class="runtime-item"
                    @mouseenter="runtimeHover = 0"
                    @click="openJavaPicker"
                    title="选择此实例的 Java：自动或手动"
                >
                    <svg
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.7"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                    >
                        <path
                            d="M8 2v4M16 2v4M7 8h10a4 4 0 0 1 4 4v0a8 8 0 0 1-8 8h-2a8 8 0 0 1-8-8v0a4 4 0 0 1 4-4Z"
                        />
                        <path d="M8 13h8M9 17h6" />
                    </svg>
                    <span
                        ><small>运行环境</small><strong>{{ javaText }}</strong></span
                    >
                    <!-- 手绘箭头 SVG 收编 UiGlyph chevron-right（inventory H 重复手绘 SVG 组） -->
                    <UiGlyph class="runtime-chevron" name="chevron-right" :size="14" />
                </button>
                <button
                    data-ui="HomeView:ac285743c8c3"
                    class="runtime-item"
                    @mouseenter="runtimeHover = 1"
                    @click="openSettings('memory')"
                >
                    <svg
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.7"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                    >
                        <rect x="5" y="5" width="14" height="14" rx="2" />
                        <path
                            d="M9 1v4M15 1v4M9 19v4M15 19v4M1 9h4M1 15h4M19 9h4M19 15h4M9 9h6v6H9Z"
                        />
                    </svg>
                    <span
                        ><small>内存分配</small><strong>{{ memoryText }}</strong></span
                    >
                    <!-- 手绘箭头 SVG 收编 UiGlyph chevron-right（inventory H 重复手绘 SVG 组） -->
                    <UiGlyph class="runtime-chevron" name="chevron-right" :size="14" />
                </button>
                <button
                    data-ui="HomeView:3e2f60ad69a5"
                    class="runtime-item runtime-state"
                    :class="heroStatus.tone"
                    @mouseenter="runtimeHover = 2"
                    @click="logOpen = true"
                >
                    <svg
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.7"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                    >
                        <path d="M3 12h4l2-7 4 14 2-7h6" />
                    </svg>
                    <span
                        ><small>运行状态</small><strong><i></i>{{ heroStatus.text }}</strong></span
                    >
                    <!-- 手绘箭头 SVG 收编 UiGlyph chevron-right（inventory H 重复手绘 SVG 组） -->
                    <UiGlyph class="runtime-chevron" name="chevron-right" :size="14" />
                </button>
            </section>

            <section data-ui="HomeView:d4eaa1c0d798" class="instances-block">
                <div data-ui="HomeView:07c360f67ff2" class="instances-head">
                    <h2 data-ui="HomeView:ab67b2084be9">最近游戏</h2>
                    <!-- 版本管理一级化（用户拍板）：管理入口升为显眼 accent 药丸 + grid 图标，直达游戏版本页 -->
                    <button
                        data-ui="HomeView:1f3a4e95599d"
                        class="manage-instances"
                        title="打开游戏版本页：下载、导入与管理全部实例"
                        @click="store.currentView = 'game'"
                    >
                        <UiGlyph name="grid" :size="15" />
                        管理版本
                    </button>
                </div>

                <div
                    data-ui="HomeView:204c17c101ec"
                    ref="instanceGridEl"
                    v-if="store.installed.length"
                    class="instance-grid"
                >
                    <article
                        data-ui="HomeView:22d3ec196f2b"
                        v-for="version in recent"
                        :key="`${version.folder ?? ''}/${version.id}`"
                        class="instance-card"
                        tabindex="0"
                        @keydown.enter.self="chooseVersion(version)"
                        @keydown.space.self.prevent="chooseVersion(version)"
                        :class="{ selected: sameInstance(currentVersion, version) }"
                        data-edit="card"
                        @click="chooseVersion(version)"
                        @contextmenu.prevent="showFolderContextMenu(version.folder, version.id)"
                    >
                        <img
                            data-ui="HomeView:ead234e5a835"
                            v-if="versionIconUrl(version)"
                            class="instance-icon image"
                            :src="versionIconUrl(version)"
                            alt=""
                        />
                        <svg v-else class="instance-icon" viewBox="0 0 48 48" aria-hidden="true">
                            <polygon points="24,5 43,14.5 24,24 5,14.5" fill="#79c144" />
                            <polygon points="5,14.5 24,24 24,29.5 5,20" fill="#5da236" />
                            <polygon points="24,24 43,14.5 43,20 24,29.5" fill="#4e8a2f" />
                            <polygon points="5,20 24,29.5 24,43 5,33.5" fill="#8b5e34" />
                            <polygon points="24,29.5 43,20 43,33.5 24,43" fill="#6f4a29" />
                        </svg>
                        <div data-ui="HomeView:0541baba1a35" class="instance-copy">
                            <strong
                                data-ui="HomeView:51623bcd9cd5"
                                :title="versionLabel(version)"
                                >{{ versionLabel(version) }}</strong
                            >
                            <span
                                data-ui="HomeView:59cc23bdfbdc"
                                :title="displayVersionSub(version)"
                                >{{ displayVersionSub(version) }}</span
                            >
                        </div>
                        <!-- 实测修正 #1：DOM 序 = 视觉序（copy → 上次游玩 → ⋯ → play），
                             flex 行内自然排布，焦点/读屏顺序与视觉一致 -->
                        <span
                            data-ui="HomeView:ba095d8dcc15"
                            v-if="store.lastPlayed[version.id]"
                            class="instance-last"
                            >上次游玩：{{ fmtLastPlayed(store.lastPlayed[version.id]) }}</span
                        >
                        <div class="instance-actions" @click.stop>
                            <button
                                data-ui="HomeView:b5167161777c"
                                class="instance-more"
                                title="更多"
                                @click.stop="openCardMenu($event, version)"
                            >
                                <!-- 手绘三点 SVG 收编 UiGlyph more（inventory H） -->
                                <UiGlyph name="more" :size="15" />
                            </button>
                            <button
                                data-ui="HomeView:1a638472fc2a"
                                class="instance-play"
                                :disabled="launching"
                                :title="`启动 ${versionLabel(version)}`"
                                :aria-label="`启动 ${versionLabel(version)}`"
                                @click.stop="startVersion(version)"
                            >
                                <!-- 手绘播放三角 SVG 收编 UiGlyph play（inventory H） -->
                                <UiGlyph name="play" :size="15" filled />
                                <span>启动</span>
                            </button>
                        </div>
                    </article>
                </div>
                <!-- 空态收编 EmptyState（UX「空状态指引」）：原整块按钮改为说明 + 明确入口按钮；
                     data-ui 锚点随元素迁移（旧 c485ad83d7d3 在空态按钮上，新锚点落容器） -->
                <EmptyState
                    v-else
                    data-ui="HomeView:c485ad83d7d3"
                    icon="cube"
                    title="还没有游戏实例"
                    description="去版本管理下载或导入一个实例，这里就会显示最近游玩"
                >
                    <template #action>
                        <button class="btn btn-gold btn-sm" @click="store.currentView = 'game'">
                            前往版本管理
                        </button>
                    </template>
                </EmptyState>
            </section>
        </div>

        <aside data-ui="HomeView:3ce39fef1300" class="home-side">
            <section data-ui="HomeView:1a033831e623" class="account-panel" data-edit="card">
                <template v-if="store.selectedAccount">
                    <div class="account-head">
                        <Avatar :size="54" />
                        <div data-ui="HomeView:69c3212000eb" class="account-copy" data-edit="text">
                            <strong>{{ accountName }}</strong>
                            <span
                                ><i></i
                                >{{
                                    store.selectedAccount.type === 'offline' ? '离线账号' : '已登录'
                                }}</span
                            >
                        </div>
                        <button
                            data-ui="HomeView:c7c1ffb68ac7"
                            class="account-more"
                            title="账户管理"
                            @click="store.currentView = 'accounts'"
                        >
                            <UiGlyph name="more" :size="17" />
                        </button>
                    </div>
                    <button class="account-provider" @click="store.currentView = 'accounts'">
                        <span
                            data-ui="HomeView:8bfe0faab45b"
                            class="provider-mark"
                            :class="store.selectedAccount.type"
                            ><BrandMicrosoft
                                v-if="store.selectedAccount.type === 'microsoft'"
                            /><img
                                v-else-if="providerIcon"
                                :src="providerIcon"
                                class="provider-logo"
                                :alt="accountTypeLabel"
                            /><template v-else>{{
                                store.selectedAccount.type === 'yggdrasil' ? 'Y' : 'O'
                            }}</template></span
                        >
                        <span>{{ accountTypeLabel }}</span>
                        <UiGlyph name="chevron-right" :size="15" />
                    </button>
                </template>
                <template v-else>
                    <div class="account-head">
                        <div data-ui="HomeView:14b73e10a66b" class="account-placeholder">?</div>
                        <div data-ui="HomeView:b713dda14ce9" class="account-copy">
                            <strong>未登录</strong
                            ><span data-ui="HomeView:ab6dcd8df3ac" class="offline-state"
                                >请选择账户</span
                            >
                        </div>
                    </div>
                    <button class="account-provider" @click="store.currentView = 'accounts'">
                        <span data-ui="HomeView:57ae15324d65" class="provider-mark offline">+</span
                        ><span>添加或选择账户</span>
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="2"
                            stroke-linecap="round"
                        >
                            <path d="m9 6 6 6-6 6" />
                        </svg>
                    </button>
                </template>
            </section>

            <section data-ui="HomeView:f56ae81d7b8f" class="skin-panel" data-edit="card">
                <div data-ui="HomeView:a11abb820a96" class="skin-head">
                    <div>
                        <h3>皮肤预览</h3>
                        <span>{{
                            currentSkin
                                ? skinVariant === 'slim'
                                    ? '纤细模型'
                                    : '经典模型'
                                : '动态角色'
                        }}</span>
                    </div>
                    <button
                        data-ui="HomeView:d5082937e164"
                        class="skin-refresh"
                        :disabled="skinLoading || !store.selectedAccount"
                        title="联网刷新皮肤（默认使用本地缓存）"
                        @click="reloadSkin(true)"
                    >
                        <svg
                            :class="{ spinning: skinLoading }"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="1.7"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                        >
                            <path d="M20 7v5h-5" />
                            <path d="M4 17v-5h5" />
                            <path d="M6.1 9A7 7 0 0 1 18 6l2 1M4 17l2 1a7 7 0 0 0 11.9-3" />
                        </svg>
                    </button>
                </div>
                <div
                    data-ui="HomeView:22e64941359b"
                    class="skin-stage"
                    @dblclick="store.currentView = store.selectedAccount ? 'skins' : 'accounts'"
                >
                    <!-- 0.82：右栏舞台比皮肤页窄矮，默认取景会把人物画到顶满上下边
                         （看起来像溢出到下方「启动打卡」）。退远一点后人物完整收在框内。 -->
                    <SkinViewer3D
                        :src="skinSrc"
                        :variant="skinVariant"
                        :cape="activeCape"
                        :initial-zoom="0.82"
                    />
                    <div data-ui="HomeView:862dfc8e4099" v-if="skinLoading" class="skin-overlay">
                        <span data-ui="HomeView:369e7ffcf786" class="spin"></span
                        ><span>正在加载皮肤…</span>
                    </div>
                    <button
                        data-ui="HomeView:70bc857e7889"
                        v-else-if="store.selectedAccount && skinError"
                        class="skin-overlay action error"
                        :title="skinError"
                        @click="reloadSkin(true)"
                    >
                        皮肤加载失败，点击重试
                    </button>
                </div>
                <button
                    data-ui="HomeView:d3685d94fd0f"
                    class="skin-tip"
                    @click="store.currentView = store.selectedAccount ? 'skins' : 'accounts'"
                >
                    拖动可旋转 · 行走动画
                    <UiGlyph name="chevron-right" :size="12" />
                </button>
            </section>
            <LaunchHeatmap class="card home-heatmap" />
        </aside>

        <!-- 创作者署名：从右栏移到底部通栏一横条（用户要求）。
             右栏三卡（账号/皮肤/打卡）因此各得更多高度，打卡热力图能真正拉开；
             通栏跨满 dashboard 整宽，不再是塞在右栏里的小卡。 -->
        <CreatorCard class="home-creator-bar" />

        <!-- 版本切换抽屉（用户实测否决 float-menu 下拉形态）：点当前版本大卡 → 右侧滑出全高面板。
             结构：标题+搜索过滤 → 按文件夹分组的实例列表（组头可点=切换活动文件夹，图标走 versionIconUrl 整套，
             28px 与 GameView 列表同源）→ 底部「管理版本」金钮（文件夹增删改也并入该页，避免双钮同目的地）。
             z 走 --z-drawer，动效照 notice-panel 家族（translateX + --ease-out，reduced-motion 直切）；
             键盘契约平移：↑↓/Home/End 移动、Enter 选中、ESC 关闭归还焦点大卡、Tab 圈内循环。 -->
        <Teleport to="body">
            <Transition name="drawer-fade">
                <div
                    data-ui="HomeView:d64e8ccae3be"
                    v-if="versionDrawer.open"
                    class="drawer-backdrop"
                    @click="versionDrawer.open = false"
                ></div>
            </Transition>
            <Transition name="drawer-slide">
                <aside
                    v-if="versionDrawer.open"
                    data-ui="HomeView:d4dfd8dd87c8"
                    ref="versionMenuEl"
                    class="version-drawer"
                    role="dialog"
                    aria-label="切换版本"
                    @keydown="onVersionMenuKey"
                >
                    <header class="drawer-head">
                        <h3>切换版本</h3>
                        <input
                            ref="drawerSearchEl"
                            v-model="drawerSearch"
                            class="input"
                            type="search"
                            placeholder="搜索实例名称、版本…"
                            aria-label="搜索实例"
                        />
                    </header>
                    <div class="drawer-body">
                        <div
                            v-for="(group, gi) in drawerGroups"
                            :key="group.folder"
                            class="drawer-group"
                            :class="{ 'drag-over': dragOverFolder === group.folder }"
                        >
                            <!-- 组头：折叠开关（主钮）+ 当前标记 + 上移/下移（WCAG 2.2 AA 拖拽的单指针替代）。
                                 整头可拖拽重排（Pointer 自制拖拽，见 script：Tauri dragDropEnabled 拦截
                                 HTML5 dnd，改 pointer 事件后真鼠标/合成鼠标都能拖），顺序落 settings.folders 全量保存。 -->
                            <div
                                data-ui="HomeView:4aa05f9d0808"
                                class="drawer-group-head"
                                :class="{
                                    'drag-over': dragOverFolder === group.folder,
                                    dragging: dragFolder === group.folder
                                }"
                                :data-folder="group.folder"
                                :title="
                                    drawerFolderName(group.folder) +
                                    '：拖拽或用上移/下移调整分组顺序（右键管理文件夹）'
                                "
                                @pointerdown="onGroupPointerDown(group.folder, $event)"
                                @pointermove="onGroupPointerMove"
                                @pointerup="onGroupPointerUp"
                                @pointercancel="endGroupDrag"
                                @click.capture="onGroupClickCapture"
                                @contextmenu.prevent="showFolderContextMenu(group.folder)"
                            >
                                <button
                                    class="drawer-fold"
                                    :aria-expanded="!isFolded(group.folder, group.items.length > 0)"
                                    :aria-label="
                                        (isFolded(group.folder, group.items.length > 0)
                                            ? '展开 '
                                            : '折叠 ') +
                                        drawerFolderName(group.folder) +
                                        '（' +
                                        group.items.length +
                                        ' 个实例）'
                                    "
                                    @click.stop="
                                        toggleFold(group.folder, group.items.length > 0)
                                    "
                                >
                                    <UiGlyph
                                        class="drawer-fold-chevron"
                                        :class="{ open: !isFolded(group.folder, group.items.length > 0) }"
                                        name="chevron-right"
                                        :size="13"
                                    />
                                    <UiGlyph name="folder" :size="14" />
                                    <span class="drawer-group-name">{{
                                        drawerFolderName(group.folder)
                                    }}</span>
                                    <span class="drawer-group-count">{{
                                        group.items.length
                                    }}</span>
                                </button>
                                <span
                                    v-if="group.folder === store.settings?.activeFolder"
                                    class="drawer-group-now"
                                    >当前</span
                                >
                                <span
                                    v-show="!drawerSearch"
                                    class="drawer-group-movers"
                                >
                                    <button
                                        class="drawer-move"
                                        :disabled="gi === 0 || folderSaving"
                                        aria-label="上移文件夹"
                                        title="上移该文件夹分组"
                                        @click.stop="moveFolder(group.folder, -1)"
                                    >
                                        上移
                                    </button>
                                    <button
                                        class="drawer-move"
                                        :disabled="gi === drawerGroups.length - 1 || folderSaving"
                                        aria-label="下移文件夹"
                                        title="下移该文件夹分组"
                                        @click.stop="moveFolder(group.folder, 1)"
                                    >
                                        下移
                                    </button>
                                </span>
                            </div>
                            <template v-if="!isFolded(group.folder, group.items.length > 0)">
                                <button
                                    data-ui="HomeView:dedcb316a30b"
                                    v-for="version in group.items"
                                    :key="`${version.folder ?? ''}/${version.id}`"
                                    class="drawer-item"
                                    :class="{ active: sameInstance(currentVersion, version) }"
                                    :data-version-id="version.id"
                                    @click="pickFromDrawer(version)"
                                    @contextmenu.prevent="
                                        showFolderContextMenu(version.folder, version.id)
                                    "
                                >
                                    <img
                                        v-if="versionIconUrl(version)"
                                        class="drawer-item-icon"
                                        :src="versionIconUrl(version)"
                                        alt=""
                                    />
                                    <UiGlyph
                                        v-else
                                        class="drawer-item-icon"
                                        :name="menuVersionGlyph(version)"
                                        :size="28"
                                    />
                                    <span class="drawer-item-copy">
                                        <strong>{{ versionLabel(version) }}</strong>
                                        <small>{{
                                            [loaderText(version), version.mcVersion]
                                                .filter(Boolean)
                                                .join(' · ')
                                        }}</small>
                                    </span>
                                    <UiGlyph
                                        v-if="isFavorite(version.id, version.folder)"
                                        class="drawer-item-fav"
                                        name="star"
                                        :size="13"
                                        filled
                                    />
                                    <!-- 悬浮轻量操作（行内三小钮）：重命名 / 移动 / 删除。
                                         注意按钮是 .drawer-item 的子元素，click.stop 防止冒泡选中实例；
                                         .drawer-row-act 挂 hover-reveal（CSS），触屏无 hover 由 contextmenu 长按兜底。 -->
                                    <span
                                        class="drawer-row-acts"
                                        :class="{ open: drawerRowMenu?.id === version.id }"
                                        @click.stop
                                        @pointerdown.stop
                                    >
                                        <button
                                            type="button"
                                            class="drawer-row-act"
                                            title="重命名实例"
                                            aria-label="重命名实例"
                                            @click.stop="openDrawerRename(version)"
                                        >
                                            <UiGlyph name="brush" :size="13" />
                                        </button>
                                        <button
                                            type="button"
                                            class="drawer-row-act"
                                            title="移动实例（在版本管理页操作）"
                                            aria-label="移动实例"
                                            @click.stop="gotoVersionManagerForMove(version)"
                                        >
                                            <UiGlyph name="folder" :size="13" />
                                        </button>
                                        <button
                                            type="button"
                                            class="drawer-row-act danger"
                                            title="删除实例"
                                            aria-label="删除实例"
                                            @click.stop="openDrawerRemove(version)"
                                        >
                                            <UiGlyph name="trash" :size="13" />
                                        </button>
                                    </span>
                                </button>
                                <p
                                    v-if="!group.items.length && !drawerSearch"
                                    class="drawer-group-empty"
                                >
                                    该文件夹暂无实例
                                </p>
                            </template>
                        </div>
                        <div
                            data-ui="HomeView:2de4cc34bb59"
                            v-if="!drawerGroups.length"
                            class="drawer-empty"
                        >
                            {{ drawerSearch ? '没有匹配的实例，换个关键词试试' : '暂无已安装实例' }}
                        </div>
                    </div>
                    <footer class="drawer-foot">
                        <!-- 添加版本文件夹（次级钮）：SelectMenu 不适合这个形态，直接 btn-ghost。
                             与「管理版本」金钮同行两端：金钮去版本管理页，ghost 钮就地登记新文件夹。 -->
                        <button
                            class="btn btn-ghost btn-sm drawer-foot-add"
                            :disabled="drawerFolderBusy"
                            title="选择一个目录并登记为游戏文件夹（识别其中的实例）"
                            @click="addVersionFolderFromDrawer"
                        >
                            <UiGlyph name="plus" :size="14" />
                            {{ drawerFolderBusy ? '添加中…' : '添加版本文件夹' }}
                        </button>
                        <button class="btn btn-gold" @click="store.currentView = 'game'">
                            管理版本
                        </button>
                    </footer>
                </aside>
            </Transition>
        </Teleport>

        <!-- 实例卡 ⋯ 菜单收编 AppMenu（UX「复用现有 UI」）：定位/翻转/点击外部/键盘/焦点归还托管。
             去重：「启动实例」与卡片 play 按钮重复 → 删除（任务书拍板）；
             分组：实例管理 → 启动与排障 → 危险区（删除实例 danger）。 -->
        <AppMenu
            :open="!!cardMenu.id"
            :anchor="cardMenu.anchor"
            :items="cardMenuItems"
            :groups="['', '启动与排障', '危险区']"
            align="end"
            :min-width="230"
            aria-label="实例操作"
            @close="closeCardMenu()"
            @select="onCardMenuSelect"
        />

        <!-- 启动日志弹窗收编 AppModal：遮罩/标题/焦点陷阱/ESC 由全局体系托管（修复旧弹窗无 ESC）；
             业务内容（失败条 / 日志体 / 清空按钮）原样保留。宽屏档位依赖全局 .modal--xl（见报告）。 -->
        <AppModal :open="logOpen" title="启动日志" size="xl" @close="logOpen = false">
            <p class="log-subtitle">{{ store.logs.length }} 行 · {{ heroStatus.text }}</p>
            <div data-ui="HomeView:1921d3d812a6" v-if="launchFailed" class="log-failure">
                <span>检测到启动失败或异常退出</span>
                <span style="display: flex; gap: 8px">
                    <button
                        data-ui="HomeView:4e02813325fa"
                        :disabled="exportingLogs"
                        @click="exportFailureLogs"
                    >
                        {{ exportingLogs ? '导出中…' : '导出错误日志' }}
                    </button>
                    <button
                        class="btn btn-ghost"
                        :disabled="sharingLogs"
                        title="脱敏后上传 mclo.gs 并复制链接，方便发给别人帮你看"
                        @click="shareLogs"
                    >
                        {{ sharingLogs ? '上传中…' : '分享到 mclo.gs' }}
                    </button>
                </span>
            </div>
            <div data-ui="HomeView:d816343842fa" ref="logBody" class="log-body">
                <p data-ui="HomeView:9e34f7306c51" v-if="!store.logs.length" class="log-empty">
                    暂无启动日志
                </p>
                <pre
                    data-ui="HomeView:b8671047aacf"
                    v-else
                ><span data-ui="HomeView:d2bfb16eae17" v-for="(line, index) in store.logs" :key="index">{{ line }}</span></pre>
            </div>
            <template #actions>
                <button
                    data-ui="HomeView:287dd6a53ff1"
                    class="btn btn-ghost btn-sm"
                    :disabled="!store.logs.length"
                    @click="store.logs = []"
                >
                    清空日志
                </button>
            </template>
        </AppModal>

        <ConfirmModal
            :open="removeModal.open"
            title="删除版本"
            :message="`确定要删除版本「${removeModal.target?.id}」吗？该版本目录将移入系统回收站（共享依赖与资源保留）。`"
            :busy="removeModal.busy"
            @cancel="removeModal.open = false"
            @confirm="confirmRemove"
        />

        <!-- 抽屉行删除确认（轻量管理区）：复用 ConfirmModal，语义与上面实例卡删除一致 -->
        <ConfirmModal
            :open="drawerRemove.open"
            title="删除版本"
            :message="`确定要删除版本「${drawerRemove.id}」吗？该版本目录将移入系统回收站（共享依赖与资源保留）。`"
            :busy="drawerRemove.busy"
            @cancel="drawerRemove.open = false"
            @confirm="confirmDrawerRemove"
        />

        <!-- 抽屉行重命名：AppModal 承载（游戏版本页同款语义：改名会同步 versions/<名>/ 目录名） -->
        <AppModal
            :open="drawerRename.open"
            title="重命名实例"
            :busy="drawerRename.busy"
            @close="drawerRename.open = false"
        >
            <p class="java-picker-description">
                新名称将作为实例文件夹名 versions/&lt;名&gt;/（共享依赖与存档保留）。
            </p>
            <input
                v-model="drawerRename.name"
                class="input drawer-rename-input"
                type="text"
                aria-label="新实例名"
                @keydown.enter="submitDrawerRenameOnEnter"
            />
            <p v-if="drawerRename.error" class="confirm-error" role="alert">
                {{ drawerRename.error }}
            </p>
            <template #actions>
                <button class="btn btn-ghost" :disabled="drawerRename.busy" @click="drawerRename.open = false">
                    取消
                </button>
                <button class="btn btn-gold" :disabled="drawerRename.busy || !drawerRename.name.trim()" @click="confirmDrawerRename">
                    {{ drawerRename.busy ? '保存中…' : '保存' }}
                </button>
            </template>
        </AppModal>
    </div>
    <!-- Java 选择器收编 AppModal：遮罩点击/ESC 关闭（保存中 busy 不关）、焦点陷阱由 modalFocus 托管；
         radio 选择业务原样保留。旧宽 580px 待全局 .modal--lg 档位（见报告）。 -->
    <AppModal
        :open="!!javaPicker"
        title="选择 Java 运行环境"
        size="lg"
        :busy="javaSaving"
        @close="javaPicker = null"
    >
        <template v-if="javaPicker">
            <p data-ui="HomeView:96c5153e7b82" class="java-picker-description">
                {{ javaPicker.name }} · 仅修改此实例，不影响其他实例
            </p>
            <label class="java-option"
                ><input
                    data-ui="HomeView:e530b03f8660"
                    v-model="javaPicker.choice"
                    type="radio"
                    value="@auto"
                    name="home-java"
                /><span
                    ><strong>自动选择</strong
                    ><small>按游戏的真实版本要求匹配 Java，必要时自动下载</small></span
                ></label
            >
            <label class="java-option"
                ><input
                    data-ui="HomeView:a0b100241102"
                    v-model="javaPicker.choice"
                    type="radio"
                    value="@inherit"
                    name="home-java"
                /><span
                    ><strong>跟随全局设置</strong
                    ><small>{{
                        store.settings?.javaAuto
                            ? '当前全局：自动选择'
                            : '当前全局：' + (store.settings?.javaPath || '匹配本地 Java')
                    }}</small></span
                ></label
            >
            <div data-ui="HomeView:2b732ea02a21" class="java-list">
                <label
                    data-ui="HomeView:484d96932255"
                    v-for="java in javas"
                    :key="java.path"
                    class="java-option"
                    ><input
                        data-ui="HomeView:3b272633f5d0"
                        v-model="javaPicker.choice"
                        type="radio"
                        :value="java.path"
                        name="home-java"
                    /><span
                        ><strong
                            >Java {{ java.version }} ·
                            {{ java.architecture || (java.is64Bit ? '64-bit' : '32-bit') }}</strong
                        ><small data-ui="HomeView:012aa6cd6faf" :title="java.path">{{
                            java.path
                        }}</small></span
                    ></label
                >
                <p
                    data-ui="HomeView:cf5a93492c1f"
                    v-if="!javas.length"
                    class="java-picker-description"
                >
                    {{
                        javaChecked
                            ? '未发现本地 Java，可使用自动选择，或在设置中添加 Java。'
                            : '正在扫描本地 Java…'
                    }}
                </p>
                <p
                    data-ui="HomeView:c23c056bc1bd"
                    v-if="
                        javaPicker.choice &&
                        !javaPicker.choice.startsWith('@') &&
                        !javas.some((java) => java.path === javaPicker?.choice)
                    "
                    class="java-picker-description"
                >
                    当前指定：{{ javaPicker.choice }}
                </p>
            </div>
        </template>
        <template #actions>
            <button
                data-ui="HomeView:765c5489bdca"
                class="btn btn-ghost"
                :disabled="javaSaving"
                @click="
                    javaPicker = null;
                    openSettings('java');
                "
            >
                管理 Java
            </button>
            <button
                data-ui="HomeView:6248b7b5543e"
                class="btn btn-ghost"
                :disabled="javaSaving"
                @click="javaPicker = null"
            >
                取消
            </button>
            <button
                data-ui="HomeView:853a319d45b3"
                class="btn btn-gold"
                :disabled="javaSaving"
                @click="saveJavaChoice"
            >
                {{ javaSaving ? '保存中…' : '保存选择' }}
            </button>
        </template>
    </AppModal>
    <!-- 再次启动确认收编 AppModal：内联 style 按钮行 → #actions（.modal-actions）；ESC/焦点托管；
         点遮罩不关闭（与旧行为一致，避免误触绕过警告） -->
    <AppModal
        :open="!!relaunchConfirm"
        title="已有游戏正在运行"
        :dismissable="false"
        @close="relaunchConfirm = null"
    >
        <template v-if="relaunchConfirm">
            <p>
                当前已有一个正在运行的游戏实例。再次启动会开启一个全新实例，
                两个实例同时写同一存档时可能产生冲突。
            </p>
            <p style="color: var(--danger)">
                如果两边进的是同一个世界，请先确认另一个实例已保存退出。
            </p>
        </template>
        <template #actions>
            <template v-if="relaunchConfirm">
                <button class="btn btn-ghost" @click="relaunchConfirm = null">取消</button
                ><button
                    class="btn btn-gold"
                    @click="confirmRelaunch"
                >
                    仍要再启动一个
                </button>
            </template>
        </template>
    </AppModal>
    <!-- 强制重启确认收编 AppModal：修复旧弹窗 ESC 无响应（旧按钮文案非「取消」，
         modalFocus 匹配不到 dismiss 按钮；AppModal 的 app:modal-esc 兜底可关） -->
    <AppModal
        :open="!!restartConfirm"
        title="正常退出等待超时"
        :busy="restartBusy"
        :dismissable="false"
        @close="cancelRestartPrompt"
    >
        <template v-if="restartConfirm">
            <p data-ui="HomeView:2925c2d17b9d">
                Minecraft 可能仍在保存世界。建议在游戏内保存退出，然后重试。
            </p>
            <p data-ui="HomeView:37b32c3aeef4" style="color: var(--danger)">
                强制结束可能丢失进度或损坏存档；只有你确认后才会执行。
            </p>
        </template>
        <template #actions>
            <template v-if="restartConfirm">
                <button
                    data-ui="HomeView:1ab5dde2249d"
                    class="btn btn-ghost"
                    :disabled="restartBusy"
                    @click="cancelRestartPrompt"
                >
                    取消重启，继续等待</button
                ><button
                    data-ui="HomeView:df15de437ca0"
                    class="btn btn-danger"
                    :disabled="restartBusy"
                    @click="
                        quickRestart(
                            {
                                id: restartConfirm.id,
                                folder: restartConfirm.folder
                            } as InstalledVersion,
                            restartConfirm.token
                        )
                    "
                >
                    确认强制结束并重启
                </button>
            </template>
        </template>
    </AppModal>
</template>

<style scoped>
/* 旧 !important 网格覆盖（auto-fit 190px，会让空轨道塌陷、卡数随内容伸缩）已删除；
 * 列数唯一来源 = 下方「最近实例收纳」的 .instance-grid auto-fill 规则（响应式统一轮收敛）。 */
.recent-card {
    min-height: 140px;
    height: auto !important;
}
.hero-content h1 {
    overflow-wrap: break-word;
    word-break: normal;
}
.runtime-strip {
    /* 与主规则同源实底（模糊只在 .shell 一层） */
    background: var(--surface-solid) !important;
}

/* Java 选择器外壳已收编 AppModal（宽度档位走全局 .modal--*），旧宽度定制删除 */
.java-picker-description {
    color: var(--text-dim);
    font-size: 12px;
    margin-bottom: 16px;
    overflow-wrap: anywhere;
}
.java-list {
    max-height: 32vh;
    overflow: auto;
    margin-top: 10px;
}
.java-option {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 13px;
    margin-bottom: 8px;
    border: 1px solid var(--border);
    border-radius: 12px;
    cursor: pointer;
}
.java-option:has(input:checked) {
    border-color: var(--accent);
    background: var(--accent-soft);
}
.java-option input {
    accent-color: var(--accent);
    flex: none;
}
.java-option span {
    min-width: 0;
}
.java-option strong,
.java-option small {
    display: block;
}
.java-option small {
    margin-top: 5px;
    font-size: 12px;
    color: var(--text-dim);
    overflow-wrap: anywhere;
}
.hero-card {
    position: relative;
    height: var(--banner-h);
    min-height: 348px;
    flex: none;
    overflow: hidden;
    border: 1px solid color-mix(in srgb, var(--border) 95%, white 4%);
    border-radius: 20px;
    background: #17231f;
    box-shadow: 0 18px 44px rgba(0, 0, 0, 0.22);
}
.hero-image {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    transition: opacity var(--motion-carousel) ease;
}
.hero-image.active {
    opacity: 1;
}
.hero-card.no-banner {
    background: var(--surface-solid);
    box-shadow: none;
}
.no-banner .hero-content,
.no-banner .hero-content h1,
.no-banner .hero-game-version {
    color: var(--text);
    text-shadow: none;
}
.no-banner .hero-kicker,
.no-banner .hero-settings,
.no-banner .hero-more {
    background: var(--card-2);
    color: var(--text);
    border-color: var(--border);
    -webkit-backdrop-filter: none;
    backdrop-filter: none;
}
.no-banner .loader-badge {
    color: var(--accent-2);
    background: var(--accent-soft);
}
.hero-shade {
    position: absolute;
    inset: 0;
    background:
        linear-gradient(
            90deg,
            rgba(8, 14, 15, 0.66),
            rgba(8, 14, 15, 0.24) 54%,
            rgba(8, 14, 15, 0.08)
        ),
        linear-gradient(0deg, rgba(5, 10, 9, 0.38), transparent 52%);
}
.hero-content {
    position: relative;
    z-index: 1;
    display: flex;
    height: 100%;
    padding: 48px 44px 32px 44px;
    flex-direction: column;
    align-items: flex-start;
    color: var(--bn-text);
}
/* 像素动画场景文案块：色点 + 眉标 + 标题 + 注（对应上游 copy 列） */
.hero-scene-copy {
    display: flex;
    flex-direction: column;
    gap: 7px;
    margin: 20px 0 0;
    max-width: 560px;
}
.hero-scene-eyebrow {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: rgba(255, 255, 255, 0.78);
    font-size: 13px;
    font-weight: 600;
    letter-spacing: 0.02em;
    text-shadow: 0 1px 3px rgba(0, 0, 0, 0.4);
}
.hero-scene-eyebrow i {
    flex: none;
    width: 9px;
    height: 9px;
    border-radius: 2px;
    box-shadow: 0 0 6px rgba(0, 0, 0, 0.25);
}
.hero-scene-title {
    color: #fff;
    font-size: 23px;
    line-height: 1.3;
    font-weight: 700;
    text-shadow: 0 2px 6px rgba(0, 0, 0, 0.45);
}
.hero-scene-caption {
    color: rgba(255, 255, 255, 0.62);
    font-size: 13px;
    text-shadow: 0 1px 3px rgba(0, 0, 0, 0.4);
}
.hero-scene-caption em {
    font-style: normal;
    color: rgba(255, 255, 255, 0.45);
}
.hero-scene-copy-enter-active {
    transition:
        opacity 0.5s ease,
        transform 0.5s ease;
}
.hero-scene-copy-enter-from {
    opacity: 0;
    transform: translateY(6px);
}
.hero-scene-copy-leave-active {
    transition: opacity 0.18s ease;
}
.hero-scene-copy-leave-to {
    opacity: 0;
}
.hero-kicker {
    display: inline-flex;
    align-items: center;
    min-height: 34px;
    padding: 0 14px;    border: 1px solid rgba(255, 255, 255, 0.13);
    border-radius: 7px;
    background: rgba(9, 13, 14, 0.48);
    -webkit-backdrop-filter: blur(12px);
    backdrop-filter: blur(12px);
    font-size: 13px;
    font-weight: 650;
}
.hero-content h1 {
    max-width: 100%;
    margin-top: 18px;
    overflow: hidden;
    color: #fff;
    font-size: clamp(46px, 5.2vw, 64px);
    font-weight: 850;
    line-height: 1.15;
    letter-spacing: -1px;
    text-overflow: ellipsis;
    text-shadow: 0 4px 24px rgba(0, 0, 0, 0.32);
    white-space: nowrap;
}
.hero-content h1.long-name {
    font-size: clamp(28px, 3.2vw, 42px);
    letter-spacing: -0.5px;
}
.hero-metadata-slot {
    width: 100%;
    min-height: 130px;
    position: relative;
}
.hero-metadata {
    width: 100%;
}
.instance-switch-enter-active,
.instance-switch-leave-active {
    transition:
        opacity 100ms ease,
        transform 100ms ease;
}
.instance-switch-enter-from {
    opacity: 0;
    transform: translateY(2px);
}
.instance-switch-leave-to {
    opacity: 0;
    transform: translateY(-2px);
}
@media (prefers-reduced-motion: reduce) {
    .instance-switch-enter-active,
    .instance-switch-leave-active {
        transition: none;
    }
}
.hero-edition {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    margin-top: 16px;
    font-size: 17px;
    font-weight: 650;
    overflow-wrap: anywhere;
}
.hero-game-version {
    color: #fff;
}
.loader-badge {
    padding: 5px 11px;
    border: 1px solid color-mix(in srgb, var(--accent-2) 34%, transparent);
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 30%, rgba(20, 30, 24, 0.46));
    color: #f6fff8;
    font-size: 12px;
    font-weight: 650;
}
.hero-actions {
    display: flex;
    width: 100%;
    margin-top: auto;
    align-items: flex-end;
    justify-content: space-between;
    gap: 18px;
}
.hero-secondary-actions,
.launch-combo {
    display: flex;
    align-items: stretch;
}
.hero-settings,
.hero-more {
    height: 52px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(10, 16, 17, 0.58);
    color: #f4f7f5;
    -webkit-backdrop-filter: blur(13px);
    backdrop-filter: blur(13px);
    cursor: pointer;
}
.hero-settings {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    min-width: 150px;
    padding: 0 18px;
    border-radius: 10px 0 0 10px;
    font-family: inherit;
    font-size: 14px;
    font-weight: 650;
}
.hero-settings svg {
    width: 18px;
    height: 18px;
}
.hero-more {
    width: 52px;
    border-left: 0;
    border-radius: 0 10px 10px 0;
}
.hero-more svg {
    width: 19px;
    height: 19px;
}
.hero-settings:hover:not(:disabled),
.hero-more:hover:not(:disabled) {
    background: rgba(19, 29, 29, 0.76);
}
.hero-settings:disabled,
.hero-more:disabled {
    opacity: 0.45;
    cursor: default;
}
.launch-combo {
    min-width: 310px;
    height: 76px;
    border-radius: 14px;
    overflow: hidden;
    box-shadow:
        0 12px 32px color-mix(in srgb, var(--accent) 38%, transparent),
        0 2px 0 color-mix(in srgb, white 14%, transparent) inset;
    transition:
        transform var(--motion-normal) var(--ease-out),
        box-shadow 0.22s ease;
}
.launch-combo:hover {
    transform: translateY(-2px);
    box-shadow:
        0 16px 40px color-mix(in srgb, var(--accent) 46%, transparent),
        0 2px 0 color-mix(in srgb, white 16%, transparent) inset;
}
.launch-combo:active {
    transform: translateY(0) scale(0.99);
}
/* launch 右侧小箭头已砍（用户拍板：版本切换只留 banner 大卡一处），combo 只剩 launch-main */
.launch-main {
    position: relative;
    overflow: hidden;
    border: 0;
    background: var(--accent-grad);
    color: var(--on-accent);
    cursor: pointer;
}
.launch-main {
    flex: 1;
    min-width: 0;
    padding: 0 26px;
    font-family: inherit;
    font-size: 21px;
    font-weight: 800;
    letter-spacing: 0.5px;
}
.launch-content {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
}
.launch-content svg {
    width: 22px;
    height: 22px;
    flex: none;
}
.launch-content span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.launch-progress {
    position: absolute;
    inset: 0 auto 0 0;
    background: rgba(255, 255, 255, 0.25);
    transition: width 0.25s ease;
}
.launch-main:disabled {
    cursor: not-allowed;
    filter: saturate(0.75);
}
.launch-main:hover:not(:disabled) {
    filter: brightness(1.08);
}

.runtime-strip {
    position: relative;
    display: grid;
    grid-template-columns: 1.12fr 0.95fr 0.92fr;
    min-height: 82px;
    flex: none;
    overflow: hidden;
    border: 1px solid var(--border);
    border-radius: 15px;
    /* 实底（模糊只在 .shell 一层，见 App.vue）：不再自带 backdrop blur，
     * 与卡缝透出的同一层玻璃保持一致观感 */
    background: var(--surface-solid);
    box-shadow: var(--shadow);
}
/* 悬浮浮块：跟随指针在三格间平滑滑动（浮起+落下+格间转移过渡） */
.runtime-blob {
    position: absolute;
    top: 0;
    bottom: 0;
    z-index: 0;
    border-radius: 12px;
    margin: var(--space-1) 0;
    background: color-mix(in srgb, var(--accent) 10%, transparent);
    opacity: 0;
    transform: scale(0.97);
    transition:
        left var(--motion-normal) var(--ease-out),
        width var(--motion-normal) var(--ease-out),
        opacity 0.18s ease,
        transform 0.2s ease;
    pointer-events: none;
}
.runtime-blob.on {
    opacity: 1;
    transform: scale(1);
}
.runtime-item {
    position: relative;
    z-index: 1;
    display: grid;
    grid-template-columns: 34px minmax(0, 1fr) 15px;
    align-items: center;
    gap: 11px;
    min-width: 0;
    padding: 0 18px;
    border: 0;
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: transform 0.18s cubic-bezier(0.22, 0.9, 0.32, 1.15);
}
.runtime-item + .runtime-item {
    border-left: 1px solid var(--border);
}
.runtime-item:hover {
    color: var(--accent-2);
}
.runtime-item > svg:first-child {
    width: 27px;
    height: 27px;
    color: var(--text);
}
.runtime-item > span {
    display: flex;
    min-width: 0;
    flex-direction: column;
    gap: 4px;
}
.runtime-item small {
    color: var(--text-dim);
    font-size: 12px;
}
.runtime-item strong {
    overflow: hidden;
    font-size: 13px;
    font-weight: 650;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.runtime-chevron {
    width: 14px;
    height: 14px;
    color: var(--text-dim);
    opacity: 0.7;
}
.runtime-state > svg:first-child {
    color: var(--accent-2);
}
.runtime-state strong {
    display: flex;
    align-items: center;
    gap: 7px;
    color: var(--accent-2);
}
.runtime-state i {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 50%;
    background: #9ca3af;
}
.runtime-state.ready i,
.runtime-state.running i {
    background: var(--ok);
    box-shadow: 0 0 0 3px var(--ok-soft);
}
.runtime-state.error strong {
    color: var(--danger);
}
.runtime-state.error i {
    background: var(--danger);
    box-shadow: 0 0 0 3px var(--danger-soft);
}

.instances-block {
    min-width: 0;
    /* 与 runtime-strip 的间距统一由 .home-main 的 gap 提供，避免再叠加外边距。 */
    margin-top: 0;
}
.instances-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 13px;
}
.instances-head h2 {
    font-size: 17px;
    font-weight: 750;
    display: flex;
    align-items: center;
    gap: 9px;
}
/* 区块标题前的主题色短竖线：视觉锚点 */
.instances-head h2::before {
    content: '';
    width: 4px;
    height: 17px;
    border-radius: 2px;
    background: var(--accent-grad);
    flex: none;
}
/* 版本管理一级化：管理入口升为 accent 药丸（页内次级主入口，不与启动键的金档打架） */
.manage-instances {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-height: 36px;
    padding: 0 14px;
    border: 1px solid color-mix(in srgb, var(--accent) 42%, var(--border));
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-2);
    font-family: inherit;
    font-size: 13px;
    font-weight: 650;
    cursor: pointer;
    transition:
        border-color 0.15s ease,
        background 0.15s ease;
}
.manage-instances:hover {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 22%, var(--card-2));
}
.manage-instances svg {
    width: 15px;
    height: 15px;
}
/* 旧固定 4 列基础档已并入下方「最近实例收纳」唯一 .instance-grid 规则（响应式统一轮收敛） */
/* Cards appear together so every action is available at the same time. */
.instance-card {
    position: relative;
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr);
    grid-template-rows: 1fr auto;
    gap: 8px 8px;
    min-width: 0;
    height: 132px;
    min-height: 132px;
    padding: 17px 14px 13px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: color-mix(in srgb, var(--card) 82%, transparent);
    cursor: pointer;
    /* hover 只动底色/边框（L 行 hover 规则：不做位移）；入场动画保留 */
    transition:
        border-color 0.18s ease,
        background 0.18s ease;
    animation: card-in var(--motion-enter) var(--ease-out) backwards;
}
@keyframes card-in {
    from {
        opacity: 0;
    }
    to {
        opacity: 1;
    }
}
/* 卡片 hover 对齐统一规则：背景 + 边框提亮，不做位移、不加阴影（页内卡片无阴影，UI_SYSTEM §2）；
 * 主操作（play）的 accent 点亮只发生在指向按钮本身 :hover（.instance-play:hover 既有规则），行 hover 不点亮。 */
.instance-card:hover {
    border-color: var(--border-strong);
    background: var(--card-2);
}
.instance-card.selected {
    border-color: var(--accent-2);
    box-shadow: inset 0 0 0 1px var(--accent);
}
.instance-icon {
    align-self: center;
    width: 36px;
    height: 36px;
}
.instance-icon.image {
    object-fit: contain;
    image-rendering: pixelated;
}
.instance-copy {
    grid-column: 2;
    padding-right: 7px;
    align-self: center;
    display: flex;
    min-width: 0;
    flex-direction: column;
    gap: 4px;
}
.instance-copy strong {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    font-size: 13px;
    line-height: 1.4;
    font-weight: 650;
    overflow-wrap: anywhere;
    word-break: break-all;
}
.instance-copy span,
.instance-last {
    overflow: hidden;
    color: var(--text-dim);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.instance-more {
    position: absolute;
    top: 4px;
    right: 4px;
    width: 20px;
    height: 20px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
}
.instance-more:hover {
    background: var(--hover);
    color: var(--text);
}
.instance-more svg {
    width: 15px;
    height: 15px;
}
.instance-last {
    grid-column: 1 / -1;
    grid-row: 2;
    padding-right: 42px;
    align-self: center;
}
.instance-play {
    grid-column: 2;
    grid-row: 2;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 38px;
    height: 32px;
    justify-self: end;
    border: 0;
    border-radius: 8px;
    background: color-mix(in srgb, var(--accent) 18%, var(--card-2));
    color: var(--accent-2);
    cursor: pointer;
}
.instance-play:hover:not(:disabled) {
    background: var(--accent);
    color: var(--on-accent);
}
.instance-play:disabled {
    opacity: 0.45;
    cursor: default;
}
.instance-play svg {
    width: 15px;
    height: 15px;
}
/* 实例空态已收编 EmptyState，旧虚线按钮样式删除 */

/* 创作者已移到底部通栏（.home-creator-bar），右栏不再有它的密度规则 */
.account-panel,
.skin-panel {
    border: 1px solid var(--border);
    border-radius: 15px;
    /* 实底（模糊只在 .shell 一层，见 App.vue） */
    background: var(--surface-solid);
    box-shadow: none;
}
.account-panel {
    min-height: 146px;
    padding: 18px;
}
.account-head {
    display: flex;
    align-items: center;
    gap: 13px;
}
.account-head :deep(.mc-avatar) {
    border-radius: 12px;
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--text) 8%, transparent);
}
.account-copy {
    display: flex;
    min-width: 0;
    flex: 1;
    flex-direction: column;
    gap: 5px;
}
.account-copy strong {
    overflow: hidden;
    font-size: 16px;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.account-copy span {
    display: flex;
    align-items: center;
    gap: 7px;
    color: var(--accent-2);
    font-size: 12px;
}
.account-copy span i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
    box-shadow: 0 0 0 3px var(--ok-soft);
}
.account-copy .offline-state {
    color: var(--text-dim);
}
.account-more,
.skin-refresh {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
}
.account-more:hover,
.skin-refresh:hover:not(:disabled) {
    color: var(--text);
    background: var(--hover);
}
.account-more svg,
.skin-refresh svg {
    width: 17px;
    height: 17px;
}
.account-placeholder {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 54px;
    height: 54px;
    border: 1px dashed var(--border-strong);
    border-radius: 12px;
    color: var(--text-dim);
    font-size: 20px;
}
.account-provider {
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr) 15px;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 44px;
    margin-top: 15px;
    padding: 0 11px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--card-2);
    color: var(--text);
    font-family: inherit;
    font-size: 12px;
    font-weight: 550;
    text-align: left;
    cursor: pointer;
}
.provider-mark.microsoft {
    background: transparent;
    border-radius: 0;
}
.provider-mark.microsoft svg {
    width: 22px;
    height: 22px;
}
.account-provider:hover {
    border-color: var(--border-strong);
}
.account-provider > svg {
    width: 15px;
    height: 15px;
    color: var(--text-dim);
}
.provider-mark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    background: linear-gradient(135deg, #f35325 0 48%, #81bc06 48% 100%);
    color: #fff;
    font-size: 12px;
    font-weight: 800;
}
.provider-mark.yggdrasil {
    background: linear-gradient(135deg, #65bd78, #268e54);
}
.provider-mark .provider-logo {
    width: 100%;
    height: 100%;
    border-radius: inherit;
    object-fit: cover;
    image-rendering: auto;
    background: #fff;
}
.provider-mark.offline {
    background: var(--card);
    color: var(--text-dim);
}

.skin-panel {
    /* 根因修复：这里原本**不是 flex 容器**，所以舞台上的 flex:1 完全不生效——
       舞台一直按内容高（3D 视图默认 340px）撑开，比面板还高，于是画到下方打卡卡上。
       改成 flex 纵列后，舞台才能按剩余空间收缩/伸展。
       不设 min-height：右栏首行的高度由 dashboard 分配，设下限会让两栏底边错位。 */
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 16px 15px 12px;
}
.skin-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 2px 8px;
}
.skin-head > div {
    display: flex;
    flex-direction: column;
    gap: 3px;
}
.skin-head h3 {
    font-size: 14px;
    font-weight: 700;
}
.skin-head span {
    color: var(--text-dim);
    font-size: 12px;
}
.skin-refresh:disabled {
    opacity: 0.4;
    cursor: default;
}
.skin-refresh .spinning {
    animation: spin 0.8s linear infinite;
}
.skin-stage {
    position: relative;
    height: 300px;
    /* 双重保险：3D 画布在容器高度变化时可能一帧内溢出（ResizeObserver 回调晚于重排），
       这里同时裁掉溢出内容 + 建立独立裁剪上下文，人物不会盖到下方「启动打卡」上。 */
    overflow: hidden;
    isolation: isolate;
    border: 1px solid color-mix(in srgb, var(--border) 78%, transparent);
    border-radius: 12px;
    background:
        radial-gradient(
            circle at 50% 82%,
            color-mix(in srgb, var(--accent) 13%, transparent),
            transparent 38%
        ),
        linear-gradient(180deg, transparent, color-mix(in srgb, var(--bg) 18%, transparent));
}
.skin-stage :deep(.viewer3d) {
    height: 100%;
    --sv3d-height: 100%;
    /* 画布不许超出舞台（默认 340px 固定高会在 flex 拉伸时溢出） */
    max-height: 100%;
    overflow: hidden;
    background: transparent;
}
.skin-stage :deep(canvas) {
    max-height: 100%;
}

.skin-overlay {
    position: absolute;
    z-index: 2;
    right: 12px;
    bottom: 12px;
    left: 12px;
    display: flex;
    min-height: 34px;
    align-items: center;
    justify-content: center;
    gap: 9px;
    padding: 7px 10px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: color-mix(in srgb, var(--card) 78%, transparent);
    color: var(--text-dim);
    font-family: inherit;
    font-size: 12px;
    font-weight: 550;
    -webkit-backdrop-filter: blur(12px);
    backdrop-filter: blur(12px);
}
.skin-overlay.action {
    cursor: pointer;
}
.skin-overlay.action:hover {
    color: var(--text);
}
.skin-overlay.error {
    color: var(--danger);
}
.skin-tip {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    width: 100%;
    margin-top: 8px;
    border: 0;
    background: transparent;
    color: var(--text-dim);
    font-family: inherit;
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
}
.skin-tip:hover {
    color: var(--accent-2);
}
.skin-tip svg {
    width: 12px;
    height: 12px;
}

/* ---------------- 版本切换抽屉（float-menu 下拉已否决删除）----------------
 * 全高右滑面板：--z-drawer 层级、遮罩变暗、内容三层（搜索 / 分组列表 / 管理版本金钮）。
 * 动效口径照 App.vue notice-panel 家族：transform translateX + --ease-out，reduced-motion 直切。 */
.drawer-backdrop {
    position: fixed;
    inset: 0;
    z-index: var(--z-drawer);
    /* 性能（用户实测开抽屉卡顿掉帧）：backdrop blur 在 1360+ 大窗是全屏逐帧重采样，
     * 是滑入动画掉帧的主因——换纯色半透明遮罩，只承担变暗不做模糊 */
    background: var(--mask);
}
.version-drawer {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: var(--z-drawer);
    display: flex;
    flex-direction: column;
    width: min(420px, calc(100vw - 32px));
    /* 玻璃家族观感（用户实测：全站浮层都是玻璃、就抽屉不透明「怪怪的」）。
     * 关键不在有没有写 blur——原来底色 94% 不透明，玻璃被底色填满、blur 根本透不出来。
     * 可见玻璃的条件是「底色够透」：退到 62%，让 blur(20px) 真正吃到后面的壁纸。
     * 掉帧大头是遮罩层（全屏逐帧重采样），遮罩仍保持纯色不加 blur；
     * 面板自身只采样 420px 窄条，滑入动画只走 transform，配 will-change 限层。
     * 文字可读性靠 saturate 压掉壁纸彩度 + 1px 亮边维持。 */
    background: color-mix(in srgb, var(--card-solid, var(--card)) 62%, transparent);
    -webkit-backdrop-filter: blur(20px) saturate(78%);
    backdrop-filter: blur(20px) saturate(78%);
    /* 合成层提示：滑入/滑出期间 backdrop 重采样集中在独立层，减少主线程布局回渗 */
    will-change: transform;
    border-left: 1px solid var(--border);
    box-shadow: var(--shadow-lg);
    outline: none;
}
.drawer-head {
    padding: var(--space-4) var(--space-4) var(--space-3);
    border-bottom: 1px solid var(--border);
}
.drawer-head h3 {
    margin: 0 0 var(--space-2);
    font-size: var(--text-md);
    font-weight: 700;
}
.drawer-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: var(--space-2) var(--space-2) var(--space-3);
}
.drawer-group {
    /* 性能（用户实测）：视口外的分组整组跳过渲染/布局，长列表滚动与展开更跟手；
     * contain-intrinsic-size 用估算组高占位，auto 记住上次实测高度防滚动条跳动 */
    content-visibility: auto;
    contain-intrinsic-size: auto 320px;
}
.drawer-group + .drawer-group {
    /* 组间间距收紧一档（用户实测「显示的太少」配套）：8px→5px，组头行高 34→30 */
    margin-top: 5px;
    padding-top: 5px;
    border-top: 1px solid color-mix(in srgb, var(--border) 55%, transparent);
}
/* 组头：折叠主钮（chevron 旋转指示）+ 当前标记 + 上移/下移（WCAG 单指针替代）；
 * 整头 Pointer 自制拖拽重排（Tauri dragDropEnabled 拦截 HTML5 dnd，见 script 注释），
 * 顺序落 settings.folders 全量保存，两套排序并存 */
.drawer-group-head {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 30px;
    margin-bottom: 3px;
    padding: 2px 4px 2px 2px;
    border-radius: var(--radius-sm);
    background: transparent;
    cursor: grab;
    /* 触屏/笔：手势归拖拽（位移阈值 6px 起拖），滚动从实例列表区发起 */
    touch-action: none;
}
.drawer-group-head:active {
    cursor: grabbing;
}
.drawer-group-head:hover .drawer-fold {
    background: var(--hover);
    color: var(--text);
}
.drawer-group-head.drag-over {
    outline: 1px dashed var(--accent);
    outline-offset: -1px;
    background: var(--accent-soft);
}
.drawer-group-head.dragging {
    opacity: 0.45;
}
.drawer-fold {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 7px;
    min-width: 0;
    min-height: 30px;
    padding: 0 6px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-dim);
    font-family: inherit;
    font-size: var(--text-xs);
    font-weight: 650;
    text-align: left;
    cursor: pointer;
    transition:
        background 0.15s ease,
        color 0.15s ease;
}
.drawer-fold-chevron {
    flex: none;
    transition: transform 0.15s ease;
}
.drawer-fold-chevron.open {
    transform: rotate(90deg);
}
.drawer-group-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.drawer-group-count {
    flex: none;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--card-2);
    color: var(--text-dim);
    font-size: 12px;
    font-weight: 700;
}
.drawer-group-now {
    flex: none;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-2);
    font-size: 12px;
    font-weight: 700;
}
.drawer-group-movers {
    display: flex;
    flex: none;
    gap: 2px;
}
.drawer-move {
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-dim);
    font-family: inherit;
    font-size: 12px;
    font-weight: 600;
    padding: 3px 5px;
    cursor: pointer;
}
.drawer-move:hover:not(:disabled) {
    background: var(--hover);
    color: var(--text);
}
.drawer-move:disabled {
    opacity: 0.35;
    cursor: default;
}
.drawer-group-empty {
    margin: 0;
    padding: 4px 10px 8px 34px;
    color: var(--text-dim);
    font-size: var(--text-xs);
}
.drawer-item {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    min-height: 56px;
    padding: 8px 10px;
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    transition:
        background 0.15s ease,
        border-color 0.15s ease;
}
.drawer-item:hover {
    background: var(--hover);
}
.drawer-item.active {
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent) 40%, var(--border));
}
.drawer-item-icon {
    width: 28px;
    height: 28px;
    flex: none;
    object-fit: contain;
    image-rendering: pixelated;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--card-2);
}
.drawer-item-copy {
    display: flex;
    min-width: 0;
    flex: 1;
    flex-direction: column;
    gap: 2px;
}
.drawer-item-copy strong {
    overflow: hidden;
    font-size: var(--text-sm);
    font-weight: 650;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.drawer-item-copy small {
    overflow: hidden;
    color: var(--text-dim);
    font-size: var(--text-xs);
    text-overflow: ellipsis;
    white-space: nowrap;
}
.drawer-item-fav {
    flex: none;
    color: #f5b301;
}
.drawer-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 96px;
    padding: var(--space-4);
    color: var(--text-dim);
    font-size: var(--text-sm);
    text-align: center;
}
/* 悬浮轻量操作（行内三小钮）：hover 浮现，行内按钮不抢实例选中点击。
 * 三小钮 24px 同档，间隙 --space-1；danger 钮 hover 点红。触屏无 hover：
 * 长按 contextmenu 兜底（原生右键菜单通道仍在），钮本身也可被 Tab 聚焦。 */
.drawer-row-acts {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-1);
    width: 0;
    overflow: hidden;
    opacity: 0;
    border-radius: var(--radius-sm);
    /* 收起时给层叠提示让位：图标/收藏先隐藏，让宽度给名字 */
    transition:
        width 0.16s var(--ease-out),
        opacity 0.16s ease;
}
.drawer-item:hover .drawer-row-acts,
.drawer-item:focus-visible .drawer-row-acts,
.drawer-row-acts.open {
    width: 3 * 24px + 2 * var(--space-1);
    opacity: 1;
}
/* 收起态兜底：宽 0 + overflow hidden 已裁掉，但防止聚焦顺序里残留描边 */
.drawer-row-act {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 7px;
    background: color-mix(in srgb, var(--card-solid, var(--card)) 82%, transparent);
    color: var(--text-dim);
    cursor: pointer;
}
.drawer-row-act:hover {
    border-color: var(--border-strong);
    background: var(--hover);
    color: var(--text);
}
.drawer-row-act.danger:hover {
    border-color: color-mix(in srgb, var(--danger) 55%, var(--border));
    background: var(--danger-soft);
    color: var(--danger);
}
.drawer-foot {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border-top: 1px solid var(--border);
}
/* 添加文件夹次级钮：占位左端、金钮右端（space-between 由 ghost flex:1 收口） */
.drawer-foot .drawer-foot-add {
    margin-right: auto;
}
.drawer-foot .drawer-foot-add svg {
    width: 14px;
    height: 14px;
}
/* 抽屉行重命名弹窗输入与报错（AppModal 全局壳内，scoped 直配类名） */
.drawer-rename-input {
    width: 100%;
    margin-top: 4px;
}
.confirm-error {
    margin: 10px 0 0;
    color: var(--danger);
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
}
.drawer-fade-enter-active,
.drawer-fade-leave-active {
    transition: opacity var(--motion-fast) ease;
}
.drawer-fade-enter-from,
.drawer-fade-leave-to {
    opacity: 0;
}
.drawer-slide-enter-active {
    transition: transform var(--motion-enter) var(--ease-out);
}
.drawer-slide-leave-active {
    transition: transform var(--motion-normal) var(--ease-out);
}
.drawer-slide-enter-from,
.drawer-slide-leave-to {
    transform: translateX(105%);
}
@media (prefers-reduced-motion: reduce) {
    .drawer-fade-enter-active,
    .drawer-fade-leave-active,
    .drawer-slide-enter-active,
    .drawer-slide-leave-active {
        transition: none;
    }
}

/* 日志弹窗外壳已收编 AppModal（遮罩/标题/按钮行走全局 .modal 体系），旧 .log-mask/.log-dialog 样式删除 */
.log-subtitle {
    margin: -6px 0 0;
    color: var(--text-dim);
    font-size: 12px;
}
.log-failure {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 18px;
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 12px;
}
.log-failure button {
    padding: 6px 10px;
    border: 1px solid var(--danger-border);
    border-radius: 7px;
    background: transparent;
    color: var(--danger);
    cursor: pointer;
}
.log-body {
    min-height: 220px;
    /* AppModal 外壳下给日志区内部滚动上限，按钮行不随日志滚走 */
    max-height: min(460px, 58vh);
    overflow: auto;
    padding: 14px 18px;
    background: color-mix(in srgb, var(--bg) 42%, transparent);
    user-select: text;
}
.log-body pre {
    display: flex;
    flex-direction: column;
    color: var(--text-dim);
    font:
        11.5px/1.65 'Cascadia Code',
        Consolas,
        monospace;
    white-space: pre-wrap;
    word-break: break-all;
}
.log-empty {
    padding: 70px 0;
    color: var(--text-dim);
    text-align: center;
}

@media (min-width: 1181px) and (max-width: 1280px) {
    .hero-content {
        padding: 38px 26px 25px;
    }
    .launch-combo {
        min-width: 242px;
        height: 62px;
    }
    .launch-main {
        padding: 0 16px;
        font-size: 17px;
    }
    .hero-settings {
        min-width: 126px;
        padding: 0 13px;
    }
    .hero-more {
        width: 46px;
    }
    .runtime-item {
        grid-template-columns: 28px minmax(0, 1fr);
        padding: 0 12px;
    }
    .runtime-item > svg:first-child {
        width: 23px;
        height: 23px;
    }
    .runtime-chevron {
        display: none;
    }
}

@media (max-width: 700px) {
    .hero-content {
        padding: 16px;
    }
    .hero-actions {
        flex-direction: column;
        align-items: stretch;
    }
    .hero-secondary-actions {
        width: 100%;
    }
    .hero-settings {
        flex: 1;
    }
    .launch-combo {
        width: 100%;
        height: 56px;
    }
    .launch-main {
        min-width: 0;
    }
    .runtime-strip {
        grid-template-columns: minmax(0, 1fr);
    }
    .runtime-item {
        min-height: 56px;
    }
    .runtime-item + .runtime-item {
        border-top: 1px solid var(--border);
        border-left: 0;
    }
}

/* 旧 max-height:760px 压缩档已废弃（其 min-height:660px 恰是矮视口滚动的元凶），由文末「首页一屏化」高度分档接管 */

/* 注意：这里曾有一条 `grid-template-columns: ... minmax(250px, 290px)`
   把右栏死钉在 250~290px —— 它是「热力格只有 12px」的直接原因（宽度全被它锁死），
   已删除。右栏宽度统一由文件开头的 .home-dashboard 主规则决定。
   教训：同一选择器在多处重复定义列宽，改一处不改另一处，排查会极费时间。 */
.hero-card {
    height: var(--banner-h);
    max-height: 360px;
    min-height: 320px;
}
.hero-content {
    padding: 24px;
    justify-content: space-between;
}
.hero-metadata-slot {
    min-height: 0;
}
.hero-kicker {
    font-size: 12px;
    align-self: flex-start;
    padding: 5px 10px;
}
.hero-content h1,
.hero-content h1.long-name {
    font-size: clamp(24px, 2.6vw, 32px);
    line-height: 1.25;
    max-width: 100%;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
}
.hero-edition {
    margin-top: 8px;
    gap: 10px;
}
.hero-game-version {
    font-size: 15px;
}
.launch-main {
    min-height: 56px;
    min-width: 180px;
    font-size: 21px;
    padding: 0 24px;
}
.hero-actions {
    gap: 12px;
    flex-wrap: wrap;
}
.runtime-strip {
    min-height: 68px;
    padding: 8px;
}
.runtime-item {
    padding: 10px 12px;
}
/* 最近实例收纳（响应式统一轮：列数唯一来源）：auto-fill 网格按容器宽度自适应列数——
 * 最小轨宽取 240px 与三分之一槽宽（33.333% - 8px）的较大值：宽容器封顶 3 列，
 * 1360/2560 视口都不会涨到第 4 列；窄容器仍按 240px 下限自然退成 2/1 列。
 * 必须 auto-fill 而非 auto-fit：空轨道不塌陷——实例少于 列×行 格子时尾部留白对齐，
 * 而不是把剩余卡拉伸变形；卡数 = 列×行 由 JS 读解析轨道数后填满（见 script 顶部分档注释）。
 * 区块与网格均按内容定高，不用 flex 分配剩余空间，避免实例少时拉大行距。 */
.instances-block {
    flex: 0 0 auto;
    display: flex;
    flex-direction: column;
    /* 内容贴顶：卡片网格不再被拉伸撑开（拉伸会让行距随窗口高度漂移） */
    justify-content: flex-start;
    /* 实底（模糊只在 .shell 一层，见 App.vue） */
    background: var(--surface-solid);
    border-radius: var(--radius-lg);
    padding: 16px;
}
.instances-head {
    margin-bottom: 10px;
}
.instance-grid {
    flex: 0 0 auto;
    /* 贴顶排列，行距恒定。此前 space-evenly 把剩余高度均摊进行间，
       2 行时会拉出几十到上百像素的缝（用户截图里两行像被拆散）；
       居中又会在高窗口把第一行推离标题一大截。剩余高度统一留在区块底部。 */
    align-content: start;
    display: grid;
    grid-template-columns: repeat(
        auto-fill,
        minmax(max(240px, calc(33.333% - 8px)), 1fr)
    );
    gap: 12px;
}
/* 最近游戏行卡（用户实测修正：信息量回收）：flex 行布局，非文字元素全面压缩——
 * 图标 28px、⋯ 28px；行尾「更多 + 启动」收成动作组，启动保留可见文本，
 * gap --space-1（--space-1~2 档）；名字列拿回剩余宽度，副文整行省略。 */
.home-dashboard .instance-card {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    min-height: 84px;
    height: auto;
    padding: var(--space-3) var(--space-2);
    /* 边界感（用户实测修正）：完整卡片框取代单条底边线——四边 border + 面底 + 圆角 */
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: none;
    /* 行卡实底与区块同族（模糊只在 .shell 一层） */
    background: var(--surface-solid);
}
.instance-card.selected {
    border-color: var(--accent-2);
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 1px var(--accent);
}
.instance-card:hover {
    background: var(--hover);
    border-color: var(--border-strong);
}
.instance-card.selected:hover {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 26%, var(--accent-soft));
}
.instance-card .instance-icon {
    flex: none;
    width: 28px;
    height: 28px;
}
.instance-card .instance-copy {
    flex: 1;
    min-width: 0;
    /* 图标与文字之间补回 4px（卡 gap 是 --space-1）：视觉 8px；去掉基卡的 7px 右内距，宽度全给文字 */
    padding-left: var(--space-1);
    padding-right: 0;
    gap: var(--space-1);
}
.instance-copy strong {
    display: block;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    word-break: normal;
}
.instance-actions {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-1);
}
.instance-more,
.instance-last,
.instance-play {
    position: static;
    margin: 0;
}
/* 最近游玩顺序已由网格表达，精确时间留在版本管理页，首页行卡不再重复铺开。 */
.home-dashboard .instance-card .instance-last {
    display: none;
}
.instance-more {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: transparent;
    color: var(--text-dim);
}
.instance-more:hover {
    border-color: var(--border-strong);
    background: var(--hover);
    color: var(--text);
}
.instance-play {
    flex: none;
    width: auto;
    min-width: 64px;
    height: 32px;
    padding: 0 10px;
    gap: 5px;
    border: 1px solid color-mix(in srgb, var(--accent) 38%, var(--border));
    border-radius: 8px;
    background: var(--accent-soft);
    color: var(--accent-2);
    font-family: inherit;
    font-size: var(--text-sm);
    font-weight: 650;
}
.instances-block {
    background: var(--surface-solid);
    border-radius: var(--radius-lg);
    padding: 16px;
}
.instances-head {
    margin-bottom: 8px;
}
.account-panel {
    border-radius: var(--radius-lg);
    border-bottom: 1px solid var(--border);
    box-shadow: none;
    padding: 16px;
}
.skin-panel {
    /* 独立的完整卡片：此前是「账号+皮肤」上下拼接的连卡（负边距 -16px、共享边框），
       两卡接缝处会互相压住 4~6px，且窗口变窄时接缝错位更明显。 */
    border-radius: var(--radius-lg);
    margin-top: 0;
    border-top: 1px solid var(--border);
    box-shadow: none;
    padding: 16px;
}
.skin-stage {
    height: 260px;
    min-height: 220px;
}
.account-head {
    gap: 10px;
}
.hero-shade {
    background: linear-gradient(
        180deg,
        rgba(0, 0, 0, 0.16),
        rgba(0, 0, 0, 0.18) 30%,
        rgba(0, 0, 0, 0.68)
    );
}
/* 窄窗口的右栏分区由文末统一断点接管；旧 flex 横排最小宽度会撑出横向滚动，已删除。 */

/* ==================================================================
   首页布局（2026-11-18 一次性重写，取代此前十余轮叠加的补丁）
   ------------------------------------------------------------------
   只有三条不变式，其余全部由它们推出：
   ① 双栏：主区 flex 吃掉剩余宽度，右栏**固定**宽度（clamp 有上下限但不参与挤压）。
   ② 窗口窄到放不下双栏 → 上下堆叠（单一断点 950px），不靠 minmax 硬撑。
   ③ 右栏纵向：账号按内容，皮肤与打卡按比例分剩余；两栏各自裁剪。

   教训（为什么之前会元素重叠）：同一选择器在多处写 grid-column/row、
   flex 值得反复覆盖，后写的盖掉前写的、断点里的又被主规则拽回去。
   现在**每个属性只在一处定义**。
   ================================================================== */

/* ---------- ① 栅格：双栏 / 单栏 ---------- */
.home-dashboard {
    display: grid;
    /* 右栏固定区间，不参与「谁挤谁」：窄于此区间就直接走断点改单栏 */
    grid-template-columns: minmax(0, 1fr) clamp(300px, 24vw, 420px);
    /* 首行吃掉多余高度、末行贴底。
       首行给 1fr 并有 min-content 下限：窗口够高时它吸收剩余空间，
       内容更高时（矮窗口 / 实例多）自动撑到内容高度、整页滚动——
       不会把内容压扁或盖到署名条上。
       末行若写 1fr，超高窗口下多余高度会全进这一行，
       署名条被顶在屏幕中间、下面留一大片空白（2K 屏实测）。 */
    grid-template-rows: minmax(min-content, 1fr) auto;
    gap: 14px;
    width: 100%;
    max-width: 1560px;
    margin: 0 auto;
    min-width: 0;
    min-height: 0;
    /* 窗口够高时才由 flex 拉满一屏；内容更高时按内容高度滚动（flex-grow 不会压缩内容） */
    flex: 1 0 auto;
}
.home-main {
    display: flex;
    flex-direction: column;
    gap: 14px;
    grid-column: 1;
    grid-row: 1;
    min-width: 0;
    min-height: 0;
}
.home-main .hero-card {
    flex: 1 0 var(--banner-h);
    max-height: none;
}
.home-side {
    display: flex;
    flex-direction: column;
    gap: 12px;
    grid-column: 2;
    grid-row: 1;
    min-width: 0;
    min-height: 0;
    /* 网格行高是 auto：本列高度 = 内容高度，与主区取较高者。
       因此这里不裁剪、不做 overflow 兜底——右栏高就整行变高，页面滚动。 */
}
.home-dashboard > .creator-card {
    grid-column: 1 / -1;
    grid-row: 2;
    /* 签名条贴底：第 2 行吃掉多余高度，本卡在行内靠下，不再被拉高 */
    align-self: end;
}

/* ---------- ② 右栏纵向分配 ---------- */
.home-side .account-panel {
    flex: 0 0 auto;
}
.home-side .skin-panel {
    /* 网格行高是 auto（内容决定），所以这里不能用 basis:0 的「平分」写法——
       容器没有确定高度时 basis:0 会让面板塌成一条。
       改成 basis:auto + 明确的基础高度：窗口够高时靠 grow 吃掉多余空间
       （与左侧「最近游戏」底边齐平），内容更高时按内容自然排布。 */
    flex: 1 1 auto;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
}
.home-side .skin-stage {
    /* 3D 画布需要确定高度才画得出来（--sv3d-height:100% 在 auto 父级下解析为 0）。
       基础高度随视口，卡片有多余空间时向下扩展；上限 420px，避免超高屏人物失真。 */
    flex: 1 1 180px;
    height: clamp(180px, 24vh, 320px);
    min-height: 180px;
    max-height: 420px;
    overflow: hidden;
}
.home-side .home-heatmap {
    /* 打卡卡按内容撑高：格子边长由宽度决定，7 行该多高就多高。
       卡片跟着内容走，多余高度由皮肤卡吸收。 */
    flex: 0 0 auto;
    display: grid;
    grid-template-rows: auto auto auto;
    gap: 12px;
    min-height: 0;
}
.home-side .home-heatmap :deep(.heatmap-grid-button) {
    padding: var(--space-2);
    border: 1px solid color-mix(in srgb, var(--border-strong) 55%, transparent);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--bg) 30%, transparent);
}

/* ---------- ③ 内容区不够宽时，右栏整组移到下方 ----------
 * 与 1.0.2 基线一致：861~1180px 仍保持双栏，避免中等宽度窗口突然变成长页；
 * 860px 及以下才堆叠，窄档右栏改两列，卡片不设宽度下限。 */
@media (max-width: 860px) {
    .home-dashboard {
        /* 高度不足时宁可整页纵向滚动，也不许把主区压扁后让右栏盖上来 */
        flex: 1 0 auto;
        grid-template-columns: minmax(0, 1fr);
        /* 最后一行吃掉多余高度：窗口高时署名条仍贴底，不会浮在半空 */
        grid-template-rows: auto auto minmax(0, 1fr);
    }
    .home-main {
        grid-column: 1;
        grid-row: 1;
        /* 堆叠档里高度是内容决定的：主区保持内容高度，实例区块不抢占视口剩余空间。 */
        flex: 0 0 auto;
    }
    .home-main .instances-block {
        flex: 0 0 auto;
    }
    .home-main .instance-grid {
        align-content: start;
    }
    .home-side {
        display: grid;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        grid-template-rows: auto auto;
        grid-column: 1;
        grid-row: 2;
        gap: 12px;
        align-items: start;
    }
    .home-side > * {
        min-width: 0;
    }
    .home-side .account-panel {
        grid-column: 1;
        grid-row: 1;
    }
    .home-side .home-heatmap {
        grid-column: 1;
        grid-row: 2;
    }
    .home-side .skin-panel {
        grid-column: 2;
        grid-row: 1 / span 2;
        align-self: stretch;
        display: flex;
        flex-direction: column;
        min-height: 0;
        /* 与左列两张独立卡同口径：独立边框 + 圆角，不再是上下拼接的连卡 */
        margin-top: 0;
        border: 1px solid var(--border);
        border-radius: var(--radius-lg);
        box-shadow: none;
    }
    .home-side .skin-stage {
        /* 堆叠档：面板高度由内容决定，舞台必须拿到确定高度，
           否则 `--sv3d-height:100%` 在 auto 父级下解析不出、3D 画布塌成一条。 */
        flex: 0 0 auto;
        height: 280px;
        min-height: 220px;
    }
    .home-dashboard > .creator-card {
        grid-column: 1;
        grid-row: 3;
        align-self: end;
    }
    .hero-card {
        max-height: 360px;
    }
}

/* 极窄兜底（正常桌面受 960×620 最小窗口约束走不到这里）：
 * 两列再压缩就失去意义，退成单列、各自按内容撑高。 */
@media (max-width: 860px) {
    .home-side {
        grid-template-columns: minmax(0, 1fr);
        grid-template-rows: auto auto auto;
    }
    .home-side .account-panel {
        grid-column: 1;
        grid-row: 1;
    }
    .home-side .skin-panel {
        grid-column: 1;
        grid-row: 2;
        align-self: start;
    }
    .home-side .home-heatmap {
        grid-column: 1;
        grid-row: 3;
    }
    .home-side .skin-stage {
        height: 260px;
    }
}
.skin-panel .skin-tip {
    margin-bottom: 0;
}
.hero-card .hero-image {
    object-position: center 42%;
}
.account-panel {
    padding: 16px;
}
.hero-card .hero-image {
    object-position: center 42%;
}

/* ---------------- 版本管理一级化：hero 大号当前实例卡 ----------------
 * 图标 + 实例名 + 加载器/MC tag + chevron-down；点击/回车/空格展开 version-menu。
 * 置于内容栈最前 = 视觉动线第一落点（HMCL 版本卡模型；launch 右侧小箭头降为次入口）。 */
.hero-version-card {
    display: flex;
    align-items: center;
    gap: 10px;
    width: fit-content;
    max-width: 100%;
    /* 用户实测修正：大卡收一档——logo 34px、字号 --text-xl、内边距收紧，可点但不再喧宾夺主 */
    padding: 6px 14px 6px 6px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 12px;
    background: rgba(9, 13, 14, 0.5);
    -webkit-backdrop-filter: blur(14px);
    backdrop-filter: blur(14px);
    color: inherit;
    text-align: left;
    font-family: inherit;
    cursor: pointer;
    transition:
        border-color 0.18s ease,
        background 0.18s ease;
}
/* 行 hover 统一规则：底色/边框提亮 + chevron 点亮，不做位移 */
.hero-version-card:hover {
    border-color: color-mix(in srgb, var(--accent) 55%, rgba(255, 255, 255, 0.32));
    background: rgba(15, 24, 25, 0.62);
}
.hero-version-card:hover .hero-version-chevron {
    color: #fff;
}
.hero-version-card:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
}
.hero-version-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    flex: none;
    overflow: hidden;
    border: 1px solid rgba(255, 255, 255, 0.2);
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.82);
}
.hero-version-icon img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    image-rendering: pixelated;
}
/* 一行式紧凑卡（用户实测修正）：图标 30px + 名字 --text-lg + tag 同行内联 + chevron 行尾，
 * 整卡高度 ≤64px，名字超长走行内省略（完整名在 title）。
 * 用户追加实测（Cobblemon 长名）：名字挤掉右侧 MC 版本数字与 loader tag——
 * 名字 flex:1 + min-width:0 单行省略让位，版本数字/tag 收 flex-shrink:0 永不被挤；
 * 超长时先省略名字，其余元素（图标/版本/tag/chevron）完整保留。 */
.hero-version-card h1 {
    display: block;
    flex: 1 1 auto;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    font-size: var(--text-lg);
    line-height: 1.3;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.hero-version-card h1.long-name {
    font-size: var(--text-md);
}
.hero-version-card .hero-edition {
    display: inline-flex;
    /* 版本数字 + loader tag 一行里永不被长名挤掉（用户追加实测 #3） */
    flex: none;
    flex-shrink: 0;
    max-width: 55%;
    overflow: hidden;
    align-items: center;
    margin: 0;
    gap: 6px;
    font-size: 12px;
    white-space: nowrap;
}
.hero-version-card .hero-game-version {
    font-size: 12px;
}
.hero-version-chevron {
    flex: none;
    color: rgba(255, 255, 255, 0.75);
    transition: transform 0.18s ease;
}
.hero-version-card[aria-expanded='true'] .hero-version-chevron {
    transform: rotate(180deg);
}
/* 无横幅浅底变体：卡片转实底深字，随既有 .no-banner 家族 */
.no-banner .hero-version-card {
    background: var(--card-2);
    border-color: var(--border);
    -webkit-backdrop-filter: none;
    backdrop-filter: none;
}
.no-banner .hero-version-card:hover {
    border-color: var(--border-strong);
    background: var(--hover);
}
.no-banner .hero-version-icon {
    border-color: var(--border);
    background: var(--card);
    color: var(--text-dim);
}
.no-banner .hero-version-chevron {
    color: var(--text-dim);
}
.no-banner .hero-version-card:hover .hero-version-chevron {
    color: var(--text);
}

/* ---------------- 首页一屏化（2026-11-14 用户拍板；响应式统一轮修订）----------------
 * 1360×860 / 1390×860 / 1600×860 与 960×620 零滚动（desktop 分支；Android 台有自己的布局不受限）。
 * 内容组成不随窗口尺寸跳变：右栏四卡只有 <700h 一个降级断点（本档 900h 只收紧密度）；
 * 最近游戏卡数 = 列数(grid auto-fill) × 行数(≥800h 两行 / <800h 一行)，与 JS 分档一一对应。
 * 视口预算：顶栏 ~74px + content padding(48/32) 之后，860h≈738px、620h≈514px。 */
@media (max-height: 900px) {
    .home-dashboard {
        min-height: 0;
    }
    .hero-card {
        /* 高度预算按实测反推：860h 视口可用 738px，减去署名条 49 + 间距 14
         * 只剩 675px 给首行；右栏（账号 143 + 皮肤 + 打卡 255 + 间距 20）已是行高来源。
         * 主区 hero 300→260、右栏舞台 24vh→18vh 后首行 667px，整页 730px ≤ 738px，
         * 默认 1360×860 重新回到一屏内；更矮的窗口才允许滚动。 */
        height: 260px;
        max-height: none;
        min-height: 0;
    }
    .hero-content {
        padding: 24px 24px 18px;
    }
    .hero-content h1,
    .hero-content h1.long-name {
        font-size: clamp(22px, 2.4vw, 30px);
    }
    .launch-combo {
        height: 62px;
    }
    .runtime-strip {
        min-height: 56px;
    }
    .instances-block {
        padding: 12px;
        margin-top: 0;
    }
    /* 右栏四卡常驻（响应式统一轮，用户拍板：账号/皮肤/创作者/启动打卡不随窗口尺寸消失，
     * 旧「900h 藏热力图」规则废除）。本档只做密度收紧、不做删卡、不截内容：
     * 皮肤舞台与热力格子按 vh 连续缩放、账号卡去 min-height，创作者正文保持完整——
     * 实测 860h 内容预算 738px 下右栏约 699px，四卡齐住且有余量；<700h 才整卡降级（见 700h 档）。 */
    .home-side {
        gap: 10px;
    }
    .account-panel {
        min-height: 0;
        padding: 14px;
    }
    /* 舞台高度不在这里收紧：只在双栏档生效的规则见本段之后的
       `(min-width:1181px) and (max-height:900px)` 块，
       窄屏堆叠档需要固定 280px 才看得清人物。 */
    .home-side .skin-panel {
        padding: 12px;
    }
    .home-side .home-heatmap {
        padding: 12px;
    }
    /* 矮视口不再单独钳格子高度——格子边长由容器行高决定（见主规则），
       这里只收紧最小高，避免 <700h 时格子退化成细线。 */
    .home-side .home-heatmap :deep(.heatmap-cell) {
        min-height: 5px;
    }
}
/* 双栏 + 矮视口：右栏是本档的行高来源，舞台按视口高度连续收缩
 *（860h≈155px），右栏总和才装得进首行预算。
 * 必须限定 min-width：窄屏堆叠档里皮肤卡与打卡并排，舞台需要固定 280px 才看得清人物。 */
@media (min-width: 1181px) and (max-height: 900px) {
    .home-side .skin-stage {
        height: clamp(150px, 18vh, 300px);
        min-height: 150px;
    }
}
@media (max-height: 700px) {
    .hero-card {
        height: 196px;
    }
    .hero-content {
        padding: 14px 20px 12px;
    }
    .hero-kicker {
        min-height: 0;
        padding: 3px 10px;
        font-size: 12px;
    }
    .hero-content h1,
    .hero-content h1.long-name {
        /* 矮视口在已收窄的大卡上再降一档（基础档现为 --text-lg） */
        font-size: var(--text-md);
    }
    /* 装饰性动画文案在矮 hero 里让位（196px 高度装不下第四行） */
    .hero-scene-copy {
        display: none;
    }
    /* 1080px 断点的两行堆叠在矮视口放不下：恢复单行，主操作与次操作并排 */
    .hero-actions {
        flex-wrap: nowrap;
        align-items: flex-end;
        gap: 10px;
    }
    .hero-secondary-actions {
        width: auto;
    }
    .hero-version-icon {
        width: 26px;
        height: 26px;
        border-radius: 7px;
    }
    .hero-version-card {
        gap: 10px;
        padding: 6px 12px 6px 6px;
    }
    .hero-edition {
        margin-top: 0;
        gap: 8px;
        font-size: 13px;
    }
    .launch-combo,
    .launch-main {
        min-height: 0;
    }
    .launch-combo {
        height: 52px;
        min-width: 0;
        /* 抵消 1080px 断点的 width:100%——矮视口单行布局里主次操作并排 */
        width: auto;
        flex: 1;
    }
    .launch-main {
        font-size: 16px;
        padding: 0 18px;
    }
    .hero-settings,
    .hero-more {
        height: 40px;
    }
    .hero-settings {
        min-width: 0;
    }
    .home-main {
        gap: 10px;
    }
    .runtime-strip {
        min-height: 48px;
        padding: 6px;
    }
    .runtime-item {
        padding: 6px 10px;
    }
    .runtime-item > svg:first-child {
        width: 20px;
        height: 20px;
    }
    .instances-block {
        padding: 10px;
    }
    .instances-head {
        margin-bottom: 6px;
    }
    .instances-head h2 {
        font-size: 15px;
    }
    .home-dashboard .instance-card {
        min-height: 52px;
        padding: var(--space-2);
        gap: var(--space-1);
    }
    .instance-grid {
        gap: 8px;
    }
    .home-side {
        gap: 10px;
    }
    /* 矮视口不再隐藏启动打卡：内容按需纵向滚动，功能不因窗口高低消失
       （UX：不可用 ≠ 消失；这里连「不可用」都不是，只是需要滚一下）。 */
    .account-panel {
        min-height: 0;
        padding: 12px;
    }
    .account-provider {
        min-height: 40px;
        margin-top: 10px;
    }
    .skin-panel {
        padding: 12px;
    }
    .home-side .skin-stage {
        /* 极矮视口（<700h）同样给确定高度，高度不足靠整页滚动解决。
           只在窄屏堆叠档生效；双栏档由上方 900h 块的 clamp 接管，
           两者同时命中的叠层顺序以本块为准会误压双栏档的舞台。 */
        height: 240px;
        min-height: 200px;
    }
}
@media (min-width: 1181px) and (max-height: 700px) {
    .home-side .skin-stage {
        height: clamp(150px, 16vh, 240px);
        min-height: 150px;
    }
}

/* ---------------- Android 主页（按手绘布景落地） ----------------
   中：舞台（背景图 + 框起的版本名 + 两角操作 + 状态 pill）；
   右：操作坞（账号卡 → 皮肤预览(3D) → 启动按钮）。固定一屏不滚动。 */
.m-launchpad {
    position: absolute;
    /* shell 的 padding 已消化系统栏安全区，这里只需要常规内边距 */
    inset: 8px;
    display: flex;
    gap: 10px;
    min-height: 0;
    overflow: hidden;
}
/* ---------- 中：舞台 ---------- */
.m-stage {
    position: relative;
    flex: 1;
    min-width: 0;
    overflow: hidden;
    border: 1px solid color-mix(in srgb, var(--border) 95%, white 4%);
    border-radius: var(--radius-lg);
    /* 实底（模糊只在 .shell 一层） */
    background: var(--surface-solid);
    box-shadow: var(--shadow);
}
.m-stage-bg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 42%;
}
.m-stage-shade {
    position: absolute;
    inset: 0;
    background: linear-gradient(200deg, rgba(8, 12, 13, 0.42) 0%, rgba(8, 12, 13, 0.2) 45%, rgba(8, 12, 13, 0.66) 100%);
}
.m-stage-head {
    position: absolute;
    top: 12px;
    left: 14px;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 10px;
}
.m-kicker {
    padding: 4px 10px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 7px;
    background: rgba(9, 13, 14, 0.5);
    color: #f4f7f5;
    font-size: var(--text-xs);
    font-weight: 650;
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
}
/* 版本名称：框起的胶囊元素（用户草稿要求） */
.m-namechip {
    max-width: 46vw;
    height: 34px;
    padding: 0 14px;
    border: 1px solid rgba(255, 255, 255, 0.3);
    border-radius: 999px;
    background: rgba(9, 13, 14, 0.56);
    color: #fff;
    font-family: inherit;
    font-size: var(--text-md);
    font-weight: 750;
    text-overflow: ellipsis;
    white-space: nowrap;
    overflow: hidden;
    cursor: pointer;
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
    transition: border-color 0.15s ease;
}
.m-namechip:hover {
    border-color: rgba(255, 255, 255, 0.55);
}
.m-stage.no-version .m-namechip {
    border-style: dashed;
    color: rgba(244, 247, 245, 0.85);
}
/* 右上：运行状态 pill */
.m-status {
    position: absolute;
    top: 15px;
    right: 14px;
    z-index: 1;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 56%;
    height: 30px;
    padding: 0 12px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 999px;
    background: rgba(9, 13, 14, 0.5);
    color: rgba(244, 247, 245, 0.88);
    font-size: var(--text-xs);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
}
.m-status i {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-dim);
}
.m-status.is-running i {
    background: var(--accent-2);
}
.m-status.is-ready i {
    background: var(--ok);
}
.m-status.is-error i {
    background: var(--danger);
}
/* 底部两角：版本设置 / 更改版本 */
.m-stage-corner {
    position: absolute;
    bottom: 14px;
    z-index: 1;
}
.m-stage-corner.left {
    left: 14px;
}
.m-stage-corner.right {
    right: 14px;
}
.m-corner-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 40px;
    padding: 0 16px;
    border: 1px solid rgba(255, 255, 255, 0.22);
    border-radius: 999px;
    background: rgba(9, 13, 14, 0.56);
    color: #f4f7f5;
    font-family: inherit;
    font-size: var(--text-sm);
    font-weight: 650;
    cursor: pointer;
    -webkit-backdrop-filter: blur(12px);
    backdrop-filter: blur(12px);
    transition:
        background 0.15s ease,
        border-color 0.15s ease;
}
.m-corner-btn:hover {
    background: rgba(20, 30, 32, 0.7);
    border-color: rgba(255, 255, 255, 0.4);
}
.m-corner-btn svg {
    width: 15px;
    height: 15px;
    opacity: 0.85;
}
/* ---------- 右：操作坞 ---------- */
.m-dock {
    display: flex;
    flex-direction: column;
    gap: 12px;
    flex: none;
    width: 180px;
    min-height: 0;
}
.m-account {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: none;
    height: 58px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--card);
    color: var(--text);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    transition: border-color 0.15s ease;
}
.m-account:hover {
    border-color: var(--border-strong);
}
.m-account-info {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
}
.m-account-info b {
    overflow: hidden;
    font-size: var(--text-md);
    font-weight: 750;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.m-account-info i {
    overflow: hidden;
    color: var(--text-dim);
    font-size: var(--text-xs);
    font-style: normal;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.m-skin {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
    flex-direction: column;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--card);
    cursor: pointer;
    overflow: hidden;
}
.m-skin-stage {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--bg) 42%, transparent);
}
.m-skin-stage :deep(.viewer3d) {
    width: 100%;
    height: 100%;
}
.m-skin-overlay {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: color-mix(in srgb, var(--bg) 40%, transparent);
}
.m-skin-overlay .spin {
    width: 22px;
    height: 22px;
    border: 2px solid var(--accent);
    border-top-color: transparent;
    border-radius: 50%;
    animation: mspin 0.8s linear infinite;
}
@keyframes mspin {
    to {
        transform: rotate(360deg);
    }
}
.m-skin-hint {
    flex: none;
    padding: 7px 12px;
    color: var(--text-dim);
    font-size: var(--text-xs);
    text-align: center;
    border-top: 1px solid var(--border);
}
/* 启动按钮 */
.m-launch {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    flex: none;
    width: 100%;
    height: 54px;
    border: none;
    border-radius: var(--radius-lg);
    background: var(--accent-grad);
    color: var(--on-accent);
    font-family: inherit;
    font-size: 17px;
    font-weight: 800;
    letter-spacing: 0.5px;
    cursor: pointer;
    overflow: hidden;
    box-shadow: 0 10px 26px color-mix(in srgb, var(--accent) 36%, transparent);
}
.m-launch svg {
    width: 20px;
    height: 20px;
    flex: none;
}
.m-launch:disabled {
    filter: saturate(0.7);
    cursor: not-allowed;
}
</style>