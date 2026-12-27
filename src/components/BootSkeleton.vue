<script setup lang="ts">
/**
 * 启动骨架覆盖层：渲染在主窗口内、真实 UI 的正上方。
 * 同一窗口、同一视口、同一套布局坐标 → 加载前/加载后位置逐像素一致；
 * 主界面在下方照常初始化，覆盖层按时间表逐块把元素放进槽位，最后原地淡出。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import appIcon from '../../app-icon-1024.png';
import BootSkinVine from './BootSkinVine.vue';
import { ROUTE_ICONS, dockDisplayMode, normalizeDockKeys, routeLabel } from '../uiRoutes';
import {
    FRAME_ASSEMBLED_AT,
    groupsDue,
    revealFadeMs
} from '../splashFrameModel';

const props = withDefaults(
    defineProps<{
        /** 底部 Dock 页面顺序（设置里的 ui.dock）；缺省走默认五项 */
        dock?: unknown;
        reducedMotion?: boolean;
        /** 窗口已经在屏幕上显示后再开始时间表：先让人看到空框架，再逐块添加 */
        start?: boolean;
        /** 主界面已就绪：原地淡出交接 */
        reveal?: boolean;
    }>(),
    { reducedMotion: false, start: false, reveal: false }
);
const emit = defineEmits<{
    (e: 'assembled'): void;
    (e: 'done'): void;
}>();

const appVersion = __APP_VERSION__;
const root = ref<HTMLElement | null>(null);
const navEl = ref<HTMLElement | null>(null);
const indicatorEl = ref<HTMLElement | null>(null);

const prefersReduced = ref(
    typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches
);
const reduced = computed(() => props.reducedMotion === true || prefersReduced.value);
const revealing = ref(false);

const dockKeys = computed(() => normalizeDockKeys(props.dock));
const compact = computed(() => dockDisplayMode(dockKeys.value.length) === 'icon');
const navKeys = computed(() => [...dockKeys.value, '__more']);

function labelOf(key: string): string {
    return key === '__more' ? '更多' : routeLabel(key);
}

/* 活跃胶囊的位置在布局后测量；不参与入场动画，但保持与主界面一致。 */
function layoutDock() {
    if (!navEl.value || !indicatorEl.value) return;
    const active = navEl.value.querySelector<HTMLElement>('.md-item.active');
    if (!active) {
        indicatorEl.value.style.opacity = '0';
        return;
    }
    indicatorEl.value.style.width = `${active.offsetWidth}px`;
    indicatorEl.value.style.left = `${active.offsetLeft}px`;
}

let started = false;
let startTime = 0;
let raf = 0;
let assembled = false;
let revealTimer = 0;
let vineFallbackTimer = 0;
/** 3D 皮肤卡开始按像素方块从脚底往头顶搭建；等它搭完（grown）后才允许交接 */
const skinVineGrow = ref(false);
const vineDone = ref(false);

function elements(): HTMLElement[] {
    return [...(root.value?.querySelectorAll<HTMLElement>('[data-g]') ?? [])];
}

function requestVineGrow() {
    if (skinVineGrow.value) return;
    skinVineGrow.value = true;
    window.clearTimeout(vineFallbackTimer);
    // 兜底：3D 组件异常时也不让启动卡在皮肤方块阶段
    vineFallbackTimer = window.setTimeout(() => {
        vineDone.value = true;
    }, 2400);
}

function turnOn(id: string) {
    for (const el of root.value?.querySelectorAll<HTMLElement>(`[data-g="${id}"]`) ?? []) {
        el.classList.add('is-on');
    }
    if (id === 'skin-model') requestVineGrow();
}

function applyElapsed(elapsed: number) {
    for (const id of groupsDue(elapsed)) turnOn(id);
    if (!assembled && elapsed >= FRAME_ASSEMBLED_AT && vineDone.value) {
        assembled = true;
        emit('assembled');
    }
}

function onVineGrown() {
    window.clearTimeout(vineFallbackTimer);
    vineDone.value = true;
    if (!started || assembled || reduced.value) return;
    applyElapsed(performance.now() - startTime);
}

function tick(now: number) {
    if (!started || revealing.value) return;
    applyElapsed(now - startTime);
    if (!assembled) raf = requestAnimationFrame(tick);
}

function beginTimeline() {
    if (started) return;
    started = true;
    startTime = performance.now();
    if (reduced.value) {
        for (const el of elements()) el.classList.add('is-on');
        requestVineGrow();
        vineDone.value = true;
        window.clearTimeout(vineFallbackTimer);
        applyElapsed(FRAME_ASSEMBLED_AT);
        return;
    }
    raf = requestAnimationFrame(tick);
}

