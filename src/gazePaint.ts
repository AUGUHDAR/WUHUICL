import { gazeEyeOffset, type GazeSettings } from '@shared/gaze';

export type FaceImage = CanvasImageSource & {
    readonly width: number;
    readonly height: number;
};

export interface GazeDrawOptions {
    face: FaceImage;
    settings: GazeSettings;
    x: number;
    y: number;
    size: number;
    elapsedMs: number;
    alpha?: number;
    /** 0..1：末段把方角收成圆角，与主界面头像一致 */
    corner?: number;
}

interface EyeBlock {
    /** 美术像素坐标（8×8 网格），col0..col1 是眼眶（固定不动的窗口） */
    col0: number;
    col1: number;
    row0: number;
    row1: number;
}

interface GazeSprite {
    key: string;
    /** 外壳层：整张头像原样（眼睛位置的内容会被眼条覆盖，但边缘由它遮挡） */
    shell: HTMLCanvasElement;
    /**
     * 眼条：每只眼做成 3 格宽（白-黑-白 的排列），
     * 在固定 2 格的眼眶里滑动；第三格复制第一格，滑出去时右侧自然补上。
     */
    strips: HTMLCanvasElement[];
    eyes: EyeBlock[];
}
const spriteCache = new WeakMap<object, GazeSprite>();

const luminance = (data: Uint8ClampedArray, index: number) =>
    (data[index * 4] + data[index * 4 + 1] + data[index * 4 + 2]) / 3;

/**
 * 在选区里找出左右两只眼睛：按列统计非高光像素，成组即一只眼。
 * 阈值 190：眼白(242)排除，瞳孔与眼眶(177/105/59)计入，
 * 内置头像正好分成"左眼列 1-2 / 右眼列 5-6"，每只眼 2×2 = 4 像素。
 */
function findEyes(data: Uint8ClampedArray, settings: GazeSettings): EyeBlock[] {
    const { region } = settings;
    const c0 = Math.max(0, Math.min(7, Math.floor(region.x * 8)));
    const c1 = Math.max(c0 + 1, Math.min(8, Math.ceil((region.x + region.width) * 8)));
    const r0 = Math.max(0, Math.min(7, Math.floor(region.y * 8)));
    const r1 = Math.max(r0 + 1, Math.min(8, Math.ceil((region.y + region.height) * 8)));
    const cols: number[] = [];
    for (let col = c0; col < c1; col++) {
        let dark = 0;
        for (let row = r0; row < r1; row++) {
            if (luminance(data, row * 8 + col) < 190) dark++;
        }
        if (dark > 0) cols.push(col);
    }
    if (!cols.length) return [];
    const groups: number[][] = [[cols[0]]];
    for (let i = 1; i < cols.length; i++) {
        const prev = groups[groups.length - 1];
        if (cols[i] === prev[prev.length - 1] + 1) prev.push(cols[i]);
        else groups.push([cols[i]]);
    }
    return groups.slice(0, 2).map((list) => ({
        col0: list[0],
        col1: list[list.length - 1],
        row0: r0,
        row1: r1
    }));
}

function blankCanvas(): HTMLCanvasElement {
    const canvas = document.createElement('canvas');
    canvas.width = 8;
    canvas.height = 8;
    return canvas;
}

