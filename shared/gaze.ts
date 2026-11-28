/**
 * 开屏眼神动画：像素级换眼，不做整块位移。
 * 每只眼睛是几像素的"黑/白"小块，看一眼只是把块内的黑白像素对调，
 * 与 Minecraft 皮肤本身的表现方式一致，动作幅度最小。
 */
export interface GazeRect {
    x: number;
    y: number;
    width: number;
    height: number;
}

export interface GazeFrame {
    id: string;
    /** 左眼是否对调黑白像素 */
    left: boolean;
    /** 右眼是否对调黑白像素 */
    right: boolean;
    /** 该帧停留时长（毫秒） */
    holdMs: number;
}

export interface GazeSettings {
    version: 3;
    /** 头像内容指纹；换头像后不复用旧选区 */
    faceKey: string;
    /** 覆盖两只眼睛的矩形（相对整张头像，0..1） */
    region: GazeRect;
    frames: GazeFrame[];
    /**
     * true = 用户在编辑器里改过帧，启动时照用。
     * 不设或 false = 用默认序列，每次启动随机选看左边还是右边。
     */
    custom?: boolean;
}

export interface BootBrandGeometry {
    x: number;
    y: number;
    width: number;
    height: number;
}

export type SplashAnimationMode = 'tiles' | 'gaze';

export interface SplashBootConfig {
    mode: SplashAnimationMode;
    reducedMotion: boolean;
    faceKey: string;
    gaze: GazeSettings;
}

export interface SplashReveal {
    target: BootBrandGeometry | null;
}

/** 头像美术像素边长：内置头像 256px / 32px = 8×8 个美术像素 */
export const GAZE_ART_PIXELS = 8;
export const GAZE_FRAME_MS = 1000 / 60;
export const GAZE_FLIGHT_MS = 1400;
export const GAZE_FLIGHT_REDUCED_MS = 200;

const clamp = (value: number, min: number, max: number) =>
    Math.max(min, Math.min(max, Number.isFinite(value) ? value : min));

/**
 * 默认序列：盯着玩家 → 随机看左或看右 → 回正 → 交给归位。
 * 只看一边（每次启动随机选），比左右来回看更自然。
 * side 由调用方在启动时随机决定，编辑器里可以手动改。
 */
export function defaultGazeSettings(faceKey = '', side: 'left' | 'right' = 'left'): GazeSettings {
    const f = (id: string, left: boolean, right: boolean, holdMs: number): GazeFrame => ({
        id,
        left,
        right,
        holdMs
    });
    return {
        version: 3,
        faceKey,
        region: { x: 1 / 8, y: 5 / 8, width: 6 / 8, height: 2 / 8 },
        frames: [
            f('look', false, false, 600),
            f(side, side === 'left', side === 'right', 700),
            f('back', false, false, 500)
        ]
    };
}

/** 启动时随机挑一边（左右各 50%）。 */
export function randomGazeSide(): 'left' | 'right' {
    return Math.random() < 0.5 ? 'left' : 'right';
}

function finite(value: unknown, fallback: number): number {
    return typeof value === 'number' && Number.isFinite(value) ? value : fallback;
}

/**
 * 旧版本或损坏配置逐步回落，启动动画绝不因一帧数据坏掉而卡住。
 * 只有 version===3 的配置被采信：v1（位移帧）与 v2（重复张望序列）语义都变过，
 * 沿用旧帧会播出用户没要的节奏，所以帧一律回默认，仅保留眼睛选区。
 * 启动时传 side 可在没有用户自定义帧的情况下，随机选一边。
 */
export function normalizeGazeSettings(
    value: unknown,
    faceKey = '',
    side: 'left' | 'right' = 'left'
): GazeSettings {
    const fallback = defaultGazeSettings(faceKey, side);
    if (!value || typeof value !== 'object') return fallback;
    const raw = value as Partial<GazeSettings> & { version?: number };
    if (raw.version !== 3) {
        const legacy = (value as { region?: Partial<GazeRect> }).region;
        if (!legacy) return fallback;
        const x = clamp(finite(legacy.x, fallback.region.x), 0, 1);
        const y = clamp(finite(legacy.y, fallback.region.y), 0, 1);
        return {
            ...fallback,
            faceKey,
            region: {
                x,
                y,
                width: clamp(finite(legacy.width, fallback.region.width), 1 / 64, 1 - x),
                height: clamp(finite(legacy.height, fallback.region.height), 1 / 64, 1 - y)
            }
        };
    }
    if (raw.faceKey && faceKey && raw.faceKey !== faceKey) return fallback;
    const source = raw.region;
    let region = fallback.region;
    if (source) {
        const x = clamp(finite(source.x, region.x), 0, 1);
        const y = clamp(finite(source.y, region.y), 0, 1);
        region = {
            x,
            y,
            width: clamp(finite(source.width, region.width), 1 / 64, 1 - x),
            height: clamp(finite(source.height, region.height), 1 / 64, 1 - y)
        };
    }
    const frames = (Array.isArray(raw.frames) ? raw.frames : []).slice(0, 64).flatMap((item, index) => {
        if (!item || typeof item !== 'object') return [];
        const frame = item as Partial<GazeFrame>;
        return [{
            id: typeof frame.id === 'string' && frame.id ? frame.id.slice(0, 80) : `frame-${index + 1}`,
            left: frame.left === true,
            right: frame.right === true,
            holdMs: Math.round(clamp(finite(frame.holdMs, 260), 60, 3000))
        }];
    });
    // 用户没改过帧 → 用默认序列（本次启动随机选的边），只沿用他的眼睛选区。
    const custom = raw.custom === true && frames.length > 0;
    return { version: 3, faceKey, region, frames: custom ? frames : fallback.frames, custom };
}

