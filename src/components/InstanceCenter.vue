<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { IPC, type JavaInfo, type WorldImportInfo } from '@shared/types';
import type {
    BackupManifest,
    DiagnosticFinding,
    InstanceOperation,
    InstanceOverview,
    InstanceScreenshot,
    InstanceWorld
} from '@shared/instanceCenter';
import type { PackExportFormat, PackExportFormats } from '@shared/types';
import type { ModChangePlan } from '@shared/modManagement';
import UiGlyph from './UiGlyph.vue';
import InstanceSnapshots from './InstanceSnapshots.vue';
import { instanceCenter } from '../instanceCenter';
import { openVersionSettings } from '../versionSettings';
import { managedImageUrl } from '../managedAssets';
import { store, refreshInstalled, toast, openSettings } from '../store';
import {
    errText,
    setVersionJava,
    exportLaunchLogs,
    selectFile,
    probeWorld,
    importWorld,
    exportPack,
    exportPackFormats
} from '../api';
import SelectMenu from './SelectMenu.vue';
import TabPills from './TabPills.vue';
import EmptyState from './EmptyState.vue';
import ContentSkeleton from './ContentSkeleton.vue';
import AppModal from './AppModal.vue';
const previousFocus = document.activeElement as HTMLElement | null;
const target = structuredClone({ ...instanceCenter.target! });
const tab = ref(instanceCenter.tab),
    busy = ref(false),
    loading = ref(true),
    error = ref(''),
    overview = ref<InstanceOverview>();
const loadedTabs = ref<Record<string, boolean>>({});
const hasCurrentContent = computed(() => !!loadedTabs.value[tab.value]);
let refreshId = 0;
const worlds = ref<InstanceWorld[]>([]),
    backups = ref<BackupManifest[]>([]),
    shots = ref<InstanceScreenshot[]>([]),
    shotTotal = ref(0),
    page = ref(0),
    search = ref(''),
    lightbox = ref(-1);
const findings = ref<DiagnosticFinding[]>([]),
    java = ref<JavaInfo[]>([]),
    javaPath = ref(''),
    planId = ref(''),
    session = ref('');
const form = ref<'' | 'clone' | 'restore' | 'import' | 'disable' | 'dependencies' | 'export'>(''),
    name = ref(''),
    destination = ref(target.folder),
    includeSaves = ref(true),
    includeShots = ref(false),
    restore = ref<BackupManifest>(),
    overwrite = ref(false);
/** 操作确认弹窗标题（原 ic-dialog header 内嵌三元式提取，随 AppModal title 传入） */
const formTitle = computed(
    () =>
        form.value === 'clone'
            ? '复制实例'
            : form.value === 'restore'
              ? '恢复备份'
              : form.value === 'disable'
                ? '确认停用模组'
                : form.value === 'dependencies'
                  ? '安装必要前置'
                  : form.value === 'export'
                    ? '导出整合包'
                    : '导入存档'
);
const dependencies = ref<ModChangePlan>();
const selectedMods = ref<string[]>([]);
const worldInput = ref(''),
    worldInfo = ref<WorldImportInfo>(),
    candidate = ref(''),
    mismatch = ref(false);
/** 五段功能 tab：直接作为 TabPills 的 items（UI_SYSTEM.md §5，形态基线抽自旧 .ic-tabs） */
const sections: Array<{ value: string; label: string }> = [
    { value: 'overview', label: '概览' },
    { value: 'worlds', label: '存档' },
    { value: 'screenshots', label: '截图' },
    { value: 'backups', label: '备份' },
    { value: 'diagnostics', label: '诊断' }
];
const folders = computed(() =>
    (store.settings?.folders || []).map((f) => ({ value: f.path, label: f.name }))
);
const filtered = computed(() =>
    worlds.value.filter((w) => w.name.toLowerCase().includes(search.value.trim().toLowerCase()))
);
const image = computed(() => shots.value[lightbox.value]);
const fullImage = ref('');
watch(image, async (selected) => {
    fullImage.value = '';
    if (!selected) return;
    try {
        const data = await invoke<string>(IPC.centerFile, target, 'preview', selected.id);
        if (image.value?.id === selected.id) fullImage.value = managedImageUrl(data);
    } catch (e) {
        error.value = errText(e);
    }
});
const invoke = <T,>(channel: string, ...args: unknown[]) =>
    window.kamucl.invoke(channel, ...args) as Promise<T>;
const formatDate = (v: string | number | undefined) => (v ? new Date(v).toLocaleString() : '未知');
const size = (bytes: number) =>
    bytes >= 1024 ** 3
        ? (bytes / 1024 ** 3).toFixed(1) + ' GB'
        : (bytes / 1024 ** 2).toFixed(1) + ' MB';
async function refresh(): Promise<boolean> {
    const id = ++refreshId;
    const requestedTab = tab.value;
    loading.value = true;
    error.value = '';
    try {
        const nextOverview = await invoke<InstanceOverview>(IPC.centerOverview, target);
        if (id !== refreshId) return false;
        overview.value = nextOverview;
        if (requestedTab === 'worlds') {
            const nextWorlds = await invoke<InstanceWorld[]>(IPC.centerWorlds, target);
            if (id !== refreshId) return false;
            worlds.value = nextWorlds.map((w) =>
                w.icon ? { ...w, icon: managedImageUrl(w.icon) } : w
            );
        }
        if (requestedTab === 'backups') {
            const nextBackups = await invoke<BackupManifest[]>(IPC.centerBackups, target);
            if (id !== refreshId) return false;
            backups.value = nextBackups;
        }
        if (requestedTab === 'screenshots') {
            const r = await invoke<{ total: number; items: InstanceScreenshot[] }>(
                IPC.centerScreenshots,
                target,
                page.value
            );
            if (id !== refreshId) return false;
            shots.value = r.items.map((s) =>
                s.image ? { ...s, image: managedImageUrl(s.image) } : s
            );
            shotTotal.value = r.total;
        }
        loadedTabs.value[requestedTab] = true;
        return true;
    } catch (e) {
        if (id === refreshId) error.value = errText(e);
        return false;
    } finally {
        if (id === refreshId) loading.value = false;
    }
}
async function chooseTab(value: string) {
    tab.value = value;
    form.value = '';
    await refresh();
}
/** 实例备注编辑 */
const noteEditing = ref(false);
const noteDraft = ref('');
const noteSaving = ref(false);
function startNoteEdit() {
    noteDraft.value = overview.value?.note || '';
    noteEditing.value = true;
}
async function saveNote() {
    if (noteSaving.value) return;
    noteSaving.value = true;
    try {
        await perform(() => invoke(IPC.centerSetNote, target, noteDraft.value));
        noteEditing.value = false;
    } finally {
        noteSaving.value = false;
    }
}

async function perform(action: () => Promise<unknown>) {
    if (busy.value) return;
    busy.value = true;
    error.value = '';
    try {
        await action();
        await refreshInstalled();
        if (!(await refresh())) throw new Error('操作已完成，但实例信息刷新失败，请重试');
        toast('操作完成', 'success');
        form.value = '';
    } catch (e) {
        error.value = errText(e);
    } finally {
        busy.value = false;
    }
}
const op = (operation: Omit<InstanceOperation, 'target'> & { planId?: string }) =>
    invoke(IPC.centerOperation, { ...operation, target });

