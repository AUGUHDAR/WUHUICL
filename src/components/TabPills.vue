<script setup lang="ts">
import { computed, nextTick, ref, useId, watch } from 'vue';

/** 全站统一分类 tab（UI_SYSTEM.md §5）：每颗各自带边框的药丸，不做整体包裹容器
 *  （形态抽自 InstanceCenter .ic-tabs 已拍板基线）。count >= 0 时渲染角标。 */
export interface TabPillItem {
    value: string;
    label: string;
    count?: number;
    disabled?: boolean;
    /** 禁用原因：置灰 + tooltip 说明原因与恢复方式（UX"联动禁用要显式"） */
    disabledReason?: string;
    /** 悬浮说明（非禁用态的补充说明） */
    title?: string;
    /** 红点标记（未读/需注意）；与 count 互斥优先红点 */
    dot?: boolean;
}
const props = defineProps<{
    items: TabPillItem[];
    modelValue: string;
    ariaLabel?: string;
}>();
const emit = defineEmits<{ (e: 'update:modelValue', value: string): void }>();
const instanceId = useId();
const tabRefs = ref<Array<HTMLButtonElement | null>>([]);
const rovingValue = ref('');
const availableIndexes = computed(() =>
    props.items.flatMap((tab, index) => (tab.disabled ? [] : [index]))
);

watch(
    [() => props.items, () => props.modelValue],
    () => {
        const currentIndex = props.items.findIndex(
            (tab) => tab.value === rovingValue.value && !tab.disabled
        );
        const selectedIndex = props.items.findIndex(
            (tab) => tab.value === props.modelValue && !tab.disabled
        );
        if (selectedIndex !== -1) {
            rovingValue.value = props.items[selectedIndex].value;
        } else if (currentIndex === -1) {
            rovingValue.value = props.items[availableIndexes.value[0]]?.value ?? '';
        }
    },
    { immediate: true, deep: true }
);

function disabledReasonId(index: number) {
    return `${instanceId}-tab-${index}-disabled-reason`;
}

function selectTab(index: number) {
    const tab = props.items[index];
    if (!tab || tab.disabled) return;
    rovingValue.value = tab.value;
    emit('update:modelValue', tab.value);
}

function focusTab(index: number) {
    selectTab(index);
    void nextTick(() => tabRefs.value[index]?.focus());
}

function onTabKeydown(event: KeyboardEvent, index: number) {
    const indexes = availableIndexes.value;
    if (indexes.length === 0) return;

    const currentPosition = indexes.indexOf(index);
    let targetIndex: number | undefined;
    switch (event.key) {
        case 'ArrowRight':
        case 'ArrowDown':
            targetIndex =
                indexes[currentPosition === -1 ? 0 : (currentPosition + 1) % indexes.length];
            break;
        case 'ArrowLeft':
        case 'ArrowUp':
            targetIndex =
                indexes[
                    currentPosition === -1
                        ? indexes.length - 1
                        : (currentPosition - 1 + indexes.length) % indexes.length
                ];
            break;
        case 'Home':
            targetIndex = indexes[0];
            break;
        case 'End':
            targetIndex = indexes[indexes.length - 1];
            break;
        default:
            return;
    }

    event.preventDefault();
    focusTab(targetIndex);
}
</script>

<template>
    <div class="tab-pills" role="tablist" :aria-label="ariaLabel">
        <button
            v-for="(tab, index) in items"
            :key="tab.value"
            :ref="(element) => (tabRefs[index] = element as HTMLButtonElement | null)"
            class="tab-pill"
            :class="{ active: modelValue === tab.value }"
            role="tab"
            :aria-selected="modelValue === tab.value"
            :aria-describedby="
                tab.disabled && tab.disabledReason ? disabledReasonId(index) : undefined
            "
            :disabled="tab.disabled"
            :tabindex="!tab.disabled && tab.value === rovingValue ? 0 : -1"
            :title="tab.disabled ? undefined : tab.title"
            @click="selectTab(index)"
            @focus="rovingValue = tab.value"
            @keydown="onTabKeydown($event, index)"
        >
            {{ tab.label }}<span v-if="tab.dot" class="tab-pill-dot" aria-label="有更新"></span
            ><span v-else-if="tab.count !== undefined && tab.count >= 0" class="tab-pill-count-slot"
                ><Transition name="tab-count"
                    ><span :key="tab.count" class="tab-pill-count">{{
                        tab.count
                    }}</span></Transition
                ></span
            ><span
                v-if="tab.disabled && tab.disabledReason"
                :id="disabledReasonId(index)"
                class="tab-pill-disabled-reason"
                role="tooltip"
                >{{ tab.disabledReason }}</span
            >
        </button>
    </div>
</template>

<style scoped>
.tab-pills {
    display: flex;
    gap: var(--space-2);
    flex-wrap: wrap;
    flex-shrink: 0;
}
.tab-pill {
    position: relative;
    min-height: var(--ctl-h);
    background: var(--card-2);
    border: 1px solid var(--border);
    color: var(--text-dim);
    padding: var(--space-2) 20px; /* 20px = 药丸形态的水平基底（形状常数，同 999px 圆角） */
    white-space: nowrap;
    border-radius: 999px;
    font-size: var(--text-sm);
    font-family: inherit;
    cursor: pointer;
    transition:
        background var(--motion-fast) ease,
        color var(--motion-fast) ease,
        border-color var(--motion-fast) ease,
        transform var(--motion-fast) var(--ease-out);
}
.tab-pill:hover:not(:disabled):not(.active) {
    color: var(--text);
    border-color: var(--border-strong);
}
.tab-pill:active:not(:disabled) {
    transform: scale(0.97);
}
.tab-pill.active {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
}
.tab-pill:disabled {
    opacity: 0.5;
    cursor: not-allowed;
}
.tab-pill-count-slot {
    display: inline-grid;
    margin-left: var(--space-2);
    vertical-align: middle;
}
.tab-pill-count {
    grid-area: 1 / 1;
    font-size: var(--text-xs);
    opacity: 0.75;
}
.tab-count-enter-active,
.tab-count-leave-active {
    transition:
        opacity var(--motion-fast) ease,
        transform var(--motion-fast) var(--ease-out);
}
.tab-count-enter-from {
    opacity: 0;
    transform: translateY(4px);
}
.tab-count-leave-to {
    opacity: 0;
    transform: translateY(-4px);
}
.tab-pill-dot {
    margin-left: var(--space-2);
    width: 7px;
    height: 7px;
    border-radius: 999px;
    background: var(--danger);
    display: inline-block;
}
</style>
