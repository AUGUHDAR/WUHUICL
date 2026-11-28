<script setup lang="ts">
/**
 * 重复 MOD 清理：单版本查重（默认保留最新版，可改选）+ 跨版本查重对比
 */
import { computed, onMounted, reactive, ref } from 'vue';
import { errText, findModCrossDuplicates, findModDuplicates, removeFs } from '../api';
import AppModal from './AppModal.vue';
import UiGlyph from './UiGlyph.vue';
import { store, toast } from '../store';
import type { ModCrossDuplicate, ModDuplicateGroup } from '@shared/types';

const props = defineProps<{
    open: boolean;
    /** 当前管理版本 id */
    versionId: string;
    /** 当前版本 mods 相对目录（用于删除文件） */
    rel: string;
    folder: string;
}>();
const emit = defineEmits<{ (e: 'close'): void; (e: 'deleted'): void }>();

const tab = ref<'single' | 'cross'>('single');

// ---------------- 单版本查重 ----------------
const loading = ref(false);
const groups = ref<ModDuplicateGroup[]>([]);
/** 每组选中的保留文件名（默认最新版） */
const keepMap = reactive<Record<string, string>>({});

type DeleteItem = { group: string; fileName: string };
type FailedDeleteItem = DeleteItem & { error: string };

/** 将删除的文件清单 */
const deleteList = computed<DeleteItem[]>(() => {
    const out: DeleteItem[] = [];
    for (const g of groups.value) {
        const keep = keepMap[g.modId] ?? g.files[0]?.fileName;
        for (const f of g.files) {
            if (f.fileName !== keep) out.push({ group: g.name, fileName: f.fileName });
        }
    }
    return out;
});

async function scanSingle() {
    if (!props.versionId) {
        toast('请先安装或选择一个游戏版本', 'info');
        return;
    }
    loading.value = true;
    groups.value = [];
    try {
        const list = await findModDuplicates(props.versionId, props.folder);
        groups.value = list;
        for (const g of list) {
            keepMap[g.modId] =
                g.files.find((f) => f.latest)?.fileName ?? g.files[0]?.fileName ?? '';
        }
    } catch (e) {
        toast('扫描失败：' + errText(e), 'error');
    } finally {
        loading.value = false;
    }
}

const deleting = ref(false);
const deleteSuccessCount = ref(0);
const deleteResultVisible = ref(false);
const failedDeleteItems = ref<FailedDeleteItem[]>([]);

async function deleteItems(targets: DeleteItem[]) {
    if (deleting.value || !targets.length) return;
    deleting.value = true;
    let ok = 0;
    const failed: FailedDeleteItem[] = [];
    try {
        for (const item of targets) {
            try {
                await removeFs(props.rel, item.fileName, props.folder);
                ok++;
            } catch (e) {
                failed.push({ ...item, error: errText(e) });
            }
        }

        deleteSuccessCount.value += ok;
        failedDeleteItems.value = failed;
        deleteResultVisible.value = true;

        if (ok > 0) emit('deleted');

        if (failed.length) {
            toast(
                `已成功 ${deleteSuccessCount.value} 个，失败 ${failed.length} 个：` +
                    failed.map((item) => item.fileName).join('；'),
                'error'
            );
            await scanSingle();
            return;
        }

        toast(`已移入回收站 ${deleteSuccessCount.value} 个重复 MOD 文件`, 'success');
        emit('close');
    } finally {
        deleting.value = false;
    }
}

async function onConfirmDelete() {
    const targets = failedDeleteItems.value.length
        ? failedDeleteItems.value.map(({ group, fileName }) => ({ group, fileName }))
        : deleteList.value;
    await deleteItems(targets);
}

// ---------------- 跨版本查重 ----------------
const crossSel = ref<string[]>([]);
const crossLoading = ref(false);
const crossResults = ref<ModCrossDuplicate[] | null>(null);
const crossCanCompare = computed(() => crossSel.value.length >= 2);
const busy = computed(() => loading.value || deleting.value || crossLoading.value);

function requestClose() {
    if (!busy.value) emit('close');
}

async function scanCross() {
    if (crossSel.value.length < 2) {
        toast('请至少勾选 2 个版本进行对比', 'info');
        return;
    }
    crossLoading.value = true;
    crossResults.value = null;
    try {
        crossResults.value = await findModCrossDuplicates(crossSel.value, props.folder);
    } catch (e) {
        toast('对比失败：' + errText(e), 'error');
    } finally {
        crossLoading.value = false;
    }
}

function toggleCross(id: string) {
    const i = crossSel.value.indexOf(id);
    if (i >= 0) crossSel.value.splice(i, 1);
    else crossSel.value.push(id);
}

