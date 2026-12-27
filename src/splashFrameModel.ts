/**
 * 骨架启动动画的时间表（纯数据，不碰 DOM）。
 *
 * 设计约束：先出现整个启动器窗口的“框架”，再把品牌、搜索、主视觉、继续玩、
 * 3D 皮肤位、底栏胶囊和启动按钮逐块放进各自已经占好的槽位里。
 * 每个元素在未出现时就已经占据最终布局的尺寸与坐标，出现只做透明度/轻微位移，
 * 所以加载中与加载完成后位置完全一致，交接主界面时只需原地淡出。
 */
export interface FrameStep {
    id: string;
    at: number;
}

/** 所有会被逐块点亮的元素分组；与 BootSkeleton.vue 里的 data-g 一一对应。 */
export const FRAME_TIMELINE: readonly FrameStep[] = [
    { id: 'brand', at: 60 },
    { id: 'search', at: 140 },
    { id: 'actions', at: 210 },
    { id: 'hero-surface', at: 420 },
    { id: 'hero-ico', at: 520 },
    { id: 'hero-text', at: 585 },
    { id: 'hero-actions', at: 670 },
    { id: 'recent-surface', at: 800 },
    { id: 'recent-cards', at: 885 },
    { id: 'skin-surface', at: 1010 },
    { id: 'skin-model', at: 1125 },
    { id: 'skin-account', at: 1190 },
    { id: 'skin-pills', at: 1250 },
    { id: 'dock-frame', at: 1365 },
    { id: 'dock-items', at: 1425 },
    { id: 'launch', at: 1605 }
];

/** 3D 皮肤卡：真实皮肤按 1×1 像素方块从脚底往头顶逐层搭起的时长（从 skin-model 分组点亮后开始）。 */
export const SKIN_BUILD_START_DELAY_MS = 60;
export const SKIN_BUILD_MS = 1100;

/** 动画装配完成、允许交接主界面的最早时刻（等方块搭到头顶、切回真实皮肤后再稳定一拍）。 */
export const FRAME_ASSEMBLED_AT = 2460;

/** 交接时骨架原地淡出的时长；主界面就在正下方同一矩形里。 */
export const FRAME_FADE_MS = 240;
export const FRAME_FADE_REDUCED_MS = 40;
/** 主界面未就绪时骨架继续呼吸，超过这个时间就不再跑 rAF，省电。 */
export const FRAME_HOLD_SETTLE_MS = 900;

/** 返回 elapsed 毫秒时已经可以点亮的元素分组。 */
export function groupsDue(elapsed: number, timeline: readonly FrameStep[] = FRAME_TIMELINE): string[] {
    const t = Number.isFinite(elapsed) ? Math.max(0, elapsed) : 0;
    return timeline.filter((step) => t >= step.at).map((step) => step.id);
}

/** 下一次有分组到期的时刻；都到齐后返回 null。 */
export function nextGroupAt(
    elapsed: number,
    timeline: readonly FrameStep[] = FRAME_TIMELINE
): number | null {
    const t = Number.isFinite(elapsed) ? Math.max(0, elapsed) : 0;
    for (const step of timeline) {
        if (step.at > t) return step.at;
    }
    return null;
}

/** 交接淡出时长：尊重系统/设置的减少动态效果。 */
export function revealFadeMs(reducedMotion: boolean): number {
    return reducedMotion ? FRAME_FADE_REDUCED_MS : FRAME_FADE_MS;
}