function gazeSprite(face: FaceImage, settings: GazeSettings): GazeSprite {
    const owner = face as object;
    const key = JSON.stringify(settings.region);
    const cached = spriteCache.get(owner);
    if (cached?.key === key) return cached;

    const sample = blankCanvas();
    const ctx = sample.getContext('2d', { willReadFrequently: true })!;
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(face, 0, 0, 8, 8);
    const raw = ctx.getImageData(0, 0, 8, 8);
    const px = raw.data;
    const eyes = findEyes(px, settings);

    // 外壳层：原图。眼睛那两行会被眼条盖住，其余（眉毛/头发/脸颊）保持不动。
    const shell = blankCanvas();
    const shellCtx = shell.getContext('2d')!;
    shellCtx.imageSmoothingEnabled = false;
    shellCtx.drawImage(sample, 0, 0);

    // 眼条：把 2 格的眼扩成 3 格。新增的那格复制"眼白那格"，
    // 这样往一侧滑动时，空出来的位置由白色补上，而不是露出脸颊色。
    const strips = eyes.map((eye) => {
        const strip = blankCanvas();
        const sctx = strip.getContext('2d')!;
        sctx.imageSmoothingEnabled = false;
        const image = sctx.createImageData(8, 8);
        const out = image.data;
        // 找出这只眼里最亮的一列（眼白），用它作为补位色。
        let whiteCol = eye.col0;
        let best = -1;
        for (let col = eye.col0; col <= eye.col1; col++) {
            let sum = 0;
            for (let row = eye.row0; row < eye.row1; row++) sum += luminance(px, row * 8 + col);
            const avg = sum / Math.max(1, eye.row1 - eye.row0);
            if (avg > best) {
                best = avg;
                whiteCol = col;
            }
        }
        // 补位格放在"眼睛要滑入的那一侧"：
        // 看左时眼睛条左移，右侧空出来 → 需要右侧补白；
        // 看右时眼睛条右移，左侧空出来 → 需要左侧补白。
        // 两格眼眶 + 两侧各垫一格白，无论往哪滑都有白补进来。
        const white = (row: number) => (row * 8 + whiteCol) * 4;
        const put = (col: number, row: number) => {
            if (col < 0 || col > 7) return;
            const from = white(row);
            const to = (row * 8 + col) * 4;
            for (let ch = 0; ch < 4; ch++) out[to + ch] = px[from + ch];
        };
        for (let row = eye.row0; row < eye.row1; row++) {
            for (let col = eye.col0; col <= eye.col1; col++) {
                const src = (row * 8 + col) * 4;
                for (let ch = 0; ch < 4; ch++) out[src + ch] = px[src + ch];
            }
            put(eye.col0 - 1, row); // 左侧补白（看右时用）
            put(eye.col1 + 1, row); // 右侧补白（看左时用）
        }
        sctx.putImageData(image, 0, 0);
        return strip;
    });

    const sprite: GazeSprite = { key, shell, strips, eyes };
    spriteCache.set(owner, sprite);
    return sprite;
}

/**
 * 真实启动与编辑预览共用。
 * 画法就是"两层"：外壳整张先画，眼睛条在固定眼眶里按偏移滑动，
 * 眼眶以外被外壳遮住，所以眼睛永远不会跑出眼窝、也不会留下空洞。
 * 全程不开平滑——保持像素原样。
 */
export function drawGazeFace(ctx: CanvasRenderingContext2D, options: GazeDrawOptions): void {
    const { face, settings, x, y, size } = options;
    const sprite = gazeSprite(face, settings);
    const px = size / 8;
    const leftShift = gazeEyeOffset(settings, options.elapsedMs, 'left');
    const rightShift = gazeEyeOffset(settings, options.elapsedMs, 'right');
    ctx.save();
    ctx.globalAlpha *= options.alpha ?? 1;
    ctx.imageSmoothingEnabled = false;
    const radius = Math.max(0, Math.min(size / 2, (options.corner ?? 0) * (size * 10) / 42));
    ctx.beginPath();
    if (radius > 0.5 && typeof ctx.roundRect === 'function') ctx.roundRect(x, y, size, size, radius);
    else ctx.rect(x, y, size, size);
    ctx.clip();
    // 第二层：外壳（除了眼睛以外的全部）
    ctx.drawImage(sprite.shell, x, y, size, size);
    // 第一层：眼睛条，只在眼眶内可见
    const paintEye = (index: number, shift: number) => {
        const block = sprite.eyes[index];
        const strip = sprite.strips[index];
        if (!block || !strip || Math.abs(shift) <= 0.001) return;
        const wx = x + block.col0 * px;
        const wy = y + block.row0 * px;
        const ww = (block.col1 - block.col0 + 1) * px;
        const wh = (block.row1 - block.row0) * px;
        ctx.save();
        ctx.beginPath();
        ctx.rect(wx, wy, ww, wh);
        ctx.clip();
        ctx.drawImage(strip, x + shift * px, y, size, size);
        ctx.restore();
    };
    paintEye(0, leftShift);
    paintEye(1, rightShift);
    ctx.restore();
}
