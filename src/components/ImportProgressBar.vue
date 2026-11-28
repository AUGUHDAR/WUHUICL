<script setup lang="ts">
/**
 * 导入进度条（非模态，吸附在内容区顶部）。
 *
 * 为什么不是弹窗：导入现在「选完文件立刻后台装」，用户要能继续切页、看点别的。
 * 弹窗会把整个界面锁住，这正是原来「点了就卡住、退不出去」的原因之一。
 *
 * 数据源是 store.tasks 里 kind 为整合包导入的任务（后端 emit 时带 taskId）。
 * 同一原语供导出复用（stage 前缀不同）。
 */
import { computed } from 'vue';
import { store, stageLabel } from '../store';
import { cancelTask } from '../api';
import UiGlyph from './UiGlyph.vue';

const props = withDefaults(
    defineProps<{
        /** 只展示哪些任务：导入 / 导出 / 全部 */
        scope?: 'import' | 'export' | 'all';
    }>(),
    { scope: 'all' }
);

/** 活跃的导入/导出任务（running / paused / cancelling） */
const activeTasks = computed(() =>
    store.tasks.filter((t) => {
        if (t.status !== 'running' && t.status !== 'paused' && t.status !== 'cancelling')
            return false;
        const isImport = t.title.includes('导入整合包');
        const isExport = t.title.includes('导出整合包');
        if (props.scope === 'import') return isImport;
        if (props.scope === 'export') return isExport;
        return isImport || isExport;
    })
);

const pct = (v: number) => Math.round(Math.max(0, Math.min(1, v || 0)) * 100);

async function cancel(id: string) {
    try {
        await cancelTask(id);
    } catch {
        /* 取消失败由任务终态提示，这里不重复打扰 */
    }
}
</script>

<template>
    <TransitionGroup name="import-progress" tag="div" class="import-progress-stack">
        <section
            v-for="t in activeTasks"
            :key="t.id"
            class="import-progress"
            role="status"
            aria-live="polite"
        >
            <div class="ip-head">
                <UiGlyph name="download" :size="15" />
                <strong class="ip-title">{{ t.title }}</strong>
                <span class="ip-pct">{{ t.indeterminate ? '…' : pct(t.progress) + '%' }}</span>
                <button
                    class="ip-cancel"
                    type="button"
                    :disabled="t.status === 'cancelling'"
                    @click="cancel(t.id)"
                >
                    {{ t.status === 'cancelling' ? '正在停止…' : '取消' }}
                </button>
            </div>
            <div class="progress-bar" :class="{ 'is-indeterminate': t.indeterminate }">
                <div class="progress-bar-fill" :style="{ width: pct(t.progress) + '%' }"></div>
            </div>
            <p class="ip-text">
                <span class="ip-stage">{{ stageLabel(t.stage) }}</span>
                <span v-if="t.text" class="ip-detail">{{ t.text }}</span>
                <span v-if="t.speed" class="ip-speed">{{ (t.speed / 1048576).toFixed(1) }} MB/s</span>
            </p>
        </section>
    </TransitionGroup>
</template>

<style scoped>
.import-progress-stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    width: 100%;
}
.import-progress {
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    /* 内容面，不是浮层：贴在页面顶部，跟着滚动走 */
    background: var(--surface-content);
    -webkit-backdrop-filter: blur(16px) saturate(85%);
    backdrop-filter: blur(16px) saturate(85%);
}
.ip-head {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    margin-bottom: var(--space-2);
    font-size: var(--text-sm);
}
.ip-title {
    font-size: var(--text-sm);
    font-weight: 600;
}
.ip-pct {
    margin-left: auto;
    color: var(--text-dim);
    font-variant-numeric: tabular-nums;
    font-size: var(--text-xs);
}
.ip-cancel {
    padding: 2px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    color: var(--text-dim);
    background: transparent;
    font-size: var(--text-xs);
    cursor: pointer;
    transition: color var(--motion-fast) var(--ease-out),
        border-color var(--motion-fast) var(--ease-out);
}
.ip-cancel:hover:not(:disabled) {
    color: var(--danger, #e05a5a);
    border-color: currentColor;
}
.ip-cancel:disabled {
    opacity: 0.5;
    cursor: default;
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
    color: var(--text);
}
.ip-detail {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.ip-speed {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
}
.import-progress-enter-active,
.import-progress-leave-active {
    transition: opacity var(--motion-normal) var(--ease-out),
        transform var(--motion-normal) var(--ease-out);
}
.import-progress-enter-from,
.import-progress-leave-to {
    opacity: 0;
    transform: translateY(-4px);
}
@media (prefers-reduced-motion: reduce) {
    .import-progress-enter-active,
    .import-progress-leave-active {
        transition: none;
    }
}
</style>
