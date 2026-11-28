import type { BootState } from '@shared/startup';
import {
    normalizeGazeSettings,
    randomGazeSide,
    gazeDuration,
    gazeFlightPose,
    gazeFlightDuration,
    GAZE_FRAME_MS,
    type SplashBootConfig,
    type SplashReveal
} from '@shared/gaze';
import { drawGazeFace, type FaceImage } from './gazePaint';
import { fallCaption, FALL_LINGER_MS } from './splashFall';
import type { SplashController } from './splashController';

export function createGazeSplash(options: {
    canvas: HTMLCanvasElement;
    ctx: CanvasRenderingContext2D;
    face: FaceImage;
    caption: HTMLElement;
    reduced: boolean;
    config: SplashBootConfig;
    assembled: () => void;
    finished: () => void;
    /** 飞行中把闪屏窗口收缩到给定矩形（窗口坐标 DIP），露出主界面。 */
    shrink?: (rect: { x: number; y: number; width: number; height: number }) => void;
    /** 头像刚落到左上角时触发，主界面据此显示品牌头像 */
    landed?: () => void;
}): SplashController {
    const { canvas, ctx, face, caption, reduced } = options;
    // 每次启动随机挑一边看（左右各半），没被用户改过帧时生效。
    const settings = normalizeGazeSettings(
        options.config.gaze,
        options.config.faceKey,
        randomGazeSide()
    );
    let state: BootState = { completed: [], ready: false };
    let raf = 0;
    let start = 0;
    let nextFrame = 0;
    let assembled = false;
    let disposed = false;
    let target: SplashReveal['target'] = null;
    let flightAt: number | null = null;
    let finishTimer = 0;
    let fallbackLeaving = false;
    /** 卡片要掉下去 + 留存 1.5s + 淡出 0.9s，闪屏必须活到那之后。 */
    let captionLingerUntil = 0;
    /** 头像是否已归位（用于只通知一次显形） */
    let landed = false;
    /** 飞行起点（全屏窗口坐标系下的头像矩形），用于换算窗口收缩。 */
    let flightFrom = { x: 0, y: 0, size: 0 };
    /** 全屏初始视口尺寸：窗口收缩后 innerWidth 会变，坐标换算必须用这个基准。 */
    const canvasW = innerWidth;
    const canvasH = innerHeight;
    document.body.dataset.animation = 'gaze';
    // 动画总时长就是各帧停留之和，不额外加延时（否则末帧看起来被拖长）。
    const finishAt = reduced ? 240 : Math.max(700, gazeDuration(settings));
    const boardSize = () => Math.max(72, Math.min(280, innerWidth * 0.24, innerHeight * 0.36));

    function resize() {
        // 飞行期间窗口在收缩，此时不能重算画布（会把坐标基准打乱）；
        // 卡片开始掉落后也不能再写它的 top（会和掉落用的 transform 打架，
        // 表现就是"文字掉了、卡片还钉在原地"）。
        if (flightAt !== null) return;
        const dpr = Math.min(devicePixelRatio || 1, 2);
        canvas.width = Math.round(innerWidth * dpr);
        canvas.height = Math.round(innerHeight * dpr);
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        ctx.imageSmoothingEnabled = false;
        if (!assembled) {
            const board = boardSize();
            caption.style.top = `${Math.min(innerHeight - 104, (innerHeight + board) / 2 + 26)}px`;
        }
    }
    function frame(now: number) {
        if (disposed || fallbackLeaving) return;
        if (now + 0.5 < nextFrame) {
            raf = requestAnimationFrame(frame);
            return;
        }
        if (!nextFrame) nextFrame = now;
        nextFrame += GAZE_FRAME_MS;
        if (nextFrame <= now) nextFrame = now + GAZE_FRAME_MS;
        if (!start) start = now;
        const elapsed = now - start;
        const board = boardSize();
        const flightElapsed = flightAt === null ? 0 : now - flightAt;
        const duration = target
            ? gazeFlightDuration(canvasW, canvasH, board, target, reduced)
            : 0;
        const pose = gazeFlightPose(canvasW, canvasH, board, target, flightElapsed, reduced);
        if (flightAt === null) {
            ctx.clearRect(0, 0, canvasW, canvasH);
            drawGazeFace(ctx, {
                face, settings, ...pose,
                elapsedMs: reduced ? gazeDuration(settings) : Math.min(elapsed, gazeDuration(settings))
            });
        } else {
            // 归位：闪屏窗口保持全屏不动（任何 set_size 都会让 WebView2 重排 → 闪烁），
            // 只在画布上把头像从中央缩到左上角头像的位置。
            // 到位后由主进程关闭闪屏，露出下面早已画好的主界面。
            const size = Math.max(1, pose.size);
            const dpr = Math.min(devicePixelRatio || 1, 2);
            const vw = Math.max(1, innerWidth);
            const vh = Math.max(1, innerHeight);
            const cw = Math.round(vw * dpr);
            const ch = Math.round(vh * dpr);
            if (canvas.width !== cw || canvas.height !== ch) {
                canvas.width = cw;
                canvas.height = ch;
            }
            ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
            ctx.imageSmoothingEnabled = false;
            ctx.clearRect(0, 0, vw, vh);
            drawGazeFace(ctx, {
                face, settings,
                x: pose.x,
                y: pose.y,
                size,
                corner: 1,
                elapsedMs: reduced ? gazeDuration(settings) : Math.min(elapsed, gazeDuration(settings))
            });
        }
        // 眼神演完：加载卡像实物一样掉下去（随机姿势、会弹几下），
        // 同时通知主进程可以显示主窗口。
        if (!assembled && state.ready && elapsed >= finishAt) {
            assembled = true;
            if (!reduced) {
                // fallCaption 内部会在落定后停留 1.5s 再淡出；
                // 这里记下需要多等的时间，让闪屏活到卡片散场。
                captionLingerUntil = now + FALL_LINGER_MS;
                fallCaption(caption);
            } else caption.style.visibility = 'hidden';
            options.assembled();
        }
        // 头像刚飞到左上角的那一刻，就要把"显形"信号发出去：
        // 主界面左上角那个品牌头像一直藏着，等这一帧才露出来接上。
        // 不能等卡片掉完（那还要 4 秒），否则用户会看到左上角一直空着。
        if (flightAt !== null && flightElapsed >= duration && !landed) {
            landed = true;
            options.landed?.();
        }
        if (flightAt !== null && flightElapsed >= duration && now >= captionLingerUntil) {
            // 头像已就位、卡片也散场了，这时才关闭闪屏。
            options.finished();
            return;
        }
        raf = requestAnimationFrame(frame);
    }
    resize();
    raf = requestAnimationFrame(frame);
    window.addEventListener('resize', resize);
    return {
        setState(next) { state = next; },
        setPointer() { /* 眼神动画不跟随鼠标 */ },
        reveal(payload) {
            if (flightAt !== null || disposed) return;
            target = payload?.target ?? null;
            if (!target) {
                // 拿不到落点时不假装归位：停在中央并快速交班，主窗口已在上层可见。
                fallbackLeaving = true;
                finishTimer = window.setTimeout(options.finished, reduced ? 10 : 120);
                return;
            }
            // 飞行开始：只留头像本身。加载卡若已经在掉落，就让物理动画自己走完
            // （这里强行隐藏会把它"半空中抹掉"，看起来像 bug）。
            if (!assembled) caption.style.visibility = 'hidden';
            document.body.classList.add('gaze-flight');
            flightAt = performance.now();
        },
        dispose() {
            disposed = true;
            cancelAnimationFrame(raf);
            clearTimeout(finishTimer);
            window.removeEventListener('resize', resize);
        }
    };
}
