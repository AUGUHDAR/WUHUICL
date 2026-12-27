import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
    FRAME_ASSEMBLED_AT,
    FRAME_FADE_MS,
    FRAME_FADE_REDUCED_MS,
    FRAME_TIMELINE,
    SKIN_BUILD_MS,
    SKIN_BUILD_START_DELAY_MS,
    groupsDue,
    nextGroupAt,
    revealFadeMs
} from '../src/splashFrameModel.ts';

const here = dirname(fileURLToPath(import.meta.url));

test('骨架时间表：分组唯一、时间单调递增、最后一块落入后才允许交接', () => {
    const ids = FRAME_TIMELINE.map((s) => s.id);
    assert.equal(new Set(ids).size, ids.length);
    assert.ok(ids.every(Boolean));
    for (let i = 1; i < FRAME_TIMELINE.length; i += 1) {
        assert.ok(FRAME_TIMELINE[i].at > FRAME_TIMELINE[i - 1].at, '时间必须严格递增，逐块落入才有节奏');
    }
    assert.ok(FRAME_TIMELINE[0].at >= 0 && FRAME_TIMELINE[0].at <= 120, '首块要尽早出现');
    const last = FRAME_TIMELINE[FRAME_TIMELINE.length - 1].at;
    assert.ok(FRAME_ASSEMBLED_AT > last, '交接不能早于最后一块开始出现');
    assert.ok(FRAME_ASSEMBLED_AT - last >= 300, '最后一块要有完整入场时间');
    assert.ok(FRAME_ASSEMBLED_AT <= 2800, '开屏不能拖得太久');
    // 像素方块从脚底搭到头顶必须在时间表允许交接之前完成
    const skinModel = FRAME_TIMELINE.find((s) => s.id === 'skin-model');
    assert.ok(skinModel);
    assert.ok(SKIN_BUILD_MS >= 800, '方块搭建要一层层慢慢搭，不能一闪而过');
    assert.ok(
        skinModel.at + SKIN_BUILD_START_DELAY_MS + SKIN_BUILD_MS <= FRAME_ASSEMBLED_AT,
        '交接时间必须晚于方块搭到头顶并切回真实皮肤'
    );
});

test('BootSkeleton.vue 中的 data-g 分组与时间表完全一致（防止改了 DOM 忘改时间表）', () => {
    const vue = readFileSync(resolve(here, '..', 'src', 'components', 'BootSkeleton.vue'), 'utf-8');
    const css = readFileSync(resolve(here, '..', 'src', 'bootSkeleton.css'), 'utf-8');
    const used = new Set([...vue.matchAll(/data-g="([a-z-]+)"/g)].map((m) => m[1]));
    const scheduled = new Set(FRAME_TIMELINE.map((s) => s.id));
    assert.deepEqual([...used].sort(), [...scheduled].sort());
    // 骨架不得再含旧头像开屏的 canvas / caption / 头像资源
    assert.equal(vue.includes('<canvas'), false);
    assert.equal(vue.includes('splash-face'), false);
    // 骨架覆盖层必须挂在主窗口内（fixed 全屏遮罩 + 最高层级），并与真实界面共用视口
    assert.match(css, /\.boot-skel\s*\{[^}]*position:\s*fixed/s);
    assert.match(css, /\.boot-skel\s*\{[^}]*inset:\s*0/s);
    assert.match(css, /\.boot-skel\s*\{[^}]*z-index:\s*99999/s);
    assert.equal(css.includes('position: fixed;\n  inset: 0;\n  overflow: hidden;\n  background: linear-gradient'), false);
});

test('3D 皮肤加载：真实皮肤按 1×1 像素方块从脚底往头顶搭起，不再是占位人形或环绕方块', () => {
    const skeleton = readFileSync(resolve(here, '..', 'src', 'components', 'BootSkeleton.vue'), 'utf-8');
    const vine = readFileSync(resolve(here, '..', 'src', 'components', 'BootSkinVine.vue'), 'utf-8');
    const css = readFileSync(resolve(here, '..', 'src', 'bootSkeleton.css'), 'utf-8');
    assert.ok(skeleton.includes('<BootSkinVine'), '3D 皮肤位应挂载真实皮肤构建组件');
    for (const leftover of ['skin-figure', 'sf-head', 'sf-torso', 'skin-shadow']) {
        assert.equal(skeleton.includes(leftover), false, `占位人形标记应删除: ${leftover}`);
        assert.equal(css.includes(`.${leftover}`), false, `占位人形样式应删除: ${leftover}`);
    }
    assert.ok(vine.includes('loadBootSkinProfile'), '启动时应与首页共用同一份真实皮肤档案');
    assert.ok(vine.includes('PreviewPlayer'), '应复用首页同款 3D 皮肤模型与骨骼姿势');
    assert.ok(vine.includes('InstancedMesh'), '像素方块应由实例网格组成');
    assert.ok(vine.includes('getImageData'), '应采样皮肤纹理的每个像素来决定方块颜色');
    assert.ok(vine.includes('SKIN_BUILD_MS'), '方块搭建应接入统一时间表');
    // 不再是围绕玩家的藤蔓方块：不应再有螺旋轨道函数
    assert.equal(vine.includes('vineRadiusX'), false, '不应再生成环绕玩家的藤蔓轨道');
    assert.equal(vine.includes('buildVineCubes'), false, '不应再保留藤蔓方块生成逻辑');
});