/** 导出进行中的格式（'' = 空闲）。导出耗时随包体增长，用独立状态避免和 busy 互相阻塞 */
/** 正在提交的导出格式（空串 = 空闲）；只用于按钮防连点与文案 */
const exporting = ref<'' | PackExportFormat>('');
const processing = computed(() => busy.value || exporting.value !== '');
function dismissForm() {
    if (!processing.value) form.value = '';
}
/** 二分会话状态（idle 时 status 为空串） */
const bisect = ref<{
    status: '' | 'testing' | 'found';
    candidates: string[];
    testing: string[];
    excluded: string[];
    round: number;
    culprit: string | null;
    contradiction: string | null;
}>({
    status: '',
    candidates: [],
    testing: [],
    excluded: [],
    round: 0,
    culprit: null,
    contradiction: null
});
const bisectBusy = ref(false);

/** 二分定位：start / report / finish / cancel 四个动作共用一条通道 */
async function bisectAct(action: string, payload: Record<string, unknown> = {}, quiet = false) {
    if (bisectBusy.value) return;
    bisectBusy.value = true;
    error.value = '';
    try {
        const r = await invoke<Record<string, unknown>>(
            'bisect:action',
            action,
            target.id,
            target.folder,
            payload
        );
        if (r && typeof r === 'object' && 'status' in r) {
            bisect.value = {
                status: (r.status as 'testing' | 'found') ?? '',
                candidates: (r.candidates as string[]) ?? [],
                testing: (r.testing as string[]) ?? [],
                excluded: (r.excluded as string[]) ?? [],
                round: (r.round as number) ?? 0,
                culprit: (r.culprit as string | null) ?? null,
                contradiction: (r.contradiction as string | null) ?? null
            };
            if (r.status === 'idle') bisect.value.status = '';
            // 后端统一给了「下一步做什么」，直接用，不在这里重复拼文案
            if (r.next && !quiet) toast(String(r.next), 'info');
        } else {
            // finish / cancel 返回 { ok }
            bisect.value = {
                status: '',
                candidates: [],
                testing: [],
                excluded: [],
                round: 0,
                culprit: null,
                contradiction: null
            };
            if (r?.culprit && !quiet) toast(`已禁用 ${r.culprit}`, 'success');
        }
        await refresh();
    } catch (e) {
        error.value = errText(e);
    } finally {
        bisectBusy.value = false;
    }
}
/**
 * 导出为整合包。
 *
 * 入口收敛为一个按钮：点开先在模态里选格式（+可选范围），再确认。
 * 原来两个并列按钮（Modrinth / CurseForge）把「格式」这件事摊在卡片上，
 * 用户得先理解两种格式的差别才能点——而实际决策点是「给谁用」，不是「要哪个文件格式」。
 *
 * 导出本身是后台任务：确认后立即返回，进度在任务中心，可取消。
 */
const exportFormats = ref<PackExportFormats | null>(null);
const exportFormat = ref<PackExportFormat>('mrpack');
const exportCategories = ref<string[]>([]);
const exportName = ref('');

/** 格式说明：写「谁能导入」而不是格式名，用户按接收方选 */
const EXPORT_FORMAT_INFO: Record<
    PackExportFormat,
    { label: string; hint: string; target: string }
> = {
    mrpack: {
        label: 'Modrinth 整合包',
        hint: '.mrpack',
        target: 'Modrinth、PCL、HMCL、Prism、FCL 都能导入。通用性最好，优先选这个。'
    },
    curseforge: {
        label: 'CurseForge 整合包',
        hint: '.zip',
        target: 'CurseForge App、PCL、HMCL、Prism、FCL 都能导入。CF 上分享用这个。'
    },
    multimc: {
        label: 'Prism / MultiMC 实例包',
        hint: '.zip',
        target: 'Prism Launcher 与 MultiMC 专用（HMCL 也认）。别的启动器不认这个格式。'
    },
    mcbbs: {
        label: 'MCBBS 整合包',
        hint: '.zip',
        target: 'HMCL、PCL、FCL 可导入。国内老平台常用；同时附带 CurseForge 清单兜底。'
    },
    local: {
        label: '纯本地包（零联网）',
        hint: '.mrpack',
        target: '所有文件直接打进包内，对方导入时完全不需要联网下载。包更大，但最不容易缺文件。'
    }
};

/** 打开导出面板：拉格式与可勾选范围 */
async function openExport() {
    exportName.value = target.id;
    exportFormat.value = 'mrpack';
    if (!exportFormats.value) {
        try {
            const f = await exportPackFormats();
            exportFormats.value = f;
            exportCategories.value = [...f.defaultCategories];
        } catch (e) {
            error.value = `无法读取导出选项：${errText(e)}`;
            return;
        }
    } else {
        exportCategories.value = [...exportFormats.value.defaultCategories];
    }
    form.value = 'export';
}

/** 纯本地包不需要选范围（反正全打进去），也不该联网查身份 */
const exportNeedsScan = computed(() => exportFormat.value !== 'local');

function toggleExportCategory(id: string) {
    const i = exportCategories.value.indexOf(id);
    if (i >= 0) exportCategories.value.splice(i, 1);
    else exportCategories.value.push(id);
}

