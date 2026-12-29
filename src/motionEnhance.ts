/**
 * 全站分段标签的滑动高亮胶囊。
 * 不需要逐个改页面：监听 DOM 后给所有 .pg-tabs / .st-tabs 注入一层 .ui-tab-pill，
 * 跟随 button.on 的位置滑动；横向（.pg-tabs）和竖向（.st-tabs）都适用。
 *
 * 用 getBoundingClientRect 的宽高而不是 offsetWidth/offsetHeight：页面入场缩放期间两者
 * 会短暂不一致；并在入场/字体加载/尺寸变化后延迟复测，修掉选中框偏移或贴边。
 */

const HOST_SELECTOR = '.pg-tabs, .st-tabs';

interface HostState {
    pill: HTMLElement;
    ready: boolean;
    activeEl: HTMLElement | null;
    resizeObserver: ResizeObserver | null;
    timers: ReturnType<typeof setTimeout>[];
    lifecycle: ReturnType<typeof setTimeout>[];
}

const states = new WeakMap<HTMLElement, HostState>();
let scheduled = 0;
let installed = false;

function measure(host: HTMLElement, state: HostState) {
    const active = host.querySelector<HTMLElement>(
        ':scope > button.on, :scope > button.active, :scope > [aria-selected="true"]'
    );
    const pill = state.pill;
    if (!active) {
        pill.style.opacity = '0';
        return;
    }
    const hr = host.getBoundingClientRect();
    const ar = active.getBoundingClientRect();
    const w = ar.width;
    const h = ar.height;
    if (w < 2 || h < 2 || ar.bottom <= hr.top + 0.5 || ar.top >= hr.bottom - 0.5) {
        pill.style.opacity = '0';
        return;
    }
    const x = ar.left - hr.left - host.clientLeft;
    const y = ar.top - hr.top - host.clientTop;
    pill.style.width = `${w}px`;
    pill.style.height = `${h}px`;
    pill.style.transform = `translate3d(${x}px, ${y}px, 0)`;
    pill.style.opacity = '1';
    if (!state.ready) {
        state.ready = true;
        requestAnimationFrame(() => pill.classList.add('ready'));
    }
}

function scheduleRemeasure(host: HTMLElement, state: HostState, delays: number[]) {
    state.lifecycle.forEach((timer) => clearTimeout(timer));
    state.lifecycle = delays.map((delay) =>
        setTimeout(() => {
            measure(host, state);
        }, delay)
    );
}

function updateRangeFill(input: HTMLInputElement) {
    const min = Number(input.min || 0);
    const max = Number(input.max ?? 100);
    const value = Number(input.value || min);
    const pct = max > min ? ((value - min) / (max - min)) * 100 : 0;
    input.style.setProperty('--fill', `${Math.max(0, Math.min(100, pct))}%`);
}

function enhanceRanges() {
    // 竖向切层滑块（投影 3D 工坊左侧 Y 轴）自己绘制竖向轨道，不能套横向统一滑块样式
    document.querySelectorAll<HTMLInputElement>('input[type="range"]:not(.schematic-layer-slider):not([data-range-custom])').forEach((input) => {
        if (!input.classList.contains('ui-range')) {
            input.classList.add('ui-range');
            input.addEventListener('input', () => updateRangeFill(input));
            input.addEventListener('change', () => updateRangeFill(input));
            input.addEventListener('focus', () => setTimeout(() => updateRangeFill(input), 0));
        }
        updateRangeFill(input);
    });
}

function watchHost(host: HTMLElement, state: HostState, active: HTMLElement | null) {
    if (!state.resizeObserver) {
        if (typeof ResizeObserver === 'undefined') return;
        state.resizeObserver = new ResizeObserver(() => {
            measure(host, state);
        });
        state.resizeObserver.observe(host);
    }
    if (active !== state.activeEl) {
        state.activeEl = active;
        if (active) state.resizeObserver?.observe(active);
    }
}

function ensureHosts() {
    scheduled = 0;
    if (typeof document === 'undefined') return;
    enhanceRanges();
    document.querySelectorAll<HTMLElement>(HOST_SELECTOR).forEach((host) => {
        let state = states.get(host);
        let pill = host.querySelector<HTMLElement>(':scope > .ui-tab-pill');
        if (!pill) {
            pill = document.createElement('span');
            pill.className = 'ui-tab-pill';
            pill.setAttribute('aria-hidden', 'true');
            host.prepend(pill);
            host.classList.add('ui-tab-host');
        }
        if (!state) {
            state = { pill, ready: false, activeEl: null, resizeObserver: null, timers: [], lifecycle: [] };
            states.set(host, state);
        }
        state.pill = pill;
        measure(host, state);
        const active = host.querySelector<HTMLElement>(
            ':scope > button.on, :scope > button.active, :scope > [aria-selected="true"]'
        );
        watchHost(host, state, active);
        // 页面入场缩放、hover 位移与字体回退都会让首次测量偏移；在关键时点复测落定
        scheduleRemeasure(host, state, [120, 320, 680]);
    });
}

export function refreshTabPills() {
    if (scheduled) return;
    scheduled = requestAnimationFrame(ensureHosts);
}

export function installMotionEnhance() {
    if (installed || typeof document === 'undefined') return;
    installed = true;
    refreshTabPills();

    const observer = new MutationObserver(() => {
        // 自己注入 pill 会触发一次 class 变化，ensureHosts 幂等，不会循环
        refreshTabPills();
    });
    observer.observe(document.body, {
        childList: true,
        subtree: true,
        attributes: true,
        attributeFilter: ['class', 'aria-selected']
    });

    window.addEventListener('resize', refreshTabPills);
    window.addEventListener('load', refreshTabPills);
    document.addEventListener('click', (event) => {
        const target = event.target as Element | null;
        if (target && typeof target.closest === 'function' && target.closest(HOST_SELECTOR)) {
            // 等 Vue 把 .on 类切完后再量一次
            refreshTabPills();
            requestAnimationFrame(refreshTabPills);
        }
    }, true);
    if (document.fonts && typeof document.fonts.ready?.then === 'function') {
        void document.fonts.ready.then(() => refreshTabPills());
    }
    // 页面入场动画/抽屉动画结束时再量一次
    document.addEventListener('animationend', (event) => {
        const target = event.target as Element | null;
        if (target && typeof target.closest === 'function' && target.closest('.pg')) refreshTabPills();
    }, true);
}