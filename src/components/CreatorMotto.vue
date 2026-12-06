<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';

import { store } from '../store';
import { topbarMottoText } from '@shared/types';
import { useMotion } from '../motion';
const { decorativeActive } = useMotion();
watch(decorativeActive, reset);
const props = defineProps<{ disabled?: boolean }>();
/** 文案来自设置（设置页可改）；留空时回落内置默认句 */
const sentence = computed(() => topbarMottoText(store.settings?.topbarMotto));
/**
 * 强调字：默认句里高亮"玩家"两字。自定义文案里出现这两个字时同样高亮，
 * 没有就整行不上色——写死两个字会让自定义文案一处高亮都不剩。
 */
const accentChars = new Set(['玩', '家']);
const host = ref<HTMLElement>();
let slots: HTMLElement[] = [],
    glyphs: HTMLElement[] = [];
let centers: Array<{ x: number; y: number }> = [];
let frame = 0,
    pointer: { x: number; y: number } | undefined;
let observer: ResizeObserver | undefined;
let reduced: MediaQueryList | undefined;

function measure() {
    centers = slots.map((slot) => {
        const r = slot.getBoundingClientRect();
        return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    });
}
/** 重新收集逐字节点并测量：文案或字号变化后旧的 DOM 引用会整体失效 */
function collect() {
    if (!host.value) return;
    slots = [...host.value.querySelectorAll<HTMLElement>('.motto-slot')];
    glyphs = [...host.value.querySelectorAll<HTMLElement>('.motto-glyph')];
    measure();
}
function reset() {
    cancelAnimationFrame(frame);
    frame = 0;
    pointer = undefined;
    for (const glyph of glyphs) glyph.style.transform = '';
}
function move(event: PointerEvent) {
    if (
        props.disabled ||
        !decorativeActive.value ||
        reduced?.matches ||
        event.pointerType === 'touch'
    )
        return;
    pointer = { x: event.clientX, y: event.clientY };
    if (frame) return;
    frame = requestAnimationFrame(() => {
        frame = 0;
        if (!pointer) return;
        glyphs.forEach((glyph, i) => {
            const c = centers[i];
            if (!c) return;
            const dx = c.x - pointer!.x,
                dy = c.y - pointer!.y,
                distance = Math.hypot(dx, dy);
            const force = Math.max(0, 1 - distance / 54) ** 2 * 18;
            const x = distance > 0.1 ? (dx / distance) * force : 0;
            const y = distance > 0.1 ? (dy / distance) * force : -force;
            glyph.style.transform = force
                ? `translate(${x.toFixed(2)}px, ${y.toFixed(2)}px) rotate(${(x / 7).toFixed(2)}deg)`
                : '';
        });
    });
}
function maximize() {
    if (!props.disabled) window.kamucl.send('window:maximize');
}
watch(() => props.disabled, reset);
/** 文案更新后 Vue 已换掉逐字节点，等 DOM 落地再重新收集与测量 */
watch(sentence, () => {
    reset();
    void nextTick(collect);
});
onMounted(() => {
    slots = [...host.value!.querySelectorAll<HTMLElement>('.motto-slot')];
    glyphs = [...host.value!.querySelectorAll<HTMLElement>('.motto-glyph')];
    reduced = matchMedia('(prefers-reduced-motion: reduce)');
    reduced.addEventListener('change', reset);
    observer = new ResizeObserver(() => {
        reset();
        measure();
    });
    observer.observe(host.value!);
    document.addEventListener('visibilitychange', reset);
    measure();
});
onUnmounted(() => {
    reset();
    observer?.disconnect();
    reduced?.removeEventListener('change', reset);
    document.removeEventListener('visibilitychange', reset);
});
</script>

<template>
    <div ref="host" class="creator-motto" data-ui="topbar:creator-motto">
        <span class="sr-only">{{ sentence }}</span>
        <span
            class="motto-line"
            aria-hidden="true"
            @pointerenter="measure"
            @pointermove="move"
            @pointerleave="reset"
            @pointercancel="reset"
            @dblclick="maximize"
        >
            <span v-for="(letter, index) in sentence" :key="index" class="motto-slot"
                ><span class="motto-glyph" :class="{ accent: accentChars.has(letter) }">{{
                    letter
                }}</span></span
            >
        </span>
    </div>
</template>

<style scoped>
.creator-motto {
    min-width: 0;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    container-type: inline-size;
}
.motto-line {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    white-space: nowrap;
    padding: 15px 3px;
    -webkit-app-region: no-drag;
    user-select: none;
    font-family: 'Segoe UI Variable Text', 'Microsoft YaHei', sans-serif;
    font-size: clamp(9px, 2.8cqw, 12px);
    font-weight: 500;
    letter-spacing: 0.055em;
    color: var(--text-dim);
    line-height: 1.5;
}
.motto-slot {
    display: inline-block;
}
.motto-glyph {
    display: inline-block;
    transition:
        transform 360ms cubic-bezier(0.2, 0.9, 0.25, 1.3),
        color 180ms ease;
}
.motto-line:hover .motto-glyph {
    color: var(--text);
}
.motto-glyph.accent {
    color: var(--accent-2, var(--accent));
    font-weight: 650;
}
.sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
}
@media (prefers-reduced-motion: reduce) {
    .motto-glyph {
        transform: none !important;
        transition: none;
    }
}
</style>
