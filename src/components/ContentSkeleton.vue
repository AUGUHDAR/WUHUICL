<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
withDefaults(
    defineProps<{
        label?: string;
        rows?: number;
        retry?: boolean;
        /** rows = 通用行式列表（默认）；resource = 文件/录像/投影 72px 行；grid = 卡片网格（社区资源搜索用）；groups = 折叠分组列表（版本下载页用，与分组+行结构同构） */
        variant?: 'rows' | 'resource' | 'grid' | 'groups';
    }>(),
    {
        label: '正在加载…',
        rows: 5,
        retry: false,
        variant: 'rows'
    }
);
defineEmits<{ retry: [] }>();
const delayed = ref(false);
let timer: ReturnType<typeof setTimeout>;
onMounted(() => {
    timer = setTimeout(() => {
        delayed.value = true;
    }, 8000);
});
onUnmounted(() => clearTimeout(timer));
</script>
<template>
    <div class="content-skeleton" :class="'is-' + variant" role="status" aria-busy="true">
        <span :class="variant === 'grid' ? 'sr-only' : 'muted'">{{ label }}</span>
        <p v-if="delayed" class="muted">
            数据仍未返回，请检查网络或目录是否可用。<button
                v-if="retry"
                class="btn btn-ghost btn-sm"
                @click="$emit('retry')"
            >
                重新读取
            </button>
        </p>
        <!-- 行式：左方块 + 长条 + 右侧按钮（文件列表/服务器列表等） -->
        <template v-if="variant === 'rows' || variant === 'resource'">
            <div
                v-for="row in rows"
                :key="row"
                class="skeleton-row"
                :class="{ 'is-resource': variant === 'resource' }"
                aria-hidden="true"
            >
                <i /><span />
                <template v-if="variant === 'resource'"
                    ><span class="meta" /><span class="meta wide"
                /></template>
                <b />
            </div>
        </template>
        <!-- 分组：组头（图标+标题+徽标）+ 若干行（图标+名称+类型+按钮），与版本下载页同构 -->
        <template v-else-if="variant === 'groups'">
            <div
                v-for="g in Math.max(2, Math.round(rows / 4))"
                :key="g"
                class="skeleton-group"
                aria-hidden="true"
            >
                <div class="skeleton-group-head">
                    <i class="gi" /><span class="title" /><span class="chip" />
                </div>
                <div v-for="r in 4" :key="r" class="skeleton-group-row">
                    <i class="icon" /><span class="line" /><span class="tag" /><b class="btn" />
                </div>
            </div>
        </template>
        <!-- 网格：与社区资源结果卡片同构（46px 图标 + 两行标题 + 描述 + 底部按钮条） -->
        <div v-else class="skeleton-grid" aria-hidden="true">
            <div v-for="card in rows" :key="card" class="skeleton-card">
                <div class="skeleton-card-top">
                    <i />
                    <div><span /><span class="short" /></div>
                </div>
                <span class="desc" />
                <div class="skeleton-card-meta"><span /><span /><span /></div>
                <div class="skeleton-card-foot">
                    <div class="skeleton-card-links"><b /><b /><b /></div>
                    <b class="skeleton-download" />
                </div>
            </div>
        </div>
    </div>
</template>
<style scoped>
.content-skeleton {
    display: grid;
    gap: 12px;
    padding: 16px 0;
}
.skeleton-row {
    display: flex;
    align-items: center;
    gap: 16px;
    height: 48px;
}
.skeleton-row i,
.skeleton-row span,
.skeleton-row b {
    background: color-mix(in srgb, var(--text) 9%, var(--card));
    border-radius: var(--radius-sm);
}
.skeleton-row i {
    width: 36px;
    height: 36px;
}
.skeleton-row span {
    flex: 1;
    height: 18px;
    max-width: 65%;
}
.skeleton-row b {
    margin-left: auto;
    width: 76px;
    height: 32px;
}
.skeleton-row.is-resource {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) 88px 132px auto;
    gap: 12px;
    height: 72px;
    padding: var(--space-3) var(--space-4);
}
.skeleton-row.is-resource span {
    width: 100%;
    max-width: none;
}
.skeleton-row.is-resource .meta {
    width: 64px;
}
.skeleton-row.is-resource .wide {
    width: 96px;
}