test('披风也进入像素方块搭建，且交接前首页已贴好真实皮肤与披风', () => {
    const vine = readFileSync(resolve(here, '..', 'src', 'components', 'BootSkinVine.vue'), 'utf-8');
    const home = readFileSync(resolve(here, '..', 'src', 'pages', 'HomePage.vue'), 'utf-8');
    const viewer = readFileSync(resolve(here, '..', 'src', 'components', 'SkinViewer3D.vue'), 'utf-8');
    const cache = readFileSync(resolve(here, '..', 'src', 'skinProfileCache.ts'), 'utf-8');
    const css = readFileSync(resolve(here, '..', 'src', 'bootSkeleton.css'), 'utf-8');
    // 披风同样拆成像素方块（64×32 图集、减半厚度）；点起来时披风网格挂在像素块与平滑模型之间同步切换
    assert.ok(vine.includes("player.cape.cape"), '应收集披风网格用于像素方块搭建');
    assert.ok(vine.includes("layer === 'cape'"), '重建方块时应包含披风层');
    assert.ok(vine.includes('64, 32, false, 0.5'), '披风应按 64×32 图集采样并生成像素块');
    // 首页与骨架共用同一份档案，档案返回后才挂载 3D 预览，不再先画史蒂夫再跳皮肤
    assert.ok(home.includes('sharedSkinProfile'), '首页应读取共享皮肤档案');
    assert.ok(home.includes('v-if="skinViewerReady"'), '启动时等档案就绪后再挂载 3D 预览');
    assert.ok(cache.includes('loadBootSkinProfile'), '共享缓存应提供启动等待入口');
    assert.equal((cache.match(/getSkinProfile\(false\)/g) || []).length, 1, '档案请求只能有一处');
    // 3D 预览的启动任务要等皮肤和披风都贴上才算完成
    assert.ok(viewer.includes('bootCapeSettled'), '3D 预览启动任务应等待披风贴上');
    assert.ok(viewer.includes('bootSkinSettled'), '3D 预览启动任务应等待皮肤贴上');
    // 交接必须是整层覆盖层交叉淡出，不能只淡 .app 露出纯色底再突切主界面
    assert.equal(/\.boot-skel\.is-revealing\s+\.app/.test(css), false, '不能只淡内部 .app');
    assert.match(css, /\.boot-skel\.is-revealing\s*\{[^}]*opacity:\s*0/s);
});

test('groupsDue / nextGroupAt 按时间边界逐块解锁', () => {
    assert.deepEqual(groupsDue(-10), []);
    assert.deepEqual(groupsDue(0), []);
    assert.deepEqual(groupsDue(FRAME_TIMELINE[0].at), [FRAME_TIMELINE[0].id]);
    assert.deepEqual(
        groupsDue(FRAME_TIMELINE[2].at),
        FRAME_TIMELINE.slice(0, 3).map((s) => s.id)
    );
    assert.equal(groupsDue(FRAME_ASSEMBLED_AT).length, FRAME_TIMELINE.length);
    assert.equal(nextGroupAt(0), FRAME_TIMELINE[0].at);
    assert.equal(nextGroupAt(FRAME_TIMELINE[0].at), FRAME_TIMELINE[1].at);
    assert.equal(nextGroupAt(FRAME_ASSEMBLED_AT), null);
    assert.deepEqual(groupsDue(Number.NaN), []);
});

test('交接淡出尊重减少动态效果', () => {
    assert.equal(revealFadeMs(false), FRAME_FADE_MS);
    assert.equal(revealFadeMs(true), FRAME_FADE_REDUCED_MS);
    assert.ok(FRAME_FADE_REDUCED_MS < FRAME_FADE_MS);
});