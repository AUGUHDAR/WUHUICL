/**
 * 同元素页面切换（共享元素过渡）。
 *
 * 用法：在切页前调用 beginSharedTransition(源元素, { key, ... })，
 * 目标页里给对应元素加 data-shared-target="<key>"。
 * 旧页面退场期间源元素先轻微抬起，等目标出现后幽灵层飞向目标并落位，
 * 目标本身在落位瞬间淡入。减少动态时直接跳过，不影响 navigation 本身。
 */

export interface SharedSpec {
    key: string;
    kind: 'icon' | 'panel';
    /** kind=icon 时显示的图片 */
    src?: string;
    /** 源元素圆角（px） */
    radius?: number;
    /** kind=icon 时源图标的底色 */
    bg?: string;
}

interface Pending {
    spec: SharedSpec;
    ghost: HTMLElement;
    rect: { x: number; y: number; w: number; h: number };
    raf: number;
    timer: number;
    target: HTMLElement | null;
}

let pending: Pending | null = null;

export function motionReduced(): boolean {
    if (typeof document === 'undefined') return false;
    if (document.documentElement.dataset.motion === 'reduced') return true;
    return typeof window.matchMedia === 'function'
        && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

function restoreTarget(p: Pending) {
    const t = p.target;
    if (!t) return;
    t.style.removeProperty('opacity');
    t.style.removeProperty('transition');
}

function disposeGhost(ghost: HTMLElement) {
    try {
        const fade = ghost.animate([{ opacity: 1 }, { opacity: 0 }], {
            duration: 130,
            easing: 'ease-in',
            fill: 'forwards'
        });
        fade.onfinish = () => ghost.remove();
        window.setTimeout(() => ghost.remove(), 220);
    } catch {
        ghost.remove();
    }
}

function cancelPending(animateOut: boolean) {
    if (!pending) return;
    const p = pending;
    pending = null;
    cancelAnimationFrame(p.raf);
    window.clearTimeout(p.timer);
    restoreTarget(p);
    if (animateOut) disposeGhost(p.ghost);
    else p.ghost.remove();
}

function buildGhost(spec: SharedSpec): HTMLElement {
    const ghost = document.createElement('div');
    ghost.className = `ui-shared-ghost ui-shared-${spec.kind}`;
    ghost.setAttribute('aria-hidden', 'true');
    if (spec.kind === 'icon') {
        const img = document.createElement('img');
        img.alt = '';
        if (spec.src) img.src = spec.src;
        ghost.appendChild(img);
        ghost.style.background = spec.bg || 'rgba(255,255,255,.16)';
    } else {
        const glow = document.createElement('span');
        glow.className = 'ui-shared-glow';
        ghost.appendChild(glow);
    }
    return ghost;
}

function flyTo(p: Pending, target: HTMLElement) {
    const tr = target.getBoundingClientRect();
    if (tr.width < 2 || tr.height < 2) return false;

    const ghost = p.ghost;
    const { x: sx, y: sy, w: sw, h: sh } = p.rect;
    const { x: tx, y: ty, w: tw, h: th } = { x: tr.left, y: tr.top, w: tr.width, h: tr.height };
    const spec = p.spec;
    const sR = spec.radius ?? 14;
    const computedRadius = parseFloat(getComputedStyle(target).borderRadius);
    const tR = Number.isFinite(computedRadius) && computedRadius > 0 ? computedRadius : sR;

    p.target = target;
    target.style.transition = 'none';
    target.style.opacity = '0';

    ghost.getAnimations().forEach((a) => a.cancel());
    ghost.style.left = '0';
    ghost.style.top = '0';
    ghost.style.width = `${tw}px`;
    ghost.style.height = `${th}px`;
    ghost.style.transformOrigin = '0 0';

    const startScaleX = (sw / tw) * 1.035;
    const startScaleY = (sh / th) * 1.035;
    const startX = sx - (sw * 0.035) / 2;
    const startY = sy - (sh * 0.035) / 2;
    const fromRadius = Math.min((sR * tw) / sw, 96);
    const from = `translate3d(${startX}px, ${startY}px, 0) scale(${startScaleX}, ${startScaleY})`;
    const to = `translate3d(${tx}px, ${ty}px, 0) scale(1)`;
    const overshoot = `translate3d(${tx}px, ${ty}px, 0) scale(1.018)`;

    ghost.style.transform = from;
    ghost.style.borderRadius = `${fromRadius}px`;

    const finish = () => {
        if (pending !== p) return;
        pending = null;
        window.clearTimeout(p.timer);
        restoreTarget(p);
        ghost.remove();
        try {
            target.animate([{ opacity: 0 }, { opacity: 1 }], {
                duration: 150,
                easing: 'cubic-bezier(.22, 1, .36, 1)'
            });
        } catch {
            /* 动画不可用时目标已恢复 opacity，无副作用 */
        }
    };

    try {
        const anim = ghost.animate(
            [
                { transform: from, borderRadius: `${fromRadius}px`, boxShadow: '0 14px 34px rgba(23,27,25,.24)' },
                { transform: overshoot, borderRadius: `${tR}px`, boxShadow: '0 16px 36px rgba(23,27,25,.18)', offset: 0.72 },
                { transform: to, borderRadius: `${tR}px`, boxShadow: '0 4px 12px rgba(23,27,25,.08)' }
            ],
            { duration: 430, easing: 'cubic-bezier(.28,.86,.24,1)', fill: 'forwards' }
        );
        anim.onfinish = finish;
        anim.oncancel = () => { if (pending === p) finish(); };
    } catch {
        finish();
    }
    return true;
}

/**
 * 在把 store.currentView 改成目标页之前调用。
 * 传 null / 减少动态模式下直接返回，导航仍照常走。
 */
export function beginSharedTransition(
    source: Element | null | undefined,
    spec: SharedSpec
): void {
    if (motionReduced()) return;
    if (!(source instanceof HTMLElement)) return;
    const r = source.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return;
    if (typeof document === 'undefined' || !document.body) return;

    cancelPending(false);

    const ghost = buildGhost(spec);
    ghost.style.left = '0';
    ghost.style.top = '0';
    ghost.style.width = `${r.width}px`;
    ghost.style.height = `${r.height}px`;
    ghost.style.borderRadius = `${spec.radius ?? 14}px`;
    ghost.style.transform = `translate3d(${r.left}px, ${r.top}px, 0)`;
    ghost.style.transformOrigin = '0 0';
    document.body.appendChild(ghost);

    // 旧页退场期间先轻轻抬起并放大阴影，给“被拿起”的触感
    try {
        ghost.animate(
            [
                { transform: `translate3d(${r.left}px, ${r.top}px, 0) scale(1)`, boxShadow: '0 6px 16px rgba(23,27,25,.12)' },
                { transform: `translate3d(${r.left}px, ${r.top}px, 0) scale(1.035)`, boxShadow: '0 14px 34px rgba(23,27,25,.24)' }
            ],
            { duration: 160, easing: 'cubic-bezier(.22,1,.36,1)', fill: 'forwards' }
        );
    } catch {
        /* ignore */
    }

    const p: Pending = {
        spec,
        ghost,
        rect: { x: r.left, y: r.top, w: r.width, h: r.height },
        raf: 0,
        timer: 0,
        target: null
    };
    pending = p;

    const startedAt = performance.now();
    const selector = `[data-shared-target="${spec.key}"]`;

    const cleanupLater = () => {
        if (pending !== p) return;
        pending = null;
        window.clearTimeout(p.timer);
        disposeGhost(ghost);
    };

    const tick = () => {
        if (pending !== p) return;
        // 目标页如果直接打开了模态弹窗（例如皮肤编辑器、确认框），立即收掉幽灵层，绝不盖在弹窗上
        if (document.querySelector('.skin-editor-mask, .modal-mask, .ud-mask, .cm-detail-mask')) {
            cleanupLater();
            return;
        }
        const target = document.querySelector<HTMLElement>(selector);
        if (target && target !== source) {
            const rect = target.getBoundingClientRect();
            if (rect.width >= 2 && rect.height >= 2) {
                if (flyTo(p, target)) return;
            }
        }
        if (performance.now() - startedAt > 900) {
            cleanupLater();
            return;
        }
        p.raf = requestAnimationFrame(tick);
    };
    p.raf = requestAnimationFrame(tick);
    p.timer = window.setTimeout(cleanupLater, 1400);
}

/** 路由意外切换 / 页面卸载时调用，保证幽灵层不残留、被隐藏的目标恢复可见 */
export function cancelSharedTransition(): void {
    cancelPending(false);
}