/** 确认导出：后台任务，立即返回；进度进任务中心 */
async function confirmExport() {
    if (exporting.value) return;
    const fmt = exportFormat.value;
    exporting.value = fmt;
    error.value = '';
    try {
        await exportPack(target.id, target.folder, {
            format: fmt,
            name: exportName.value.trim() || target.id,
            version: '1.0.0',
            categories: exportNeedsScan.value ? exportCategories.value : undefined
        });
        form.value = '';
        toast('已开始导出，进度可在任务中心查看', 'success');
    } catch (e) {
        error.value = `导出失败：${errText(e)}`;
    } finally {
        exporting.value = '';
    }
}
function navigate(view: 'mods' | 'packs' | 'shaders' | 'game') {
    if (processing.value) return;
    instanceCenter.target = null;
    store.currentView = view;
}
/** 跳到世界地图页并预选该存档（地图页挂载时消费 worldMapRequest） */
function openWorldMap(worldId: string) {
    if (processing.value) return;
    store.worldMapRequest = { instanceId: target.id, world: worldId };
    store.currentView = 'worldmap';
}
function close() {
    if (processing.value) return;
    instanceCenter.target = null;
}
function key(e: KeyboardEvent) {
    if (document.querySelector('.select-menu-float')) return;
    if (e.key === 'Tab') {
        const root =
            document.querySelector('.ic-lightbox') ||
            // 操作确认弹窗已收编 AppModal（Teleport 到 body，面板是全局 .modal）
            document.querySelector('.modal') ||
            document.querySelector('.ic');
        const elements = [
            ...(root?.querySelectorAll<HTMLElement>(
                'button:not(:disabled),input:not(:disabled),[tabindex="0"]'
            ) || [])
        ].filter((n) => n.getClientRects().length);
        if (elements.length) {
            const index = elements.indexOf(document.activeElement as HTMLElement);
            if (
                (e.shiftKey && index <= 0) ||
                (!e.shiftKey && (index === elements.length - 1 || index === -1))
            ) {
                e.preventDefault();
                elements[e.shiftKey ? elements.length - 1 : 0].focus();
            }
        }
    }
    if (e.key === 'Escape') {
        e.stopImmediatePropagation();
        if (processing.value) return;
        if (lightbox.value >= 0) lightbox.value = -1;
        else if (form.value) dismissForm();
        else close();
    }
    if (lightbox.value >= 0 && e.key === 'ArrowRight')
        lightbox.value = Math.min(shots.value.length - 1, lightbox.value + 1);
    if (lightbox.value >= 0 && e.key === 'ArrowLeft')
        lightbox.value = Math.max(0, lightbox.value - 1);
}
async function diagnose() {
    const wasBusy = busy.value;
    busy.value = true;
    error.value = '';
    try {
        const r = await invoke<{
            id: string;
            findings: DiagnosticFinding[];
            java: JavaInfo[];
            session?: string;
        }>(IPC.centerDiagnose, target);
        findings.value = r.findings;
        java.value = r.java;
        javaPath.value = r.java[0]?.path || '';
        planId.value = r.id;
        session.value = r.session || '';
    } catch (e) {
        error.value = errText(e);
    } finally {
        busy.value = wasBusy;
    }
}
function openRestore(b: BackupManifest) {
    restore.value = b;
    name.value = (b.metadata?.type === 'world' ? String(b.metadata.world) : target.id) + '-恢复';
    overwrite.value = false;
    form.value = 'restore';
}
async function prepareImport() {
    try {
        const f = await selectFile();
        if (!f) return;
        const info = await probeWorld(f);
        if (!info?.candidates.length) throw new Error('未发现有效存档');
        worldInput.value = f;
        worldInfo.value = info;
        candidate.value = info.candidates[0].id;
        name.value = info.candidates[0].worldName;
        form.value = 'import';
    } catch (e) {
        error.value = errText(e);
    }
}
async function disableSelected() {
    const results = await invoke<Array<{ ok: boolean; fileName: string; error?: string }>>(
        'mods:setEnabled',
        target.id,
        target.folder,
        [...selectedMods.value],
        false
    );
    selectedMods.value = results.filter((r) => !r.ok).map((r) => r.fileName);
    if (selectedMods.value.length)
        throw new Error(
            results
                .filter((r) => !r.ok)
                .map((r) => r.fileName + '：' + r.error)
                .join('\n')
        );
    await diagnose();
}
async function checkDependencies(fileName: string) {
    busy.value = true;
    error.value = '';
    try {
        dependencies.value = await invoke('center:dependencyPlan', target, fileName);
        form.value = 'dependencies';
    } catch (e) {
        error.value = errText(e);
    } finally {
        busy.value = false;
    }
}
onMounted(async () => {
    document.addEventListener('keydown', key, true);
    await refresh();
    document.querySelector<HTMLElement>('[aria-label="关闭实例管理"]')?.focus();
    if (tab.value === 'diagnostics') {
        await diagnose();
        // 续做上次没做完的二分（会话在实例目录里，重启启动器也不丢）；静默读，不弹提示
        void bisectAct('status', {}, true);
    }
});
onUnmounted(() => {
    document.removeEventListener('keydown', key, true);
    previousFocus?.focus();
});
</script>
<template>
    <Teleport to="body">
        <div class="ic-mask" @pointerdown.self="close">
            <section
                class="ic"
                role="dialog"
                aria-modal="true"
                aria-labelledby="ic-title"
                data-ui="instance-center:page"
            >
                <header class="ic-header">
                    <div>
                        <small>实例管理中心</small>
                        <h2 id="ic-title">{{ overview?.name || target.id }}</h2>
                        <p>
                            {{ overview?.mcVersion }}
                            <span v-if="overview?.loader">· {{ overview.loader }}</span> ·
                            {{ overview?.shared ? '共享游戏目录' : '独立游戏目录' }}
                        </p>
                    </div>
                    <button
                        class="btn btn-ghost"
                        aria-label="关闭实例管理"
                        :disabled="processing"
                        @click="close"
                    >
                        <UiGlyph name="close" />
                    </button>
                </header>
                <!-- 五段 tab 收编共享 TabPills（UI_SYSTEM.md §5）：形态基线本就抽自这里的药丸，删除手写实现 -->
                <TabPills
                    class="ic-tabs"
                    :items="sections"
                    :model-value="tab"
                    aria-label="实例功能"
                    @update:model-value="chooseTab"
                />
                <div :key="tab" class="ic-content">
                    <p v-if="error" class="ic-error" role="alert">
                        {{ error }}
                        <button class="btn btn-sm" :disabled="busy" @click="refresh">
                            重新加载
                        </button>
                    </p>
                    <p v-if="overview?.running" class="ic-hint">
                        此目录的游戏正在运行。请退出游戏后再复制、备份或恢复。
                    </p>
                    <!-- 概览首屏骨架复用真实摘要、2×2 导航与操作卡的容器结构，避免加载后布局跳动 -->
                    <div
                        v-if="tab === 'overview' && loading && !hasCurrentContent"
                        class="ic-overview-skeleton"
                        role="status"
                        aria-busy="true"
                    >
                        <span class="ic-skeleton-label">正在读取实例概览…</span>
                        <div class="ic-summary" aria-hidden="true">
                            <div class="ic-skeleton-summary">
                                <i class="ic-skeleton-block is-title"></i>
                                <i class="ic-skeleton-block is-line"></i>
                                <i class="ic-skeleton-block is-note"></i>
                            </div>
                            <i class="ic-skeleton-block is-button"></i>
                        </div>
                        <div class="ic-grid" aria-hidden="true">
                            <div
                                v-for="item in 4"
                                :key="item"
                                class="ic-card ic-skeleton-nav"
                            >
                                <i class="ic-skeleton-block is-line"></i>
                                <i class="ic-skeleton-block is-short"></i>
                            </div>
                        </div>
                        <div
                            v-for="item in 2"
                            :key="item"
                            class="ic-card ic-skeleton-action"
                            aria-hidden="true"
                        >
                            <i class="ic-skeleton-block is-line"></i>
                            <i class="ic-skeleton-block is-line"></i>
                            <i class="ic-skeleton-block is-short"></i>
                            <i class="ic-skeleton-block is-button"></i>
                        </div>
                    </div>
                    <ContentSkeleton
                        v-else-if="loading && !hasCurrentContent"
                        label="正在读取实例…"
                        :rows="tab === 'screenshots' ? 6 : 5"
                        :variant="tab === 'screenshots' ? 'grid' : 'rows'"
                    />
                    <EmptyState
                        v-else-if="error && !hasCurrentContent"
                        icon="cube"
                        title="实例信息读取失败"
                        description="请检查实例目录是否可用，然后重新加载。"
                    />
                    <template v-else-if="tab === 'overview'">
                        <div class="ic-summary" data-ui="instance-center:overview">
                            <div>
                                <h3>你的游戏，独立管理</h3>
                                <p class="ic-path">{{ overview?.directory }}</p>
                                <p
                                    v-if="!noteEditing"
                                    class="ic-note"
                                    :title="overview?.note ? '点击编辑备注' : '点击添加备注'"
                                    @click="startNoteEdit"
                                >
                                    <template v-if="overview?.note">{{ overview.note }}</template>
                                    <template v-else>
                                        <em>点击添加备注（给这个实例写点什么…）</em>
                                    </template>
                                </p>
                                <div v-else class="ic-note-edit">
                                    <textarea
                                        v-model="noteDraft"
                                        rows="2"
                                        maxlength="500"
                                        placeholder="给这个实例写点什么（≤500 字，仅自己可见）"
                                    ></textarea>
                                    <button
                                        class="btn btn-ghost"
                                        :disabled="noteSaving"
                                        @click="noteEditing = false"
                                    >
                                        取消</button
                                    ><button
                                        class="btn btn-gold"
                                        :disabled="noteSaving"
                                        @click="saveNote"
                                    >
                                        {{ noteSaving ? '保存中…' : '保存备注' }}
                                    </button>
                                </div>
                            </div>
                            <button
                                class="btn btn-ghost"
                                @click="
                                    perform(() => invoke(IPC.centerFile, target, 'directory', ''))
                                "
                            >
                                打开目录
                            </button>
                        </div>
                        <div class="ic-grid">
                            <button class="ic-card" @click="navigate('mods')">
                                <strong>模组管理 →</strong><span>版本、启停与兼容性</span></button
                            ><button class="ic-card" @click="navigate('packs')">
                                <strong>资源包 →</strong><span>管理材质与界面资源</span></button
                            ><button class="ic-card" @click="navigate('shaders')">
                                <strong>光影包 →</strong><span>管理游戏光影</span></button
                            ><button class="ic-card" @click="openVersionSettings(target)">
                                <strong>版本设置 →</strong><span>内存、Java、窗口、隔离、高级参数与导出</span>
                            </button>
                        </div>
                        <div class="ic-card">
                            <h3>复制一个独立实例</h3>
                            <p>
                                保留模组、配置与锁定状态，原实例保持完整。可在副本里尝试新的模组组合。
                            </p>
                            <button
                                class="btn btn-gold"
                                :disabled="busy || overview?.running"
                                @click="
                                    name = target.id + '-副本';
                                    form = 'clone';
                                "
                            >
                                复制实例
                            </button>
                        </div>
                        <!-- 导出为整合包：一个入口，格式在弹层里选（与「复制实例」同属整实例操作） -->
                        <div class="ic-card">
                            <h3>导出为整合包</h3>
                            <p>
                                打包成别人启动器能导入的格式。社区认得的模组写进清单（对方自动重下），
                                认不得的随包附带，不会缺文件。
                            </p>
                            <button
                                class="btn btn-gold"
                                data-ui="instance-center:export"
                                :disabled="busy || overview?.running || exporting !== ''"
                                @click="openExport"
                            >
                                {{ exporting ? '已开始导出…' : '导出整合包' }}
                            </button>
                        </div>
                    </template>
                    <template v-else-if="tab === 'worlds'">
                        <div class="ic-tools">
                            <input
                                v-model="search"
                                class="input"
                                placeholder="搜索存档名称"
                                aria-label="搜索存档"
                            /><button
                                class="btn btn-gold"
                                :disabled="busy || overview?.running"
                                @click="prepareImport"
                            >
                                导入存档
                            </button>
                        </div>
                        <div v-for="w in filtered" :key="w.id" class="ic-row">
                            <img v-if="w.icon" :src="w.icon" alt="" />
                            <!-- 文本符号 ▧ 换 UiGlyph（图标纪律：真实矢量优先） -->
                            <div v-else class="ic-world-icon"><UiGlyph name="image" :size="26" /></div>
                            <div class="ic-grow">
                                <strong>{{ w.name }}</strong
                                ><small
                                    >{{ w.version || '版本未知' }} · {{ w.mode || '模式未知' }} ·
                                    {{ formatDate(w.lastPlayed) }}</small
                                >
                                <p v-if="w.error" class="ic-error">{{ w.error }}</p>
                            </div>
                            <div class="ic-actions">
                                <button
                                    class="btn btn-sm"
                                    data-ui="instance-center:world-map"
                                    :disabled="!!w.error"
                                    title="在世界地图页查看该存档的实际地形"
                                    @click="openWorldMap(w.id)"
                                >
                                    地图</button
                                ><button
                                    class="btn btn-sm"
                                    @click="
                                        perform(() => invoke(IPC.centerFile, target, 'world', w.id))
                                    "
                                >
                                    打开</button
                                ><button
                                    class="btn btn-sm"
                                    :disabled="busy || overview?.running"
                                    @click="perform(() => op({ kind: 'worldExport', world: w.id }))"
                                >
                                    导出 ZIP</button
                                ><button
                                    class="btn btn-sm"
                                    :disabled="busy || overview?.running"
                                    @click="perform(() => op({ kind: 'backup', world: w.id }))"
                                >
                                    备份
                                </button>
                            </div>
                        </div>
                        <!-- 空态收编 EmptyState（UX「空状态指引」）：搜索无结果与零存档分别给出对应出口 -->
                        <EmptyState
                            v-if="!filtered.length"
                            icon="cube"
                            :title="search.trim() ? '没有匹配的存档' : '还没有存档'"
                            :description="
                                search.trim()
                                    ? '换个搜索关键词，或清空搜索查看全部'
                                    : '导入现有存档，或进入游戏创建新世界后刷新查看。'
                            "
                        >
                            <template v-if="search.trim()" #action>
                                <button class="btn btn-ghost" @click="search = ''">
                                    清空搜索
                                </button>
                            </template>
                            <template v-else #action>
                                <button
                                    class="btn btn-gold"
                                    :disabled="busy || overview?.running"
                                    @click="prepareImport"
                                >
                                    导入存档
                                </button>
                            </template>
                        </EmptyState>
                        <button class="btn btn-ghost" @click="chooseTab('backups')">
                            查看备份与恢复 →
                        </button>
                    </template>
                    <template v-else-if="tab === 'screenshots'">
                        <div class="ic-shots">
                            <button
                                v-for="(s, i) in shots"
                                :key="s.id"
                                class="ic-shot"
                                @click="lightbox = i"
                            >
                                <img :src="s.image" loading="lazy" alt="游戏截图" /><span>{{
                                    s.id
                                }}</span>
                            </button>
                        </div>
                        <EmptyState
                            v-if="!shots.length"
                            icon="image"
                            title="还没有截图"
                            description="游戏中按截图键拍摄后，会显示在这里"
                        />
                        <div class="ic-tools">
                            <button
                                class="btn btn-sm"
                                :disabled="page === 0 || loading"
                                @click="
                                    page--;
                                    refresh();
                                "
                            >
                                上一页</button
                            ><span
                                >{{ page + 1 }} / {{ Math.max(1, Math.ceil(shotTotal / 24)) }}</span
                            ><button
                                class="btn btn-sm"
                                :disabled="(page + 1) * 24 >= shotTotal || loading"
                                @click="
                                    page++;
                                    refresh();
                                "
                            >
                                下一页
                            </button>
                        </div>
                    </template>
                    <template v-else-if="tab === 'backups'">
                        <div class="ic-summary">
                            <div>
                                <h3>备份与改动保护</h3>
                                <p>
                                    自动保留最近 5 次改动保护；手动备份长期保留。实例备份不包含 Java
                                    与可重新下载的公共运行文件。
                                </p>
                            </div>
                            <button
                                class="btn btn-gold"
                                :disabled="busy || overview?.running"
                                @click="perform(() => op({ kind: 'backup' }))"
                            >
                                备份实例
                            </button>
                        </div>
                        <div v-for="b in backups" :key="b.id" class="ic-row">
                            <div class="ic-grow">
                                <strong>{{ b.title }}</strong
                                ><small
                                    >{{ formatDate(b.createdAt) }} ·
                                    {{ b.automatic ? '自动保护' : '手动备份' }} ·
                                    {{ b.files.length }} 个文件 ·
                                    {{ size(b.files.reduce((n, f) => n + f.size, 0)) }}</small
                                >
                            </div>
                            <button
                                class="btn btn-sm"
                                :disabled="busy || overview?.running"
                                @click="openRestore(b)"
                            >
                                恢复…
                            </button>
                        </div>
                        <EmptyState
                            v-if="!backups.length"
                            icon="clock"
                            title="还没有备份"
                            description="用上方「备份实例」创建第一份备份，保护游戏进度"
                        />
                        <!--
                            快照与上面的整实例备份是两件事，同一标签页分区共存：
                            备份 = 整个实例（含存档/配置），全量、偏慢；
                            快照 = 只管模组/资源包/光影，轻量、专治「模组把游戏搞崩了」。
                        -->
                        <InstanceSnapshots
                            :folder="target.folder"
                            :version-id="target.id"
                            :instance-name="overview?.name || target.id"
                        />
                    </template>
                    <template v-else-if="tab === 'diagnostics'">
                        <div class="ic-summary">
                            <div>
                                <h3>检查运行环境</h3>
                                <p>
                                    本地分析 Java、运行文件和本实例会话日志。{{
                                        session ? '日志会话：' + formatDate(session) : ''
                                    }}
                                </p>
                            </div>
                            <button class="btn btn-gold" :disabled="busy" @click="diagnose">
                                {{ busy ? '正在处理…' : '开始检查' }}
                            </button>
                        </div>
                        <!-- 二分定位：不知道是哪个 mod 崩时，用「禁一半看还崩不崩」快速收敛 -->
                        <div class="ic-card" data-ui="instance-center:bisect">
                            <h3>二分定位肇事模组</h3>
                            <p v-if="!bisect.status">
                                装了多个模组又不知道是哪个导致崩溃时，用它把范围砍半：每轮禁用一半，
                                启动一次告诉我结果，几轮就能锁定到具体那个。所有改动都是 .jar ↔
                                .jar.disabled 改名，随时可以整体取消并完整复原。
                            </p>
                            <p v-else>
                                第 {{ bisect.round }} 轮 · 剩
                                {{ bisect.candidates.length }} 个候选<template
                                    v-if="bisect.excluded.length"
                                    >，已排除 {{ bisect.excluded.length }} 个</template
                                >
                            </p>
                            <p v-if="bisect.status === 'testing'" class="ic-bisect-next">
                                已禁用 {{ bisect.testing.length }} 个：{{
                                    bisect.testing.slice(0, 4).join('、')
                                }}<template v-if="bisect.testing.length > 4">…</template><br />
                                现在启动游戏：进得去主界面就点「起来了」，仍然崩溃就点「还是崩」。
                            </p>
                            <p v-if="bisect.culprit" class="ic-bisect-found">
                                定位到 {{ bisect.culprit }}
                            </p>
                            <p v-if="bisect.contradiction" class="ic-bisect-warn">
                                {{ bisect.contradiction }}
                            </p>
                            <div class="ic-actions">
                                <template v-if="!bisect.status">
                                    <button
                                        class="btn btn-ghost"
                                        :disabled="busy || bisectBusy || overview?.running"
                                        @click="bisectAct('start')"
                                    >
                                        {{ bisectBusy ? '准备中…' : '开始二分定位' }}
                                    </button>
                                </template>
                                <template v-else-if="bisect.status === 'testing'">
                                    <button
                                        class="btn btn-gold"
                                        :disabled="bisectBusy"
                                        @click="bisectAct('report', { gameStarted: true })"
                                    >
                                        起来了
                                    </button>
                                    <button
                                        class="btn btn-ghost"
                                        :disabled="bisectBusy"
                                        @click="bisectAct('report', { gameStarted: false })"
                                    >
                                        还是崩
                                    </button>
                                    <button
                                        class="btn btn-ghost"
                                        :disabled="bisectBusy"
                                        @click="bisectAct('cancel')"
                                    >
                                        取消并复原
                                    </button>
                                </template>
                                <template v-else>
                                    <button
                                        v-if="bisect.culprit"
                                        class="btn btn-gold"
                                        :disabled="bisectBusy"
                                        @click="bisectAct('finish', { disableCulprit: true })"
                                    >
                                        结束并禁用它
                                    </button>
                                    <button
                                        class="btn btn-ghost"
                                        :disabled="bisectBusy"
                                        @click="bisectAct('finish', { disableCulprit: false })"
                                    >
                                        结束（全部保留）
                                    </button>
                                </template>
                            </div>
                        </div>
                        <div v-for="(f, i) in findings" :key="f.rule + i" class="ic-card">
                            <div class="ic-tools">
                                <strong>{{ f.title }}</strong
                                ><span class="ic-badge">{{
                                    f.confidence === 'certain'
                                        ? '已确认'
                                        : f.confidence === 'possible'
                                          ? '可能原因'
                                          : '证据不足'
                                }}</span>
                            </div>
                            <div v-for="mod in f.mods" :key="mod.fileName" class="ic-row">
                                <input
                                    v-if="
                                        ['duplicate', 'mod-version'].includes(f.rule) &&
                                        !mod.fileName.endsWith('.disabled')
                                    "
                                    v-model="selectedMods"
                                    :value="mod.fileName"
                                    type="checkbox"
                                    :aria-label="'选择停用 ' + mod.fileName"
                                /><img v-if="mod.icon" :src="mod.icon" alt="" />
                                <div class="ic-grow">
                                    <strong>{{ mod.fileName }}</strong
                                    ><small>{{ mod.name }}</small>
                                </div>
                                <button
                                    v-if="f.rule === 'dependency'"
                                    class="btn btn-sm"
                                    :disabled="busy || overview?.running"
                                    @click="checkDependencies(mod.fileName)"
                                >
                                    核对必要前置
                                </button>
                            </div>
                            <pre>{{ f.evidence }}</pre>
                            <p>{{ f.advice }}</p>
                            <div class="ic-actions">
                                <button
                                    v-if="f.action === 'files'"
                                    class="btn btn-sm"
                                    :disabled="busy || overview?.running"
                                    @click="perform(() => op({ kind: 'repair', planId }))"
                                >
                                    校验并修复运行文件
                                </button>
                                <button
                                    v-if="f.action === 'mods'"
                                    class="btn btn-sm"
                                    @click="navigate('mods')"
                                >
                                    打开模组管理
                                </button>
                                <template v-if="f.rule === 'graphics'"
                                    ><button
                                        v-for="driver in [
                                            [
                                                'NVIDIA',
                                                'https://www.nvidia.com/Download/index.aspx'
                                            ],
                                            ['AMD', 'https://www.amd.com/en/support'],
                                            [
                                                'Intel',
                                                'https://www.intel.com/content/www/us/en/download-center/home.html'
                                            ]
                                        ]"
                                        :key="driver[0]"
                                        class="btn btn-sm"
                                        @click="invoke('app:openExternal', driver[1])"
                                    >
                                        {{ driver[0] }} 官方驱动
                                    </button></template
                                >
                            </div>
                        </div>
                        <button
                            v-if="selectedMods.length"
                            class="btn btn-gold"
                            :disabled="busy || overview?.running"
                            @click="form = 'disable'"
                        >
                            停用选中的 {{ selectedMods.length }} 个模组…
                        </button>
                        <div v-if="findings.some((f) => f.action === 'java')" class="ic-card">
                            <h3>选择适配 Java</h3>
                            <SelectMenu
                                v-model="javaPath"
                                :options="
                                    java.map((j) => ({
                                        value: j.path,
                                        label: 'Java ' + j.major + ' · ' + j.path
                                    }))
                                "
                                placeholder="尚未发现兼容运行时"
                            />
                            <div class="ic-actions">
                                <button
                                    class="btn btn-gold"
                                    :disabled="busy || !javaPath || overview?.running"
                                    @click="
                                        perform(() =>
                                            setVersionJava(
                                                target.id,
                                                javaPath,
                                                false,
                                                target.folder
                                            )
                                        )
                                    "
                                >
                                    为此实例应用</button
                                ><button
                                    class="btn btn-ghost"
                                    @click="
                                        close();
                                        openSettings('java');
                                    "
                                >
                                    管理 Java
                                </button>
                            </div>
                        </div>
                        <button
                            class="btn btn-ghost"
                            :disabled="busy"
                            @click="perform(() => exportLaunchLogs(target.id, target.folder))"
                        >
                            导出脱敏诊断日志
                        </button>
                    </template>
                    <p v-if="busy" class="ic-hint" role="status">
                        任务正在执行，完成后即可关闭本页面。进度及取消入口位于任务中心。
                    </p>
                </div>
                <!-- 操作确认弹窗收编 AppModal（UI_SYSTEM.md §5 弹层基类）：焦点陷阱/aria 由 modalFocus.ts 托管；
                     业务内容与分区原样保留（.ic-dialog-body）；点遮罩不关闭（dismissable=false，防误触丢输入），
                     ESC 仍由本组件 key() 抢先处理（form → lightbox → close 的既有次序）。 -->
                <AppModal
                    :open="!!form"
                    :title="formTitle"
                    size="md"
                    :dismissable="false"
                    :busy="processing"
                    @close="dismissForm"
                >
                    <div class="ic-dialog-body">
                        <template v-if="form === 'disable'"
                            ><p>
                                仅停用你勾选的文件。先创建自动保护记录，可在“备份”中恢复。请结合日志核对需要保留的版本。
                            </p>
                            <pre>{{ selectedMods.join('\n') }}</pre>
                        </template>
                        <template v-else-if="form === 'dependencies'"
                            ><p>{{ dependencies?.changelog }}</p>
                            <div v-for="f in dependencies?.files" :key="f.fileName" class="ic-row">
                                <strong>{{ f.fileName }}</strong
                                ><small>{{ f.version }}</small>
                            </div></template
                        >
                        <label
                            v-else-if="
                                form !== 'export' &&
                                (!overwrite || restore?.metadata?.type === 'world')
                            "
                            >名称<input v-model="name" class="input" maxlength="120"
                        /></label>
                        <template
                            v-if="
                                form === 'clone' ||
                                (form === 'restore' &&
                                    restore?.metadata?.type !== 'world' &&
                                    !overwrite)
                            "
                            ><label
                                >目标游戏文件夹<SelectMenu
                                    v-model="destination"
                                    :options="folders" /></label
                        ></template>
                        <template v-if="form === 'clone'"
                            ><label class="ic-check"
                                ><input v-model="includeSaves" type="checkbox" />包含存档</label
                            ><label class="ic-check"
                                ><input v-model="includeShots" type="checkbox" />包含截图</label
                            >
                            <p v-if="overview?.shared" class="ic-hint">
                                当前为共享目录，以下范围会复制到新隔离实例。
                            </p>
                            <details>
                                <summary>查看复制范围</summary>
                                <p>{{ overview?.roots.join('、') }}</p>
                            </details></template
                        >
                        <template v-if="form === 'restore'"
                            ><p>
                                校验备份后恢复为新的{{
                                    restore?.metadata?.type === 'world' ? '存档' : '隔离实例'
                                }}。恢复自动保护记录时，会复制当前实例并还原受影响文件。
                            </p>
                            <label
                                v-if="restore?.metadata?.type === 'world' || !overview?.shared"
                                class="ic-check"
                                ><input v-model="overwrite" type="checkbox" />覆盖{{
                                    restore?.metadata?.type === 'world' ? '同名存档' : '当前实例'
                                }}（先备份现有内容）</label
                            ></template
                        >
                        <template v-if="form === 'export'">
                            <p class="ic-hint">
                                先选格式——判断标准是「对方用什么启动器」，不是文件后缀。
                                可选勾选把哪些内容打进包。
                            </p>
                            <div class="ic-export-formats">
                                <button
                                    v-for="f in exportFormats?.formats || []"
                                    :key="f.id"
                                    type="button"
                                    class="ic-export-format"
                                    :class="{ active: exportFormat === f.id }"
                                    :data-ui="`instance-center:export-format-${f.id}`"
                                    @click="exportFormat = f.id"
                                >
                                    <span class="ief-radio"></span>
                                    <span class="ief-body">
                                        <span class="ief-head">
                                            <strong>{{ EXPORT_FORMAT_INFO[f.id].label }}</strong>
                                            <code>{{ EXPORT_FORMAT_INFO[f.id].hint }}</code>
                                        </span>
                                        <small>{{ EXPORT_FORMAT_INFO[f.id].target }}</small>
                                    </span>
                                </button>
                            </div>
                            <label class="ic-export-name"
                                >整合包名称<input
                                    v-model="exportName"
                                    class="input"
                                    maxlength="100"
                                    placeholder="对方看到的包名"
                            /></label>
                            <!-- 纯本地包不查社区身份、也不按目录筛，全部原样打包 -->
                            <template v-if="exportNeedsScan && exportFormats">
                                <p class="ic-export-sub">打包内容</p>
                                <div class="ic-export-cats">
                                    <label
                                        v-for="c in exportFormats.categories"
                                        :key="c.id"
                                        class="ic-check"
                                    >
                                        <input
                                            type="checkbox"
                                            :checked="exportCategories.includes(c.id)"
                                            @change="toggleExportCategory(c.id)"
                                        />
                                        {{ c.label }}
                                    </label>
                                </div>
                            </template>
                            <p v-else class="ic-hint">
                                纯本地包会把实例全部内容直接打进包里，对方导入时不需要联网。
                            </p>
                            <p v-if="error" class="ic-error">{{ error }}</p>
                        </template>
                        <template v-if="form === 'import'"
                            ><SelectMenu
                                v-model="candidate"
                                :options="
                                    (worldInfo?.candidates || []).map((c) => ({
                                        value: c.id,
                                        label:
                                            c.worldName + ' · ' + (c.minecraftVersion || '版本未知')
                                    }))
                                "
                            /><label class="ic-check"
                                ><input
                                    v-model="mismatch"
                                    type="checkbox"
                                />确认允许版本不匹配（建议先备份）</label
                            ></template
                        >
                        <p v-if="error" class="ic-error">{{ error }}</p>
                    </div>
                    <template #actions>
                        <button class="btn btn-ghost" :disabled="processing" @click="dismissForm"
                            >取消</button
                        ><button
                            class="btn btn-gold"
                            :disabled="
                                busy ||
                                (form === 'disable'
                                    ? !selectedMods.length
                                    : form === 'dependencies'
                                      ? !dependencies
                                      : form === 'export'
                                        ? exporting !== ''
                                        : !name.trim())
                            "
                            @click="
                                form === 'export'
                                    ? confirmExport()
                                    : perform(() =>
                                          form === 'dependencies'
                                              ? invoke('center:dependencyApply', dependencies?.id, true)
                                              : form === 'disable'
                                                ? disableSelected()
                                                : form === 'clone'
                                                  ? op({
                                                        kind: 'clone',
                                                        name,
                                                        destinationFolder: destination,
                                                        saves: includeSaves,
                                                        screenshots: includeShots
                                                    })
                                                  : form === 'restore'
                                                    ? op({
                                                          kind: 'restore',
                                                          name,
                                                          destinationFolder: destination,
                                                          backupId: restore?.id,
                                                          overwrite
                                                      })
                                                    : importWorld(worldInput, {
                                                          candidateId: candidate,
                                                          worldName: name,
                                                          targetFolder: target.folder,
                                                          targetVersionId: target.id,
                                                          allowVersionMismatch: mismatch
                                                      })
                                      )
                            "
                        >
                            {{
                                form === 'export'
                                    ? exporting
                                        ? '正在启动导出…'
                                        : '开始导出'
                                    : busy
                                      ? '正在处理…'
                                      : '确认执行'
                            }}
                        </button>
                    </template>
                </AppModal>
            </section>
        </div>
        <div v-if="image" class="ic-lightbox" role="dialog" aria-label="查看截图">
            <header>
                <strong>{{ image.id }}</strong
                ><button class="btn" :disabled="processing" @click="lightbox = -1">关闭</button>
            </header>
            <img :src="fullImage || image.image" alt="游戏截图大图" />
            <footer>
                <button class="btn" :disabled="lightbox === 0" @click="lightbox--">上一张</button
                ><button
                    class="btn"
                    @click="
                        perform(() => invoke(IPC.centerFile, target, 'screenshot', image.id, true))
                    "
                >
                    另存为</button
                ><button
                    class="btn"
                    @click="perform(() => invoke(IPC.centerFile, target, 'screenshot', image.id))"
                >
                    打开所在位置</button
                ><button class="btn" :disabled="lightbox === shots.length - 1" @click="lightbox++">
                    下一张
                </button>
            </footer>
        </div>
    </Teleport>