function reveal() {
    if (revealing.value) return;
    revealing.value = true;
    revealTimer = window.setTimeout(() => emit('done'), revealFadeMs(reduced.value) + 30);
}

watch(
    () => props.start,
    (value) => {
        if (value) beginTimeline();
    },
    { immediate: true }
);
watch(
    () => props.reveal,
    (value) => {
        if (value) reveal();
    },
    { immediate: true }
);
watch(
    () => [reduced.value, props.start] as const,
    ([isReduced, isStarted]) => {
        if (isReduced && isStarted && started && !assembled) {
            cancelAnimationFrame(raf);
            for (const el of elements()) el.classList.add('is-on');
            requestVineGrow();
            vineDone.value = true;
            window.clearTimeout(vineFallbackTimer);
            applyElapsed(FRAME_ASSEMBLED_AT);
        }
    }
);
watch(
    navKeys,
    async () => {
        await nextTick();
        layoutDock();
    },
    { flush: 'post' }
);

function onResize() {
    layoutDock();
}

onMounted(async () => {
    await nextTick();
    layoutDock();
    window.addEventListener('resize', onResize);
});

onBeforeUnmount(() => {
    cancelAnimationFrame(raf);
    window.clearTimeout(revealTimer);
    window.clearTimeout(vineFallbackTimer);
    window.removeEventListener('resize', onResize);
});
</script>

