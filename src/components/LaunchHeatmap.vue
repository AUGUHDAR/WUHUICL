<script setup lang="ts">
/**
 * 启动打卡热力图（首页卡片 + 详情弹窗）。
 * 每次游戏成功启动 +1（Rust 端 launch-stats.json）；颜色越深 = 当天启动次数越多。
 * 点按天格查看当天详情；点卡片打开完整年历（GitHub 风格但直读数字，不做无文字的悬停猜谜）。
 */
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue';
import { getLaunchHeatmap } from '../api';

type DayCell = {
    date: string;
    count: number;
    /** 供 CSS 用的强度档（0-4） */
    level: number;
    inFuture: boolean;
};

const days = ref<Record<string, number>>({});
const loading = ref(true);
const loadError = ref(false);
const hasLoaded = ref(false);
const selected = ref<string>('');
const modalOpen = ref(false);
/** 弹窗年历向前翻页（0 = 本周收尾的最近 53 周） */
const modalOffsetWeeks = ref(0);

/** 首次请求尚未成功时显示骨架；已有缓存时刷新失败仍保留真实格子。 */
const showSkeleton = computed(() => !hasLoaded.value && loading.value);

async function refresh() {
    loading.value = true;
    try {
        days.value = (await getLaunchHeatmap()) ?? {};
        hasLoaded.value = true;
        loadError.value = false;
    } catch {
        // 不清空 days：最近一次成功响应继续作为缓存使用。
        loadError.value = true;
    } finally {
        loading.value = false;
    }
}
onMounted(refresh);
function toKey(date: Date): string {
    const y = date.getFullYear();
    const m = String(date.getMonth() + 1).padStart(2, '0');
    const d = String(date.getDate()).padStart(2, '0');
    return `${y}-${m}-${d}`;
}

function levelOf(count: number): number {
    if (count <= 0) return 0;
    if (count === 1) return 1;
    if (count <= 3) return 2;
    if (count <= 6) return 3;
    return 4;
}

const todayKey = computed(() => toKey(new Date()));

/** 以今天收尾的周对齐日历：列 = 周（周日开头），行 = 周日..周六 */
function buildCalendar(weeks: number, offsetWeeks: number): DayCell[][] {
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    // 本周的周六（日历列以完整周收尾）
    const weekEnd = new Date(today);
    weekEnd.setDate(weekEnd.getDate() + (6 - today.getDay()));
    const start = new Date(weekEnd);
    start.setDate(start.getDate() - (weeks - 1) * 7 - offsetWeeks * 7);
    const columns: DayCell[][] = [];
    const cursor = new Date(start);
    for (let week = 0; week < weeks; week++) {
        const column: DayCell[] = [];
        for (let day = 0; day < 7; day++) {
            const key = toKey(cursor);
            column.push({
                date: key,
                count: days.value[key] ?? 0,
                level: levelOf(days.value[key] ?? 0),
                inFuture: cursor > today,
            });
            cursor.setDate(cursor.getDate() + 1);
        }
        columns.push(column);
    }
    return columns;
}

/**
 * 卡片热力图：16 周 × 7 行固定（近四个月，与 GitHub 贡献图同口径）。
 * 格子边长**只按可用宽度**算 —— 这样永远铺满整宽，右侧不会空出一块。
 *
 * 曾经取 min(按宽, 按高)：容器偏扁时按高度算，格子变小、
 * 16 列撑不满宽度，右边留一大片空白（用户截图）。
 * 高度不参与计算：7 行格子该多高就多高，卡片随之变高（右栏 flex 会让皮肤卡让位），
 * 这才是「等比缩放」——格子始终是正方形，且横向一定填满。
 */
const CARD_WEEKS = 16;
const cardWeekCount = CARD_WEEKS;
const cardWeeks = computed(() => buildCalendar(CARD_WEEKS, 0));
const MODAL_WEEKS = 53;
const MODAL_CELL_SIZE = 12;
const MODAL_CELL_GAP = 3;
const modalWeeks = computed(() => buildCalendar(MODAL_WEEKS, modalOffsetWeeks.value));