onMounted(() => {
    crossSel.value = props.versionId ? [props.versionId] : [];
    void scanSingle();
});
</script>

<template>
    <AppModal
        :open="open"
        title="清理重复 MOD"
        size="md"
        :busy="busy"
        @close="requestClose"
    >
                <div class="dup-tabs">
                    <button
                        class="game-tab"
                        :class="{ active: tab === 'single' }"
                        @click="tab = 'single'"
                    >
                        本版本清理
                    </button>
                    <button
                        class="game-tab"
                        :class="{ active: tab === 'cross' }"
                        @click="tab = 'cross'"
                    >
                        跨版本查重
                    </button>
                </div>

                <!-- 单版本 -->
                <template v-if="tab === 'single'">
                    <div
                        v-if="deleteResultVisible"
                        class="delete-result"
                        :class="{ 'has-failed': failedDeleteItems.length }"
                        role="status"
                    >
                        <div class="delete-result-summary">
                            <strong>
                                已成功 {{ deleteSuccessCount }} 个，失败
                                {{ failedDeleteItems.length }} 个
                            </strong>
                            <span v-if="failedDeleteItems.length" class="muted">
                                可重试失败项，已成功删除的文件不会重复处理
                            </span>
                        </div>
                        <ul v-if="failedDeleteItems.length" class="delete-failed-list">
                            <li v-for="item in failedDeleteItems" :key="item.fileName">
                                <span class="dup-file-name">{{ item.fileName }}</span>
                                <span class="muted">{{ item.error }}</span>
                            </li>
                        </ul>
                    </div>
                    <div v-if="loading" class="dup-loading">
                        <span class="spin"></span><span class="muted">正在解析 MOD 文件…</span>
                    </div>
                    <div v-else-if="!groups.length" class="dup-empty muted">
                        该版本没有重复的 MOD <UiGlyph name="check" :size="12" />
                    </div>
                    <template v-else>
                        <p class="muted dup-hint">
                            发现 {{ groups.length }} 组重复 MOD（同一 mod id
                            多文件共存）。每组选择一个保留版本，其余将移入系统回收站：
                        </p>
                        <div class="dup-list">
                            <div v-for="g in groups" :key="g.modId" class="dup-group">
                                <div class="dup-group-head">
                                    <span class="dup-group-name">{{ g.name }}</span>
                                    <span class="muted">{{ g.modId }}</span>
                                </div>
                                <label
                                    v-for="f in g.files"
                                    :key="f.fileName"
                                    class="dup-file"
                                    :class="{ keep: keepMap[g.modId] === f.fileName }"
                                >
                                    <input
                                        v-model="keepMap[g.modId]"
                                        type="radio"
                                        :value="f.fileName"
                                        :name="'keep-' + g.modId"
                                    />
                                    <span class="dup-file-name">{{ f.fileName }}</span>
                                    <span class="muted">v{{ f.version || '?' }}</span>
                                    <span v-if="f.latest" class="tag">最新</span>
                                </label>
                            </div>
                        </div>
                    </template>
                    <div v-if="groups.length || deleteResultVisible" class="modal-actions">
                        <span class="muted del-count">
                            {{
                                failedDeleteItems.length
                                    ? `待重试 ${failedDeleteItems.length} 个文件`
                                    : `将删除 ${deleteList.length} 个文件`
                            }}
                        </span>
                        <button
                            class="btn btn-ghost"
                            :disabled="busy"
                            @click="requestClose"
                        >
                            取消
                        </button>
                        <button
                            class="btn btn-danger"
                            :disabled="
                                deleting ||
                                loading ||
                                (!failedDeleteItems.length && !deleteList.length)
                            "
                            @click="onConfirmDelete"
                        >
                            {{
                                deleting
                                    ? failedDeleteItems.length
                                        ? '重试中…'
                                        : '删除中…'
                                    : failedDeleteItems.length
                                      ? `重试失败项（${failedDeleteItems.length}）`
                                      : `确认删除（${deleteList.length}）`
                            }}
                        </button>
                    </div>
                </template>

                <!-- 跨版本 -->
                <template v-else>
                    <p class="modal-label">勾选要对比的版本（≥2 个）</p>
                    <div class="cross-versions">
                        <label
                            v-for="v in store.installed.filter(
                                (v) =>
                                    !v.folder ||
                                    v.folder.toLowerCase() === props.folder.toLowerCase()
                            )"
                            :key="v.id"
                            class="ver-chip"
                            :class="{ active: crossSel.includes(v.id) }"
                        >
                            <input
                                type="checkbox"
                                :checked="crossSel.includes(v.id)"
                                @change="toggleCross(v.id)"
                            />
                            {{ v.id }}
                        </label>
                    </div>
                    <button
                        class="btn btn-gold btn-sm"
                        :disabled="crossLoading || !crossCanCompare"
                        @click="scanCross"
                    >
                        {{ crossLoading ? '对比中…' : '开始对比' }}
                    </button>
                    <div v-if="crossResults" class="dup-list dup-list-cross">
                        <div v-if="!crossResults.length" class="dup-empty muted">
                            所选版本间没有重复 MOD <UiGlyph name="check" :size="12" />
                        </div>
                        <div v-for="g in crossResults" :key="g.modId" class="dup-group">
                            <div class="dup-group-head">
                                <span class="dup-group-name">{{ g.name }}</span>
                                <span class="tag">×{{ g.presentIn.length }} 个版本</span>
                            </div>
                            <div
                                v-for="p in g.presentIn"
                                :key="p.versionId"
                                class="dup-file cross-row"
                            >
                                <span class="dup-file-name">{{ p.versionId }}</span>
                                <span class="muted">{{ p.fileName }}</span>
                            </div>
                        </div>
                    </div>
                </template>
    </AppModal>