</template>
<style scoped>
.ic-mask {
    position: fixed;
    inset: 0;
        z-index: var(--z-modal);
    background: #0009;
    -webkit-backdrop-filter: blur(8px);
    backdrop-filter: blur(8px);
    padding: 28px;
    display: grid;
    place-items: center;
}
.ic {
    position: relative;
    display: flex;
    flex-direction: column;
    width: min(1120px, 100%);
    height: min(860px, 100%);
    background: var(--card-solid, #192225);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 24px;
    box-shadow: var(--shadow-lg);
    overflow: hidden;
}
.ic-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    padding: 26px 30px 18px;
    gap: 24px;
}
.ic-header h2 {
    margin: 6px 0;
    font-size: 26px;
    overflow-wrap: anywhere;
}
.ic-header p,
.ic-header small {
    color: var(--text-dim);
    margin: 0;
}
.ic-tabs {
    /* 五段 tab 已收编共享 TabPills（UI_SYSTEM.md §5）：这里只保留容器槽位样式（药丸形态由 TabPills 提供） */
    padding: 0 30px 16px;
    border-bottom: 1px solid var(--border);
    overflow: auto;
    flex-shrink: 0;
}
.ic-content {
    padding: 24px 30px;
    overflow: auto;
    min-height: 0;
    overscroll-behavior: contain;
}
.ic-summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    margin-bottom: 24px;
}
.ic-summary h3 {
    margin: 0 0 10px;
}
.ic p {
    line-height: 1.65;
    color: var(--text-dim);
}
.ic-path {
    overflow-wrap: anywhere;
    font-size: 12px;
}
.ic-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    margin-bottom: 22px;
}
.ic-card {
    display: block;
    min-width: 0;
    text-align: left;
    padding: 20px;
    border: 1px solid var(--border);
    border-radius: 16px;
    color: var(--text);
    background: var(--card);
    margin-bottom: 14px;
    font: inherit;
}
/* 导出整合包：两个并列按钮等宽等距（相邻元素等长，避免一长一短） */
/* 导出格式选择：每项自带卡片底，选中的换强调色（成套状态表达，不只靠一条线） */
.ic-export-formats {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-top: var(--space-3);
}
.ic-export-format {
    display: flex;
    gap: var(--space-3);
    align-items: flex-start;
    padding: var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text);
    background: var(--card-2);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    transition:
        border-color var(--motion-fast) var(--ease-out),
        background var(--motion-fast) var(--ease-out);
}
.ic-export-format:hover {
    border-color: var(--text-dim);
}
.ic-export-format.active {
    border-color: var(--accent);
    background: var(--accent-soft);
}
.ief-radio {
    flex-shrink: 0;
    width: 14px;
    height: 14px;
    margin-top: 3px;
    border: 2px solid var(--text-dim);
    border-radius: 50%;
    transition: border-color var(--motion-fast) var(--ease-out);
}
.ic-export-format.active .ief-radio {
    border-color: var(--accent);
    box-shadow:
        inset 0 0 0 3px var(--card),
        inset 0 0 0 8px var(--accent);
}
.ief-body {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
}
.ief-head {
    display: flex;
    gap: var(--space-2);
    align-items: baseline;
}
.ief-head strong {
    font-size: var(--text-sm);
    font-weight: 600;
}
.ief-head code {
    color: var(--text-dim);
    font-size: var(--text-xs);
}
.ief-body small {
    color: var(--text-dim);
    font-size: var(--text-xs);
    line-height: 1.5;
}
.ic-export-name {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-top: var(--space-4);
    font-size: var(--text-sm);
    color: var(--text-dim);
}
.ic-export-sub {
    margin: var(--space-4) 0 var(--space-2);
    font-size: var(--text-sm);
    color: var(--text-dim);
}
.ic-export-cats {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: var(--space-2) var(--space-3);
}
.ic-export-actions {
    display: flex;
    gap: var(--space-2);
    flex-wrap: wrap;
}
.ic-export-actions > .btn {
    flex: 1 1 0;
    min-width: 150px;
    justify-content: center;
}
/* 二分定位的下一步提示：与正文区分开，读起来像「该你操作了」 */
.ic-bisect-next {
    color: var(--text) !important;
    border-left: 2px solid var(--accent);
    padding-left: var(--space-3);
}
.ic-bisect-found {
    color: var(--accent);
    font-weight: 600;
}
.ic-bisect-warn {
    color: var(--danger);
}
.ic-grid .ic-card {
    margin: 0;    cursor: pointer;
    transition:
        background 0.18s,
        transform 0.18s;
}
.ic-grid .ic-card:hover {
    background: var(--accent-soft);
    transform: translateY(-2px);
}
/* 概览骨架沿用真实容器的间距与卡片尺寸；仅替换内容块，不提供交互 */
.ic-skeleton-label {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
}
.ic-skeleton-block {
    display: block;
    background: color-mix(in srgb, var(--text) 9%, var(--card));
    border-radius: var(--radius-sm);
}
.ic-skeleton-summary {
    display: grid;
    flex: 1;
    min-width: 0;
    max-width: 560px;
    gap: 10px;
}
.ic-skeleton-summary .is-title {
    width: min(280px, 70%);
    height: 24px;
}
.ic-skeleton-summary .is-line {
    width: 100%;
    height: 14px;
}
.ic-skeleton-summary .is-note {
    width: min(420px, 80%);
    height: 14px;
}
.ic-overview-skeleton .is-button {
    width: 96px;
    height: 36px;
    flex-shrink: 0;
}
.ic-overview-skeleton .ic-grid .ic-card {
    min-height: 84px;
    cursor: default;
}
.ic-overview-skeleton .ic-grid .ic-card:hover {
    background: var(--card);
    transform: none;
}
.ic-skeleton-nav .is-line {
    width: 45%;
    height: 18px;
}
.ic-skeleton-nav .is-short {
    width: 70%;
    height: 14px;
    margin-top: 8px;
}
.ic-skeleton-action {
    display: grid;
    min-height: 176px;
    align-content: start;
    gap: 10px;
}
.ic-skeleton-action .is-line {
    width: 100%;
    height: 14px;
}
.ic-skeleton-action .is-line:first-child {
    width: 40%;
    height: 20px;
}
.ic-skeleton-action .is-short {
    width: 75%;
    height: 14px;
}
.ic-skeleton-action .is-button {
    width: 112px;
    height: 38px;
    margin-top: 4px;
}
.ic-card span {
    display: block;
    color: var(--text-dim);
    font-size: 13px;
    margin-top: 8px;
}
.ic-row {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 18px 0;
    border-bottom: 1px solid var(--border);
    transition: background 0.15s ease;
}
/* 行 hover 统一规则【整组苏醒】（inventory L，参照 GameView .installed-row）：行背景 var(--hover)，
 * 行内操作按钮整组提亮（背景 card-2 + 边框 border-strong + 文字提亮），不做位移；
 * 本组件行内按钮没有 accent 主操作，无「行 hover 点亮主操作」分支。 */