/** 观察外层按钮的内容区宽度（高度不参与，见上） */
const gridBoxEl = ref<HTMLElement | null>(null);
const gridBox = reactive({ w: 0 });
/** 格子间距（与 CSS 的 gap 保持一致，JS 计算需要它） */
const CELL_GAP = 4;
const cellSize = computed(() => {
    const { w } = gridBox;
    if (!w) return 0;
    // 16 列 → 15 个间隙，均分剩余；下限 6px 防止极窄时塌成看不清
    return Math.max(6, Math.floor((w - CELL_GAP * (CARD_WEEKS - 1)) / CARD_WEEKS));
});
const cardTrackStyle = computed(() => {
    const s = cellSize.value;
    if (!s) return {};
    return { gridTemplateColumns: `repeat(${CARD_WEEKS}, ${s}px)` };
});
const gridStyle = computed(() => {
    const s = cellSize.value;
    if (!s) return {};
    // 列宽与行高都显式下发成像素值。
    // 只给列宽、靠格子 aspect-ratio 推高度是不可靠的：
    // 容器无明确高度时 aspect-ratio 会算出 0，整片格子塌成一条白带（用户截图）。
    return {
        ...cardTrackStyle.value,
        gridTemplateRows: `repeat(7, ${s}px)`
    };
});
/** ResizeObserver 首帧回调前继续用骨架，避免真实数据已返回但格子尚未量宽。 */
const gridPending = computed(() => showSkeleton.value || (hasLoaded.value && !cellSize.value));

const modalTrackWidth = MODAL_WEEKS * MODAL_CELL_SIZE + (MODAL_WEEKS - 1) * MODAL_CELL_GAP;
const modalTrackStyle = {
    width: `${modalTrackWidth}px`,
    minWidth: `${modalTrackWidth}px`,
    gridTemplateColumns: `repeat(${MODAL_WEEKS}, ${MODAL_CELL_SIZE}px)`,
    columnGap: `${MODAL_CELL_GAP}px`
};
const modalGridStyle = {
    ...modalTrackStyle,
    gridTemplateRows: `repeat(7, ${MODAL_CELL_SIZE}px)`
};

function measureGrid(el: HTMLElement) {
    const cs = getComputedStyle(el);
    const padX = parseFloat(cs.paddingLeft) + parseFloat(cs.paddingRight);
    const r = el.getBoundingClientRect();
    // 只关心宽度：格子边长由宽度均分，高度随格子自然撑开
    gridBox.w = Math.max(0, r.width - padX);
}

let gridObserver: ResizeObserver | null = null;
onMounted(() => {
    const el = gridBoxEl.value;
    if (!el) return;
    measureGrid(el);
    if (typeof ResizeObserver === 'undefined') return;
    gridObserver = new ResizeObserver((entries) => {
        const target = entries[0]?.target as HTMLElement | undefined;
        if (target) measureGrid(target);
    });
    gridObserver.observe(el);
});
onUnmounted(() => {
    gridObserver?.disconnect();
    gridObserver = null;
});

/** 月标签：月第一格的列下标 → 月份名 */
function monthLabels(calendar: DayCell[][]): Array<{ index: number; label: string }> {
    const labels: Array<{ index: number; label: string }> = [];
    let lastMonth = -1;
    calendar.forEach((column, index) => {
        const month = Number(column[0].date.slice(5, 7));
        if (month !== lastMonth) {
            labels.push({ index, label: `${month}月` });
            lastMonth = month;
        }
    });
    return labels;
}
const cardMonths = computed(() => monthLabels(cardWeeks.value));
const modalMonths = computed(() => monthLabels(modalWeeks.value));

const totalLaunches = computed(() =>
    Object.values(days.value).reduce((sum, count) => sum + count, 0)
);
const todayCount = computed(() => days.value[todayKey.value] ?? 0);

/** 连续打卡天数（从今天/昨天向回数有启动的日子） */
const streakDays = computed(() => {
    let streak = 0;
    const cursor = new Date();
    if (!(days.value[toKey(cursor)] > 0)) cursor.setDate(cursor.getDate() - 1);
    for (;;) {
        if ((days.value[toKey(cursor)] ?? 0) > 0) {
            streak += 1;
            cursor.setDate(cursor.getDate() - 1);
        } else break;
    }
    return streak;
});
const activeDays = computed(() =>
    Object.values(days.value).filter((count) => count > 0).length
);