<template>
    <div
        ref="root"
        class="boot-skel"
        :class="{ 'is-reduced': reduced, 'is-revealing': revealing }"
        aria-hidden="true"
    >
        <div class="app">
            <header class="topbar">
                <div class="topbar-spacer">
                    <div class="modern-brand" data-g="brand">
                        <img :src="appIcon" alt="" />
                        <b>WUHUICL</b>
                        <span>v{{ appVersion }}</span>
                    </div>
                </div>
                <div class="tp-search" data-g="search">
                    <svg
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                    >
                        <circle cx="11" cy="11" r="7" />
                        <path d="m20 20-3.2-3.2" />
                    </svg>
                    <span>搜索页面或版本</span>
                    <kbd>Ctrl K</kbd>
                </div>
                <div class="top-actions" data-g="actions">
                    <span class="top-icon-btn tb-act" style="--d: 0ms">
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="1.9"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                        >
                            <path d="M12 4v11m0 0-4-4m4 4 4-4" />
                            <path d="M5 19h14" />
                        </svg>
                    </span>
                    <span class="top-icon-btn tb-act" style="--d: 26ms">
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="1.9"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                        >
                            <path d="M12 19V8m0 0-4 4m4-4 4 4" />
                            <path d="M5 5h14" />
                        </svg>
                    </span>
                    <span class="top-icon-btn tb-act" style="--d: 52ms">
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="1.9"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                        >
                            <circle cx="12" cy="12" r="8.5" />
                            <path d="M12 7.5V12l3 1.8" />
                        </svg>
                    </span>
                    <span class="top-icon-btn tb-act" style="--d: 78ms">
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="1.9"
                            stroke-linecap="round"
                            stroke-linejoin="round"
                        >
                            <path d="M6.5 17V11a5.5 5.5 0 0 1 11 0v6l1.5 2H5Z" />
                            <path d="M10 20a2.2 2.2 0 0 0 4 0" />
                        </svg>
                    </span>
                    <span class="win-btn tb-act" style="--d: 104ms">
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="1.9"
                            stroke-linecap="round"
                        >
                            <path d="M5 12h14" />
                        </svg>
                    </span>
                    <span class="win-btn tb-act" style="--d: 130ms">
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="1.9"
                            stroke-linecap="round"
                        >
                            <rect x="6" y="6" width="12" height="12" rx="1.5" />
                        </svg>
                    </span>
                    <span class="win-btn tb-act" style="--d: 156ms">
                        <svg
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="1.9"
                            stroke-linecap="round"
                        >
                            <path d="M6 6l12 12M18 6 6 18" />
                        </svg>
                    </span>
                </div>
            </header>

            <main class="content">
                <div class="mh">
                    <section class="mh-hero">
                        <div class="hero-fill" data-g="hero-surface">
                            <div class="hero-glow"></div>
                            <div class="mh-hero-shade"></div>
                        </div>
                        <div class="mh-bg-switch el" data-g="hero-surface" style="--d: 220ms">
                            <svg
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="2"
                                stroke-linecap="round"
                                stroke-linejoin="round"
                            >
                                <rect x="3" y="4" width="18" height="16" rx="3" />
                                <circle cx="8.5" cy="9.5" r="1.5" />
                                <path d="m4 17 5-4 4 3 3-2 4 3" />
                            </svg>
                            <span>1/3</span>
                        </div>
                        <div class="mh-hero-main">
                            <div class="mh-hero-top">
                                <div class="mh-hero-ico el" data-g="hero-ico">
                                    <svg viewBox="0 0 48 48" aria-hidden="true">
                                        <path d="M24 5 41 13.5 24 22 7 13.5Z" fill="#7fbf6a" />
                                        <path d="M7 13.5 24 22v21L7 35.5Z" fill="#8d5f3f" />
                                        <path d="M41 13.5 24 22v21l17-8.5Z" fill="#6f4a32" />
                                        <path d="M7 13.5 24 22v5.5L7 19Z" fill="#69a956" />
                                        <path d="M41 13.5 24 22v5.5l17-8.5Z" fill="#5b9949" />
                                    </svg>
                                </div>
                                <div class="mh-hero-text el" data-g="hero-text" style="--d: 30ms">
                                    <span class="mh-kicker">当前版本</span>
                                    <div class="hero-name-bar sk-shimmer"></div>
                                    <div class="mh-hero-meta">
                                        <span class="sk-line sk-shimmer" style="width: 94px"></span
                                        ><i></i>
                                        <span class="sk-line sk-shimmer" style="width: 56px"></span>
                                    </div>
                                </div>
                            </div>
                            <div class="mh-hero-actions el" data-g="hero-actions">
                                <button class="mh-btn primary" type="button" tabindex="-1">
                                    <svg
                                        viewBox="0 0 24 24"
                                        fill="none"
                                        stroke="currentColor"
                                        stroke-width="2"
                                        stroke-linecap="round"
                                        stroke-linejoin="round"
                                    >
                                        <path d="M4 7h16M4 12h16M4 17h10" />
                                    </svg>
                                    切换版本
                                </button>
                                <button class="mh-btn" type="button" tabindex="-1">版本设置</button>
                            </div>
                        </div>
                    </section>

                    <section class="mh-recent" data-g="recent-surface">
                        <div class="mh-sec-head">
                            <h2>继续玩</h2>
                            <button type="button" tabindex="-1">管理版本</button>
                        </div>
                        <div class="mh-recent-row">
                            <div
                                v-for="i in 4"
                                :key="i"
                                class="mh-rec el"
                                data-g="recent-cards"
                                :style="{ '--d': `${(i - 1) * 55}ms` }"
                            >
                                <span class="rec-ico sk-shimmer"></span>
                                <span class="mh-rec-main">
                                    <b class="sk-bar b1 sk-shimmer"></b>
                                    <small class="sk-bar b2 sk-shimmer"></small>
                                </span>
                            </div>
                        </div>
                    </section>

                    <section class="mh-skin">
                        <div class="skin-fill" data-g="skin-surface">
                            <div class="mh-skin-glow"></div>
                        </div>
                        <BootSkinVine
                            data-g="skin-model"
                            :grow="skinVineGrow"
                            :reduced-motion="reduced"
                            @grown="onVineGrown"
                        />
                        <div class="mh-account el" data-g="skin-account">
                            <span class="acc-dot sk-shimmer"></span>
                            <span class="acc-bar sk-shimmer"></span>
                        </div>
                        <div class="mh-skin-pills el" data-g="skin-pills">
                            <button type="button" tabindex="-1">换肤</button>
                            <button type="button" tabindex="-1">编辑</button>
                        </div>
                    </section>
                </div>
            </main>

            <div class="md-layer">
                <nav class="md-dock" :class="{ many: compact }" data-g="dock-frame">
                    <div ref="navEl" class="md-nav" data-g="dock-items">
                        <span ref="indicatorEl" class="md-indicator" aria-hidden="true"></span>
                        <span
                            v-for="(key, index) in navKeys"
                            :key="key"
                            class="md-item"
                            :class="{ active: key === 'home' }"
                            :style="{ '--d': `${index * 32}ms` }"
                        >
                            <svg
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                stroke-width="2"
                                stroke-linecap="round"
                                stroke-linejoin="round"
                                v-html="ROUTE_ICONS[key] ?? ROUTE_ICONS.more"
                            ></svg>
                            <span>{{ labelOf(key) }}</span>
                        </span>
                    </div>
                    <div class="md-launch-wrap">
                        <button class="md-launch el" data-g="launch" type="button" tabindex="-1">
                            <svg viewBox="0 0 24 24" fill="currentColor" stroke="none">
                                <path d="M8 5.5v13l11-6.5Z" />
                            </svg>
                            <span>启动</span>
                        </button>
                    </div>
                </nav>
            </div>
        </div>
    </div>
</template>

<style scoped src="../bootSkeleton.css"></style>