.ic-row:hover {
    background: var(--hover);
}
.ic-row:hover :is(.ic-actions .btn):not(:disabled),
.ic-row:focus-within :is(.ic-actions .btn):not(:disabled) {
    background: var(--card-2);
    border-color: var(--border-strong);
    color: var(--text);
}
.ic-row img,
.ic-world-icon {
    width: 58px;
    height: 58px;
    object-fit: cover;
    border-radius: 10px;
    flex-shrink: 0;
}
.ic-world-icon {
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    font-size: 28px;
}
.ic-grow {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
}
.ic-grow small {
    display: block;
    color: var(--text-dim);
    margin-top: 8px;
}
.ic-actions,
.ic-tools {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
}
.ic-tools {
    margin-bottom: 16px;
}
.ic-tools .input {
    flex: 1;
    min-width: 180px;
}
.ic-shots {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
    margin-bottom: 20px;
}
.ic-shot {
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 0;
    overflow: hidden;
    background: var(--card);
    color: var(--text);
    cursor: pointer;
    transition:
        border-color 0.15s ease,
        background 0.15s ease;
}
/* 截图卡片补 hover（inventory F 零 hover 清单）：边框/底色提亮，不做位移 */
.ic-shot:hover {
    border-color: var(--border-strong);
    background: var(--hover);
}
.ic-shot img {
    width: 100%;
    aspect-ratio: 16/9;
    object-fit: cover;
}
.ic-shot span {
    display: block;
    padding: 10px;
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
}
.ic-error {
    color: var(--danger) !important;
    overflow-wrap: anywhere;
}
.ic-hint {
    background: var(--accent-soft);
    padding: 12px 16px;
    border-radius: 12px;
}
.ic pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-height: 180px;
    overflow: auto;
    background: var(--bg);
    padding: 14px;
    border-radius: 10px;
    font-size: 12px;
}
.ic-badge {
    font-size: 12px !important;
    padding: 4px 8px;
    border-radius: 8px;
    background: var(--accent-soft);
    margin: 0 !important;
}
/* 操作确认弹窗收编 AppModal 后，外壳（遮罩/标题/按钮行）走全局 .modal 体系；
 * 这里只保留弹窗内部表单分区的样式（slot 内容仍持有本组件 scoped 属性，Teleport 后仍命中）。 */