function formatDay(key: string): string {
    const [, month, day] = key.split('-');
    return `${Number(month)}月${Number(day)}日`;
}
const selectedLabel = computed(() => {
    if (!selected.value) return '';
    const count = days.value[selected.value] ?? 0;
    const suffix = selected.value === todayKey.value ? '（今天）' : '';
    return count > 0
        ? `${formatDay(selected.value)}${suffix} · 启动 ${count} 次`
        : `${formatDay(selected.value)}${suffix} · 当天没有启动记录`;
});

function pick(cell: DayCell) {
    if (cell.inFuture) return;
    selected.value = selected.value === cell.date ? '' : cell.date;
}
function shiftModal(direction: number) {
    modalOffsetWeeks.value = Math.max(0, modalOffsetWeeks.value + direction);
}
</script>

<template>
    <section
        ref="cardEl"
        class="heatmap-card card"
        :style="{ '--heatmap-weeks': cardWeekCount }"
    >
        <header class="heatmap-head">
            <h3>启动打卡</h3>
            <button type="button" class="btn btn-ghost btn-sm" @click="modalOpen = true">
                查看历史
            </button>
        </header>
        <p class="heatmap-summary" :aria-busy="loading">
            <template v-if="hasLoaded">
                今天已启动 <strong>{{ todayCount }}</strong> 次 · 连续打卡
                <strong>{{ streakDays }}</strong> 天
            </template>
            <span v-else-if="showSkeleton">正在加载启动记录…</span>
            <span v-else>启动记录暂不可用</span>
        </p>
        <div v-if="!hasLoaded && !showSkeleton" class="heatmap-unavailable" role="alert">
            <span>启动记录加载失败。</span>
            <button type="button" class="btn btn-ghost btn-sm" @click="refresh()">重试</button>
        </div>
        <button
            v-show="hasLoaded || showSkeleton"
            ref="gridBoxEl"
            type="button"
            class="heatmap-grid-button"
            aria-label="查看启动历史"
            :aria-busy="gridPending ? 'true' : 'false'"
            :disabled="showSkeleton"
            @click="modalOpen = true"
        >
            <span
                class="heatmap-months"
                :style="{ '--heatmap-weeks': cardWeekCount, ...cardTrackStyle }"
            >
                <span
                    v-for="month in cardMonths"
                    :key="month.label + month.index"
                    class="heatmap-month"
                    :style="{ gridColumn: `${month.index + 1} / span 1` }"
                    >{{ month.label }}</span
                >
            </span>
            <span
                class="heatmap-grid"
                role="img"
                :aria-label="gridPending ? '正在加载启动热力图' : '启动热力图'"
                :style="gridStyle"
            >
                <template v-for="(column, weekIndex) in cardWeeks" :key="weekIndex">
                    <span
                        v-for="cell in column"
                        :key="cell.date"
                        class="heatmap-cell"
                        :class="
                            gridPending
                                ? ['heatmap-skeleton', { future: cell.inFuture }]
                                : [`level-${cell.level}`, { future: cell.inFuture }]
                        "
                    ></span>
                </template>
            </span>
        </button>
        <p
            v-if="loadError && hasLoaded"
            class="heatmap-detail heatmap-error-note"
            role="alert"
        >
            {{ loading ? '正在重试，当前显示缓存数据。' : '刷新失败，当前显示缓存数据。' }}
            <button
                type="button"
                class="btn btn-ghost btn-sm"
                :disabled="loading"
                @click="refresh()"
            >
                重试
            </button>
        </p>
        <p v-else-if="selectedLabel && hasLoaded" class="heatmap-detail">{{ selectedLabel }}</p>

        <Teleport to="body">
            <div v-if="modalOpen" class="modal-mask" @pointerdown.self="modalOpen = false">
                <div class="modal heatmap-modal">
                    <header class="heatmap-modal-head">
                        <h3 class="modal-title">启动历史</h3>
                        <div class="heatmap-modal-nav">
                            <button
                                type="button"
                                class="btn btn-ghost btn-sm"
                                :disabled="modalOffsetWeeks === 0"
                                @click="shiftModal(26)"
                            >
                                ← 更早
                            </button>
                            <button
                                type="button"
                                class="btn btn-ghost btn-sm"
                                :disabled="modalOffsetWeeks === 0"
                                @click="shiftModal(-26)"
                            >
                                回到今天 →</button
                            ><button
                                type="button"
                                class="btn btn-ghost btn-sm"
                                @click="modalOpen = false"
                            >
                                关闭
                            </button>
                        </div>
                    </header>
                    <div v-if="hasLoaded" class="heatmap-stats" :aria-busy="loading">
                        <span>累计启动 <strong>{{ totalLaunches }}</strong> 次</span>
                        <span>有启动的天数 <strong>{{ activeDays }}</strong></span>
                        <span>连续打卡 <strong>{{ streakDays }}</strong> 天</span>
                    </div>
                    <p v-else class="heatmap-summary" :aria-busy="loading">
                        {{ showSkeleton ? '正在加载启动记录…' : '启动记录暂不可用' }}
                    </p>
                    <div v-if="hasLoaded || showSkeleton" class="heatmap-modal-scroll">
                        <span class="heatmap-months modal-months" :style="modalTrackStyle">
                            <span
                                v-for="month in modalMonths"
                                :key="month.label + month.index"
                                class="heatmap-month"
                                :style="{ gridColumn: `${month.index + 1} / span 1` }"
                                >{{ month.label }}</span
                            >
                        </span>
                        <span
                            class="heatmap-grid modal-grid"
                            :aria-busy="showSkeleton ? 'true' : 'false'"
                            :style="modalGridStyle"
                        >
                            <template v-for="(column, weekIndex) in modalWeeks" :key="weekIndex">
                                <button
                                    v-for="cell in column"
                                    :key="cell.date"
                                    type="button"
                                    class="heatmap-cell"
                                    :class="
                                        showSkeleton
                                            ? ['heatmap-skeleton', { future: cell.inFuture }]
                                            : [
                                                  `level-${cell.level}`,
                                                  {
                                                      future: cell.inFuture,
                                                      selected: selected === cell.date
                                                  }
                                              ]
                                    "
                                    :disabled="showSkeleton || cell.inFuture"
                                    :title="
                                        showSkeleton || cell.inFuture
                                            ? ''
                                            : `${cell.date} · 启动 ${cell.count} 次`
                                    "
                                    :aria-label="
                                        showSkeleton
                                            ? '加载中'
                                            : cell.inFuture
                                              ? `${cell.date} 尚未到来`
                                              : `${cell.date} 启动 ${cell.count} 次`
                                    "
                                    @click="pick(cell)"
                                ></button>
                            </template>
                        </span>
                    </div>
                    <footer class="heatmap-legend">
                        <span>少</span>
                        <span
                            v-for="level in 5"
                            :key="level"
                            class="heatmap-cell"
                            :class="`level-${level - 1}`"
                        ></span>
                        <span>多</span>
                        <span class="heatmap-legend-note">颜色越深 = 当天启动次数越多</span>
                    </footer>
                    <p
                        v-if="loadError && !showSkeleton"
                        class="heatmap-detail heatmap-error-note"
                        role="alert"
                    >
                        {{
                            hasLoaded
                                ? loading
                                    ? '正在重试，当前显示缓存数据。'
                                    : '刷新失败，当前显示缓存数据。'
                                : '启动记录加载失败。'
                        }}
                        <button
                            type="button"
                            class="btn btn-ghost btn-sm"
                            :disabled="loading"
                            @click="refresh()"
                        >
                            重试
                        </button>
                    </p>
                    <p v-else class="heatmap-detail">
                        {{
                            hasLoaded
                                ? selectedLabel || '点按任意日期查看当天的启动次数'
                                : '正在加载启动记录…'
                        }}
                    </p>
                </div>
            </div>
        </Teleport>
    </section>
