import { loadCapeToCanvas, loadSkinToCanvas } from 'skinview-utils';
/**
 * 皮肤渲染工具：用 canvas 把 64×64 皮肤 PNG 渲染为 2D 人偶正面图。
 * 含外层 hat/装甲层叠加，最近邻缩放保持像素风；失败返回空字符串由 UI 兜底。
 * 与 slim/classic 模型自动检测，供 3D 查看器与 2D 渲染共用。
 */

export function loadImage(src: string): Promise<HTMLImageElement> {
    return new Promise((resolve, reject) => {
        const img = new Image();
        // textures.minecraft.net 带 CORS *，dataUrl 本地加载，均可安全绘制
        img.crossOrigin = 'anonymous';
        img.onload = () => resolve(img);
        img.onerror = () => reject(new Error('图片加载失败'));
        img.src = src;
    });
}

/**
 * 旧版皮肤判定：宽为 64 的整数倍且高为宽的一半（如 64×32 / 128×64 HD）。
 */
export function isLegacySkin(width: number, height: number): boolean {
    return width > 0 && width % 64 === 0 && height === width / 2;
}

/** Legacy conversion delegated to skinview-utils 0.7.1 (MIT). */
export function migrateLegacySkin(img: HTMLImageElement): HTMLImageElement | HTMLCanvasElement {
    if (!isLegacySkin(img.naturalWidth || img.width, img.naturalHeight || img.height)) return img;
    const canvas = document.createElement('canvas');
    loadSkinToCanvas(canvas, img);
    return canvas;
}

/**
 * slim（Alex）/classic（Steve）自动检测：
 * classic 右臂背面右缘一列（x=54, y=20..32）有像素内容，slim 该列落在手臂之外、全透明。
 * 检测失败返回 null，由调用方回退到档案提供的 variant。
 */
export function detectSkinVariant(
    source: HTMLImageElement | HTMLCanvasElement
): 'slim' | 'classic' | null {
    try {
        const canvas = document.createElement('canvas');
        canvas.width = 64;
        canvas.height = 64;
        const ctx = canvas.getContext('2d', { willReadFrequently: true });
        if (!ctx) return null;
        ctx.imageSmoothingEnabled = false;
        ctx.drawImage(source, 0, 0, 64, 64);
        const data = ctx.getImageData(54, 20, 1, 12).data;
        for (let i = 3; i < data.length; i += 4) {
            if (data[i] !== 0) return 'classic';
        }
        return 'slim';
    } catch {
        return null;
    }
}

/** 渲染皮肤方块头像：裁头部基础层 (8,8) 8×8 + 外层 hat (40,8) 8×8 叠加，
 * 最近邻放大到 scale，返回 dataURL；失败返回 ''。
 */
export async function renderSkinHead(
    source: HTMLImageElement | string,
    scale = 64
): Promise<string> {
    try {
        const img = typeof source === 'string' ? await loadImage(source) : source;
        const canvas = document.createElement('canvas');
        canvas.width = scale;
        canvas.height = scale;
        const ctx = canvas.getContext('2d');
        if (!ctx) return '';
        ctx.imageSmoothingEnabled = false;
        ctx.drawImage(img, 8, 8, 8, 8, 0, 0, scale, scale);
        ctx.drawImage(img, 40, 8, 8, 8, 0, 0, scale, scale);
        return canvas.toDataURL('image/png');
    } catch {
        return '';
    }
}

/** Preserve every original pixel; pad compact atlases to the 3D model's 64:32 UV layout. */
export function normalizeCape(image: HTMLImageElement): HTMLCanvasElement {
    const canvas = document.createElement('canvas');
    loadCapeToCanvas(canvas, image);
    return canvas;
}