/* 分组变体：组头 22px 图标 + 标题 + 徽标；行 30px 图标 + 名称 + 类型徽标 + 按钮（对齐版本下载页行） */
.skeleton-group {
    display: grid;
    gap: 4px;
}
.skeleton-group i,
.skeleton-group span,
.skeleton-group b {
    display: block;
    background: color-mix(in srgb, var(--text) 9%, var(--card));
    border-radius: var(--radius-sm);
}
.skeleton-group-head {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 4px;
}
.skeleton-group-head .gi {
    width: 22px;
    height: 22px;
}
.skeleton-group-head .title {
    width: 150px;
    height: 15px;
}
.skeleton-group-head .chip {
    width: 64px;
    height: 14px;
    border-radius: 999px;
}
.skeleton-group-row {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 44px;
    padding: 0 12px;
}
.skeleton-group-row .icon {
    width: 30px;
    height: 30px;
}
.skeleton-group-row .line {
    width: 190px;
    height: 14px;
}
.skeleton-group-row .tag {
    width: 46px;
    height: 18px;
    border-radius: 999px;
}
.skeleton-group-row .btn {
    margin-left: auto;
    width: 64px;
    height: 28px;
}

.content-skeleton.is-grid {
    padding: 0;
    gap: 0;
}
.content-skeleton > .sr-only {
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
/* 网格变体：与社区资源结果卡同构（300px 最小轨宽、16px 间距、16px 内边距） */
.skeleton-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr));
    gap: var(--card-gap);
}
.skeleton-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-height: 236px;
    padding: var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg, var(--radius));
    /* 预加载骨架与结果卡同表面（surface-solid 实底）：模糊只在 .shell 一层，
     * 半透卡面会让骨架态的缝隙透出更深一层（与加载后同 bug 同源）。 */
    background: var(--surface-solid);
}
.skeleton-card i,
.skeleton-card span,
.skeleton-card b {
    display: block;
    background: color-mix(in srgb, var(--text) 9%, var(--card));
    border-radius: var(--radius-sm);
}
.skeleton-card-top {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 78px;
}
.skeleton-card-top > i {
    width: 46px;
    height: 46px;
    flex: none;
    border-radius: var(--radius-md, var(--radius));
}
.skeleton-card-top > div {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 8px;
}
.skeleton-card-top span {
    height: 16px;
}
.skeleton-card-top span.short,
.skeleton-card span.short,
.skeleton-card-foot span {
    width: 45%;
}
.skeleton-card .desc {
    height: calc(var(--text-xs) * 1.6 * 2);
}
.skeleton-card-meta {
    display: flex;
    gap: var(--space-2);
    margin-top: auto;
}
.skeleton-card-meta span {
    width: 52px;
    height: 15px;
}
.skeleton-card-meta span:nth-child(2) {
    width: 68px;
}
.skeleton-card-meta span:nth-child(3) {
    width: 44px;
}
.skeleton-card-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    min-height: 43px;
    margin-top: auto;
    padding-top: var(--space-2);
    border-top: 1px solid var(--border);
}
.skeleton-card-links {
    display: flex;
    align-items: center;
    gap: var(--space-1);
}
.skeleton-card-links b {
    width: 32px;
    height: 32px;
}
.skeleton-card-foot .skeleton-download {
    width: 64px;
    height: 32px;
    border-radius: var(--radius-sm);
}

/* 每种变体只让前几行/卡的重点占位块扫光，避免大网格同时运行上百个动画。 */
:is(.skeleton-row, .skeleton-group, .skeleton-card) :is(i, span, b) {
    position: relative;
    overflow: hidden;
}
:is(.skeleton-row, .skeleton-group, .skeleton-card) :is(i, span, b)::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: linear-gradient(
        100deg,
        transparent 20%,
        color-mix(in srgb, var(--text) 10%, transparent) 50%,
        transparent 80%
    );
    transform: translateX(-120%);
    pointer-events: none;
}
.skeleton-row:nth-child(-n + 6) > :is(i, span):nth-child(-n + 2)::after,
.skeleton-group:nth-child(-n + 2) .skeleton-group-head > :is(i, span):nth-child(-n + 2)::after,
.skeleton-group:nth-child(-n + 2) .skeleton-group-row > :is(i, span):nth-child(-n + 2)::after,
.skeleton-card:nth-child(-n + 6) .skeleton-card-top > i::after,
.skeleton-card:nth-child(-n + 6) .skeleton-card-top > div > span:first-child::after,
.skeleton-card:nth-child(-n + 6) > .desc::after {
    animation: content-skeleton-shimmer 1.2s var(--ease-out) infinite;
}
@keyframes content-skeleton-shimmer {
    to { transform: translateX(120%); }
}
</style>