</template>

<style scoped>
/* 卡内三层（标题行 / 统计行 / 月历）用 --space 令牌分层呼吸（用户实测「挤」）：
 * 层间 --space-3（12px）为主节距，月历组内月标 → 格子 --space-2（8px）；
 * 与右栏 account/skin/creator 卡的 padding 档（--space-4 16px）同源对齐。 */
.heatmap-card {
    display: grid;
    /* 三行：标题 / 统计（按内容）/ 月历（吃掉剩余）。右栏把本卡 flex:1 拉高后，
       多出来的高度全给月历，格子随之变大——「打卡太小」靠容器撑开解决，不写死像素。 */
    grid-template-rows: auto auto minmax(0, 1fr);
    gap: var(--space-3);
    transition:
        border-color var(--motion-normal) var(--ease-out),
        background var(--motion-normal) var(--ease-out);
}
.heatmap-card:hover {
    border-color: var(--border-strong);
    background: color-mix(in srgb, var(--surface-content) 96%, var(--accent) 4%);
}
.heatmap-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
}
.heatmap-head h3 {
    margin: 0;
}
.heatmap-summary {
    margin: 0;
    font-size: var(--text-sm);
    line-height: 1.5;
    color: var(--text-dim);
}
.heatmap-summary strong {
    color: var(--text);
}
.heatmap-unavailable {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    color: var(--text-dim);
    font-size: var(--text-xs);
    line-height: 1.5;
}
.heatmap-grid-button {
    display: grid;
    gap: var(--space-2);
    padding: var(--space-1);
    margin: calc(var(--space-1) * -1);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    cursor: pointer;
    text-align: left;
    transition: background var(--motion-fast) var(--ease-out);
    /* 格子边长由 JS 按实测宽度下发；若本元素保留 min-width:auto，
       旧（更宽的）显式列宽会成为不可收缩的最小内容宽，窗口变窄时格子缩不回去，
       整块热力图顶出卡片、把页面撑出横向滚动。这里允许收缩并裁掉过渡帧。 */
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
}
.heatmap-grid-button:hover:not(:disabled) {
    background: var(--hover);
}
.heatmap-grid-button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
}
.heatmap-months {
    display: grid;
    /* 列数与间距跟真实格子走，首载骨架和量宽后的网格不会错位。 */
    grid-template-columns: repeat(var(--heatmap-weeks, 16), minmax(0, 1fr));
    column-gap: 4px;
    justify-content: center;
    font-size: 12px;
    line-height: 1.4;
    color: var(--text-dim);
    min-width: 0;
    overflow: hidden;
}
.modal-months {
    justify-content: start;
    overflow: visible;
}
.heatmap-month {
    overflow: visible;
    white-space: nowrap;
}
.heatmap-grid {
    display: grid;
    /* 首帧先按 16 列铺开；JS 量宽后由内联像素尺寸无缝接管。 */
    grid-template-columns: repeat(var(--heatmap-weeks, 16), minmax(0, 1fr));
    /* 格子边长由 JS 实测容器后下发（gridStyle 里的 gridTemplateColumns + width）。
       CSS 侧只保留「7 行、按列填充、缝隙」——
       不再用 aspect-ratio + 1fr 让浏览器猜尺寸：容器高度不足时行高会反向压缩格子，
       低分辨率下格子被拉成竖条（用户截图就是这样）。
       JS 取「宽度能放几宽、高度能放几高」的较小值，任何分辨率都保证正方。 */
    grid-template-rows: repeat(7, auto);
    grid-auto-flow: column;
    gap: 4px;
    justify-content: center;
    /* 同上：显式像素列宽不能成为不可收缩的最小内容宽 */
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
}
.modal-grid {
    gap: 3px;
    justify-content: start;
    max-width: none;
    overflow: visible;
}
.modal-months,
.modal-grid {
    justify-self: start;
}
.heatmap-cell {
    position: relative;
    /* 宽高都由 gridStyle 下发的行/列像素值决定（正方形）。
       不要再写 width:100% / aspect-ratio —— 那会和显式行高打架，
       在容器无明确高度时算不出尺寸，格子塌成 0（整片白带的成因）。

       底色用 --text-dim 混出中性灰，而不是 --card-2：
       card-2 在浅色主题里接近纯白，和容器底同色 → 格子完全看不见，
       只剩缝隙的几条线（用户连续两轮反馈「谁和谁都分不清」「白成一大片」就是这个）。
       text-dim 在浅色主题是深灰、深色主题是浅灰，混 22% 后两个主题都可见且不刺眼。 */
    border-radius: 2px;
    border: 0;
    padding: 0;
    background: color-mix(in srgb, var(--text-dim) 22%, transparent);
    transform-origin: center;
    transition:
        background-color var(--motion-fast) var(--ease-out),
        transform var(--motion-fast) var(--ease-out),
        border-radius var(--motion-fast) var(--ease-out);
}
.heatmap-cell:not(.future):not(.heatmap-skeleton):hover {
    transform: scale(1.12);
    border-radius: 3px;
}
.modal-grid .heatmap-cell:not(:disabled):hover {
    transform: scale(1.2);
}
.heatmap-grid-button[aria-busy="true"] .heatmap-cell {
    aspect-ratio: 1;
}
.heatmap-skeleton {
    pointer-events: none;
    animation: heatmap-skeleton-pulse 1.2s var(--ease-out) infinite;
}
.heatmap-skeleton:nth-child(n + 81) {
    animation: none;
}
:global(html[data-motion='reduced']) .heatmap-card,
:global(html[data-motion='reduced']) .heatmap-cell {
    transition: none;
}
:global(html[data-motion='reduced']) .heatmap-cell:hover {
    transform: none;
}
@media (prefers-reduced-motion: reduce) {
    .heatmap-card,
    .heatmap-cell {
        transition: none;
    }
    .heatmap-cell:hover {
        transform: none;
    }
}
.heatmap-cell.level-1 {
    background: color-mix(in srgb, var(--accent) 30%, transparent);
}
.heatmap-cell.level-2 {
    background: color-mix(in srgb, var(--accent) 52%, transparent);
}
.heatmap-cell.level-3 {
    background: color-mix(in srgb, var(--accent) 76%, transparent);
}
.heatmap-cell.level-4 {
    background: var(--accent-deep);
}
.heatmap-cell.future {
    /* 未来日期完全不占视觉：不是「浅灰」而是彻底空掉，避免和「当天没启动」混淆 */
    background: transparent;
    pointer-events: none;
}
.heatmap-cell:not(.future):hover {
    /* 只在**指针所在那一格**显示描边，不动底色。
       之前写了 background 混色：card-2 本身接近白，混出来就是纯白，
       鼠标扫过整片都变白（用户实测「所有都会直接白成一大片」）。
       描边不改变格子底色，视觉上只有被指的那一格亮起来。 */
    outline: 1.5px solid var(--accent);
    outline-offset: -0.5px;
    /* 确保描边画在格子之上，不被相邻格子遮住 */
    position: relative;
    z-index: 1;
}
.heatmap-cell.selected {
    /* 选中态比 hover 更重一档，避免两者混淆 */
    outline: 2px solid var(--accent-deep);
    position: relative;
    z-index: 1;
}
.heatmap-detail {
    margin: 0;
    min-height: 1.2em;
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-dim);
}
.heatmap-error-note {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-2);
}
.heatmap-modal {
    width: min(920px, calc(100vw - 48px));
}
.heatmap-modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
}
.heatmap-modal-nav {
    display: flex;
    gap: var(--space-2);
}
.heatmap-stats {
    display: flex;
    gap: var(--space-4);
    flex-wrap: wrap;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-dim);
}
.heatmap-stats strong {
    color: var(--text);
}
.heatmap-modal-scroll {
    overflow-x: auto;
    display: grid;
    gap: var(--space-2);
    min-width: 0;
    max-width: 100%;
    padding-bottom: var(--space-1);
}
.heatmap-legend {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    font-size: 12px;
    color: var(--text-dim);
}
.heatmap-legend .heatmap-cell {
    width: 12px;
    height: 12px;
    flex: none;
}
.heatmap-legend-note {
    margin-left: var(--space-2);
}
@keyframes heatmap-skeleton-pulse {
    50% {
        opacity: 0.45;
    }
}
@media (prefers-reduced-motion: reduce) {
    .heatmap-skeleton {
        animation: none;
    }
}
html[data-motion="reduced"] .heatmap-skeleton {
    animation: none;
}
</style>
