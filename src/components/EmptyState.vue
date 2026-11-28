<script setup lang="ts">
import UiGlyph from './UiGlyph.vue';
/** 空状态（UX"空状态指引"）：说明这里以后放什么 + 现在怎么填进来（附入口按钮）。
 *  图标走 UiGlyph 统一矢量语言；确需页面专属插画时用 #icon 插槽覆盖。 */
defineProps<{
    title: string;
    description?: string;
    /** UiGlyph 图标名；不传则不渲染图标 */
    icon?: string;
    /** 卡片内紧凑空态，避免外层卡片与空态重复留白 */
    compact?: boolean;
}>();
</script>

<template>
    <div class="empty-state" :class="{ compact }">
        <slot name="icon">
            <UiGlyph v-if="icon" :name="icon" :size="32" class="empty-state-icon" />
        </slot>
        <p class="empty-state-title">{{ title }}</p>
        <p v-if="description" class="empty-state-desc">{{ description }}</p>
        <div v-if="$slots.action" class="empty-state-action">
            <slot name="action" />
        </div>
    </div>
</template>

<style scoped>
.empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    min-height: 120px;
    padding: var(--space-7) var(--space-5);
    text-align: center;
    color: var(--text-dim);
}
.empty-state.compact {
    min-height: 0;
    padding: var(--space-6) var(--space-4);
}
.empty-state-icon {
    opacity: 0.6;
}
.empty-state-title {
    font-size: var(--text-md);
    font-weight: 600;
    color: var(--text);
}
.empty-state-desc {
    font-size: var(--text-sm);
    line-height: 1.7;
    max-width: 420px;
}
.empty-state-action {
    margin-top: var(--space-2);
}
</style>