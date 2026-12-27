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
    assert.ok(FRAME_ASSEMBLED_AT <= 2400, '开屏不能拖得太久');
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