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
    VINE_GROW_MS,
    VINE_START_DELAY_MS,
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
    // 藤蔓 3D 皮肤的攀爬必须在时间表允许交接之前完成
    const skinModel = FRAME_TIMELINE.find((s) => s.id === 'skin-model');
    assert.ok(skinModel);
    assert.ok(VINE_START_DELAY_MS + VINE_GROW_MS >= 800, '藤蔓要慢慢爬，不能一闪而过');
    assert.ok(
        skinModel.at + VINE_START_DELAY_MS + VINE_GROW_MS <= FRAME_ASSEMBLED_AT,
        '交接时间必须晚于藤蔓爬到顶'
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

test('3D 皮肤加载：真实皮肤 + 3D 像素藤蔓，不再是静态占位人形', () => {
    const skeleton = readFileSync(resolve(here, '..', 'src', 'components', 'BootSkeleton.vue'), 'utf-8');
    const vine = readFileSync(resolve(here, '..', 'src', 'components', 'BootSkinVine.vue'), 'utf-8');
    const css = readFileSync(resolve(here, '..', 'src', 'bootSkeleton.css'), 'utf-8');
    assert.ok(skeleton.includes('<BootSkinVine'), '3D 皮肤位应挂载真实皮肤藤蔓组件');
    for (const leftover of ['skin-figure', 'sf-head', 'sf-torso', 'skin-shadow']) {
        assert.equal(skeleton.includes(leftover), false, `占位人形标记应删除: ${leftover}`);
        assert.equal(css.includes(`.${leftover}`), false, `占位人形样式应删除: ${leftover}`);
    }
    assert.ok(vine.includes('getSkinProfile(false)'), '启动时应读取玩家真实皮肤档案');
    assert.ok(vine.includes('PreviewPlayer'), '应复用首页同款 3D 皮肤模型');
    assert.ok(vine.includes('uBootVineRevealY'), '皮肤应按 3D 像素前沿逐块显现');
    assert.ok(vine.includes('InstancedMesh'), '藤蔓应由 3D 像素方块（实例网格）组成');
    assert.ok(vine.includes('VINE_GROW_MS'), '藤蔓攀爬应接入统一时间表');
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