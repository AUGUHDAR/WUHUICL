import {
    makeBootTiles,
    advanceBootTiles,
    canAssembleBoot,
    BOOT_FLOAT_MIN_MS,
    CONVERGE_DURATION,
    ASSEMBLED_HOLD_MS,
    BOOT_FRAME_MS,
    type BootState,
    type BootPoint
} from '@shared/startup';
import { drawBootFrame } from './splashPaint';
import type { FaceImage } from './gazePaint';
import type { SplashController } from './splashController';

/** 1.0.2 的像素碎块启动动画完整保留，与新眼神动画并列可选。 */
export function createTileSplash(options: {
    canvas: HTMLCanvasElement;
    ctx: CanvasRenderingContext2D;
    face: FaceImage;
    caption: HTMLElement;
    reduced: boolean;
    assembled: () => void;
    finished: () => void;
}): SplashController {
    const { canvas, ctx, face, caption, reduced } = options;
    let state: BootState = { completed: [], ready: false };
    let pointer: BootPoint | null = null;
    let geometry = makeBootTiles(innerWidth, innerHeight);
    let start = 0;
    let convergence: number | null = null;
    let raf = 0;
    let assembled = false;
    let lastFrame = 0;
    let nextFrame = 0;
    let disposed = false;
    let revealed = false;
    let finishTimer = 0;

    function resize() {
        const dpr = Math.min(devicePixelRatio || 1, 2);
        canvas.width = Math.round(innerWidth * dpr);
        canvas.height = Math.round(innerHeight * dpr);
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        ctx.imageSmoothingEnabled = false;
        geometry = makeBootTiles(innerWidth, innerHeight);
        // 加载卡贴在拼合板下方，板尺寸随窗口变，不写死位置。
        caption.style.top = `${geometry.top + geometry.board + 26}px`;
        convergence = null;
    }
    function frame(now: number) {
        if (disposed) return;
        if (now + 0.5 < nextFrame) {
            raf = requestAnimationFrame(frame);
            return;
        }
        if (!nextFrame) nextFrame = now;
        nextFrame += BOOT_FRAME_MS;
        if (nextFrame <= now) nextFrame = now + BOOT_FRAME_MS;
        if (!start) start = now;
        const elapsed = now - start;
        const delta = lastFrame ? now - lastFrame : BOOT_FRAME_MS;
        lastFrame = now;
        if (canAssembleBoot(state) && convergence === null && (reduced || elapsed >= BOOT_FLOAT_MIN_MS))
            convergence = elapsed;
        if (convergence === null && !reduced) advanceBootTiles(geometry, elapsed, delta, pointer);
        ctx.clearRect(0, 0, innerWidth, innerHeight);
        const complete = reduced || (convergence !== null && elapsed - convergence >= CONVERGE_DURATION);
        drawBootFrame(ctx, face, geometry, elapsed, convergence, complete);
        if (
            !assembled &&
            state.ready &&
            convergence !== null &&
            (reduced || elapsed - convergence >= CONVERGE_DURATION + ASSEMBLED_HOLD_MS)
        ) {
            assembled = true;
            raf = requestAnimationFrame(options.assembled);
        } else if (!assembled) raf = requestAnimationFrame(frame);
    }
    resize();
    raf = requestAnimationFrame(frame);
    window.addEventListener('resize', resize);
    return {
        setState(next) { state = next; },
        setPointer(point) { pointer = point; },
        reveal() {
            if (revealed || disposed) return;
            revealed = true;
            document.body.classList.add('leaving');
            finishTimer = window.setTimeout(options.finished, reduced ? 10 : 340);
        },
        dispose() {
            disposed = true;
            cancelAnimationFrame(raf);
            clearTimeout(finishTimer);
            window.removeEventListener('resize', resize);
        }
    };
}