</template>

<style scoped>
.dup-tabs {
    display: inline-flex;
    gap: var(--space-1);
    padding: var(--space-1);
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--card-2);
    margin-bottom: var(--space-3);
    align-self: flex-start;
}
.game-tab {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0 var(--space-4);
    height: var(--ctl-h);
    border: none;
    border-radius: 999px;
    background: transparent;
    color: var(--text-dim);
    font-size: var(--text-sm);
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    white-space: nowrap;
    transition:
        background 0.15s ease,
        color 0.15s ease;
}
.game-tab.active {
    background: var(--accent-grad);
    color: var(--on-accent);
}
.dup-loading {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-5) 0;
    justify-content: center;
}
.dup-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-6) 0;
    text-align: center;
}
.delete-result {
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card-2);
    padding: var(--space-3);
    margin-bottom: var(--space-3);
}
.delete-result.has-failed {
    border-color: var(--danger-border);
    background: var(--danger-soft);
}
.delete-result-summary {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-size: var(--text-sm);
}
.delete-failed-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    max-height: 140px;
    overflow-y: auto;
    list-style: none;
    margin: var(--space-2) 0 0;
    padding: 0;
}
.delete-failed-list li {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    padding-top: var(--space-1);
    border-top: 1px solid var(--border);
    font-size: var(--text-xs);
}
.delete-failed-list .muted {
    flex: 0 1 45%;
    text-align: right;
}
.dup-hint {
    font-size: var(--text-xs);
    line-height: 1.6;
    margin: 0 0 var(--space-3);
}
.dup-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    max-height: 380px;
    overflow-y: auto;
}
.dup-list-cross {
    margin-top: var(--space-3);
}
.dup-group {
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card-2);
    padding: var(--space-2) var(--space-3);
}
.dup-group-head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 28px;
    margin-bottom: var(--space-1);
}
.dup-group-name {
    font-size: var(--text-sm);
    font-weight: 700;
}
.dup-file {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 32px;
    /* 呼吸间距（用户点名勾选框贴边）：单选框与容器边距对齐 --space-3，与 ModDropModal ver-option 同口径 */
    padding: var(--space-1) var(--space-3);
    border-radius: var(--radius-sm);
    cursor: pointer;
    font-size: var(--text-xs);
}
.dup-file.keep {
    background: var(--accent-soft);
}
/* 可点选行 hover 统一规则（inventory F 同源）：背景 var(--hover)，无位移；保留态不被覆盖 */
.dup-file:hover:not(.keep) {
    background: var(--hover);
}
.dup-file input {
    accent-color: var(--accent);
}
.dup-file-name {
    flex: 1;
    min-width: 0;
    word-break: break-all;
    font-family: ui-monospace, Consolas, monospace;
    font-size: var(--text-xs);
}
.cross-row {
    cursor: default;
}
.del-count {
    margin-right: auto;
    font-size: var(--text-xs);
}
.cross-versions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
}
.ver-chip {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-1);
    padding: 0 var(--space-3);
    min-height: var(--ctl-h);
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--card-2);
    font-size: var(--text-xs);
    cursor: pointer;
    white-space: nowrap;
    transition:
        border-color 0.15s ease,
        background 0.15s ease;
}
.ver-chip.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent-2);
}
.ver-chip input {
    display: none;
}
.modal-label {
    font-size: var(--text-sm);
    color: var(--text-dim);
    margin: 0 0 var(--space-2);
}
</style>