.ic-dialog-body label {
    display: block;
    margin: 18px 0;
}
.ic-dialog-body label .input {
    display: block;
    width: 100%;
    margin-top: 8px;
    box-sizing: border-box;
}
.ic-dialog-body .ic-check {
    display: flex;
    align-items: center;
    gap: 10px;
}
/* 停用清单 <pre> 原先吃 `.ic pre`（面板内选择器）；弹窗已 Teleport 到 body，补一条同款 */
.ic-dialog-body pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-height: 180px;
    overflow: auto;
    background: var(--bg);
    padding: 14px;
    border-radius: 10px;
    font-size: 12px;
}
.ic-lightbox {
    position: fixed;
    inset: 0;
        z-index: var(--z-modal);
    background: #101418fa;
    color: white;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding: 24px;
}
.ic-lightbox header,
.ic-lightbox footer {
    display: flex;
    gap: 16px;
    align-items: center;
}
.ic-lightbox img {
    min-height: 0;
    flex: 1;
    max-width: 100%;
    object-fit: contain;
}
.ic-lightbox .btn {
    color: white;
    background: #293139;
}
@media (max-width: 800px) {
    .ic-mask {
        padding: 10px;
    }
    .ic-header,
    .ic-content {
        padding: 18px;
    }
    .ic-tabs {
        padding: 0 14px 14px;
    }
    .ic-row,
    .ic-summary {
        flex-wrap: wrap;
    }
    .ic-shots {
        grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .ic-header h2 {
        font-size: 21px;
    }
    .ic-actions {
        width: 100%;
    }
}
@media (prefers-reduced-motion: reduce) {
    .ic-grid .ic-card {
        transition: none;
    }
}
</style>

<style scoped>
.ic-note {
    margin: 6px 0 0;
    font-size: 12.5px;
    line-height: 1.6;
    color: var(--text-dim);
    cursor: pointer;
    max-width: 560px;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
}
.ic-note:hover {
    color: var(--text);
}
.ic-note em {
    color: var(--text-dim);
    opacity: 0.7;
}
.ic-note-edit {
    display: grid;
    gap: 8px;
    margin-top: 6px;
    max-width: 560px;
}
.ic-note-edit textarea {
    resize: vertical;
    min-height: 56px;
    padding: 8px 10px;
    border-radius: var(--radius-md, 12px);
    border: 1px solid var(--border);
    background: var(--bg-2);
    color: var(--text);
    font: inherit;
    font-size: 12.5px;
    outline: none;
}
.ic-note-edit textarea:focus {
    border-color: var(--accent);
}
.ic-note-edit {
    justify-items: end;
}
.ic-note-edit textarea {
    justify-self: stretch;
}
</style>