export function gazeDuration(settings: GazeSettings): number {
    return settings.frames.reduce((total, frame) => total + frame.holdMs, 0);
}

/** 第 index 帧的起始时刻（时间轴、播放器、启动页共用同一时钟）。 */
export function gazeFrameStart(settings: GazeSettings, index: number): number {
    let elapsed = 0;
    for (let i = 0; i < index && i < settings.frames.length; i++) elapsed += settings.frames[i].holdMs;
    return elapsed;
}

/**
 * 眼睛位移的过渡时长：占满整帧停留时间，让眼睛一直在缓慢移动，
 * 而不是"跳一下停住"。最后一小段（15%）留给到位后静止可读。
 */
export const GAZE_EASE_RATIO = 0.85;
export const GAZE_EASE_MAX_MS = 900;
const smootherStep = (value: number) => {
    const t = clamp(value, 0, 1);
    return t * t * t * (t * (t * 6 - 15) + 10);
};

/** 取当前时刻的帧，并给出上一帧→本帧的过渡进度（0=完全在上一帧，1=已到位）。 */
export function gazeFrameAt(settings: GazeSettings, elapsedMs: number) {
    let remaining = Math.max(0, elapsedMs);
    for (let index = 0; index < settings.frames.length; index++) {
        const frame = settings.frames[index];
        if (remaining < frame.holdMs || index === settings.frames.length - 1)
            return {
                frame,
                index,
                settled: index === settings.frames.length - 1,
                // 该帧内部的已过时间，供缓动使用
                heldMs: Math.max(0, remaining),
                progress: 1
            };
        remaining -= frame.holdMs;
    }
    return { frame: settings.frames[0], index: 0, settled: true, heldMs: 0, progress: 1 };
}

/** 某一眼当前应该偏移多少（0=原位，±1=看向一侧），已按缓动平滑。 */
export function gazeEyeOffset(
    settings: GazeSettings,
    elapsedMs: number,
    side: 'left' | 'right'
): number {
    const at = gazeFrameAt(settings, elapsedMs);
    // 返回"该眼相对原位的偏移格数"：左眼看向左 = -1（向屏幕左），右眼看向右 = +1。
    const target = side === 'left' ? (at.frame.left ? -1 : 0) : at.frame.right ? 1 : 0;
    const previous = settings.frames[at.index - 1];
    const from = previous
        ? side === 'left'
            ? previous.left
                ? -1
                : 0
            : previous.right
              ? 1
              : 0
        : 0;
    if (from === target) return target;
    // 帧开始处做缓动：from → target 在 easeMs 内平滑走完
    const easeMs = Math.min(GAZE_EASE_MAX_MS, Math.max(90, at.frame.holdMs * GAZE_EASE_RATIO));
    return from + (target - from) * smootherStep(at.heldMs / easeMs);
}

/**
 * 归位飞行：从屏幕中央缩到主界面左上角头像的实际位置。
 * target 由主进程在 reveal 那一刻实测（窗口位置 + DPI + DOM 矩形），这里只做插值。
 * 时长随距离自适应：近距离不拖沓，远距离不显得突兀。
 */
export function gazeFlightDuration(
    width: number,
    height: number,
    board: number,
    target: BootBrandGeometry,
    reducedMotion = false
): number {
    if (reducedMotion) return GAZE_FLIGHT_REDUCED_MS;
    const dx = target.x - (width - board) / 2;
    const dy = target.y - (height - board) / 2;
    const distance = Math.hypot(dx, dy);
    const span = Math.max(1, Math.hypot(width, height));
    // 1.4s（近）→ 2.2s（远）。归位要慢，读起来才像"飘过去"而不是"闪过去"。
    const ratio = Math.min(1, distance / span);
    return Math.round(GAZE_FLIGHT_MS + 800 * ratio);
}

export function gazeFlightPose(
    width: number,
    height: number,
    board: number,
    target: BootBrandGeometry | null,
    elapsedMs: number,
    reducedMotion = false
) {
    const start = { x: (width - board) / 2, y: (height - board) / 2, size: board };
    if (!target) return start;
    const duration = gazeFlightDuration(width, height, board, target, reducedMotion);
    const t = clamp(elapsedMs / duration, 0, 1);
    // 位移用 easeInOutCubic（起止都平滑）；缩放用更靠后的曲线，
    // 让头像先"飞过去"再"收小"，最后一段自然减速到静止，不会急停。
    const pos = t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
    const zoomT = clamp((t - 0.12) / 0.88, 0, 1);
    const zoom = zoomT < 0.5 ? 4 * zoomT * zoomT * zoomT : 1 - Math.pow(-2 * zoomT + 2, 3) / 2;
    const size = Math.max(1, Math.min(target.width, target.height));
    return {
        x: start.x + (target.x - start.x) * pos,
        y: start.y + (target.y - start.y) * pos,
        size: start.size + (size - start.size) * zoom,
        /** 0→1：末段用于把方角收成与主界面一致的圆角 */
        corner: zoom
    };
}
