import test from 'node:test';
import assert from 'node:assert/strict';
import { loaderLabelOf, sortVersionsByRecent, matchesVersionQuery, groupVersionsByFolder } from '../src/modernUi.ts';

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
