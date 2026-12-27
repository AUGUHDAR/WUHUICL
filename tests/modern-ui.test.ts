import test from 'node:test';
import assert from 'node:assert/strict';
import { loaderLabelOf, sortVersionsByRecent, matchesVersionQuery, groupVersionsByFolder } from '../src/modernUi.ts';
import {
    activeGameLaunchStates,
    isLaunchActive,
    launchButtonLabel,
    launchStateForInstance,
    trackLaunchState
} from '../shared/launchTracking.ts';

test('loaderLabelOf 返回玩家向名称', () => {
    assert.equal(loaderLabelOf('fabric'), 'Fabric');
    assert.equal(loaderLabelOf('neoforge'), 'NeoForge');
    assert.equal(loaderLabelOf('forge'), 'Forge');
    assert.equal(loaderLabelOf('quilt'), 'Quilt');
    assert.equal(loaderLabelOf(''), '原版');
    assert.equal(loaderLabelOf(undefined), '原版');
    assert.equal(loaderLabelOf('custom'), 'custom');
});

test('sortVersionsByRecent 按最近启动排序且对空值稳定', () => {
    const list = [{ id: 'a' }, { id: 'b' }, { id: 'c' }, { id: 'd' }];
    const sorted = sortVersionsByRecent(list, { b: 100, a: 300, c: 100 });
    assert.deepEqual(sorted.map((x) => x.id), ['a', 'b', 'c', 'd']);
    assert.deepEqual(sortVersionsByRecent(list, {}).map((x) => x.id), ['a', 'b', 'c', 'd']);
    assert.deepEqual(list.map((x) => x.id), ['a', 'b', 'c', 'd'], '不得原地修改输入');
});

test('matchesVersionQuery 覆盖名称、版本、加载器与整合包', () => {
    const v = { id: '1.21.4-Fabric 0.16', mcVersion: '1.21.4', loader: 'fabric' as const, modpackName: 'Fabulously Optimized' };
    assert.equal(matchesVersionQuery(v, ''), true);
    assert.equal(matchesVersionQuery(v, 'fabric'), true);
    assert.equal(matchesVersionQuery(v, 'Fabric'), true);
    assert.equal(matchesVersionQuery(v, '1.21'), true);
    assert.equal(matchesVersionQuery(v, 'optimized'), true);
    assert.equal(matchesVersionQuery(v, 'forge'), false);
});

test('groupVersionsByFolder 把活动文件夹排最前并保持组内顺序', () => {
    const items = [
        { id: 'a', mcVersion: '1.20', folder: 'D:\\games\\default' },
        { id: 'b', mcVersion: '1.21', folder: 'D:\\games\\modpacks', modpackName: 'Pack' },
        { id: 'c', mcVersion: '1.19', folder: 'D:\\games\\default\\' }
    ];
    const groups = groupVersionsByFolder(items, 'd:/games/modpacks');
    assert.equal(groups.length, 2);
    assert.equal(groups[0].active, true);
    assert.deepEqual(groups[0].items.map((x) => x.id), ['b']);
    assert.deepEqual(groups[1].items.map((x) => x.id), ['a', 'c']);
});

test('多开启动状态：等待窗口视为活跃，两个实例互不覆盖且退出后恢复可启动', () => {
    const state = {
        launchState: null,
        launchStates: {},
        launchingVersionId: '',
        launchingFolder: ''
    } as any;
    trackLaunchState(state, { status: 'launching', text: '准备', versionId: 'a', folder: 'D:/mc', launchId: 'l1' });
    trackLaunchState(state, { status: 'waiting-window', text: '等窗口', versionId: 'a', folder: 'D:/mc', launchId: 'l1' });
    assert.equal(isLaunchActive(launchStateForInstance(state.launchStates, 'a', 'D:/mc')), true);
    trackLaunchState(state, { status: 'launching', text: '准备', versionId: 'b', folder: 'D:/mc', launchId: 'l2' });
    trackLaunchState(state, { status: 'running', text: '跑', versionId: 'b', folder: 'D:/mc', launchId: 'l2' });
    assert.equal(state.launchStates[Object.keys(state.launchStates).find((k) => k.includes('l1'))!].status, 'waiting-window');
    assert.equal(launchStateForInstance(state.launchStates, 'b', 'D:/mc')?.status, 'running');
    assert.equal(activeGameLaunchStates(state.launchStates).length, 2);
    trackLaunchState(state, { status: 'exited', text: '退出', versionId: 'a', folder: 'D:/mc', launchId: 'l1' });
    assert.equal(launchStateForInstance(state.launchStates, 'a', 'D:/mc')?.status, 'exited');
    assert.equal(isLaunchActive(launchStateForInstance(state.launchStates, 'a', 'D:/mc')), false);
    assert.equal(activeGameLaunchStates(state.launchStates).length, 1);
    assert.equal(launchStateForInstance(state.launchStates, 'b', 'D:/mc')?.status, 'running');
});

test('启动按钮文案覆盖补全、等待窗口、运行与退出恢复', () => {
    assert.equal(launchButtonLabel(null, false), '启动');
    assert.equal(launchButtonLabel(null, true), '补全');
    assert.equal(launchButtonLabel({ status: 'launching', text: '' }, false, true), '补全中');
    assert.equal(launchButtonLabel({ status: 'launching', text: '' }, false, false), '启动中');
    assert.equal(launchButtonLabel({ status: 'waiting-window', text: '' }, false), '等待窗口出现');
    assert.equal(launchButtonLabel({ status: 'running', text: '' }, false), '运行中');
    assert.equal(launchButtonLabel({ status: 'exited', text: '' }, false), '启动');
    assert.equal(launchButtonLabel({ status: 'error', text: '' }, true), '补全');
});
