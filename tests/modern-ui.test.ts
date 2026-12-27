import test from 'node:test';
import assert from 'node:assert/strict';
import { loaderLabelOf, sortVersionsByRecent } from '../src/modernUi.ts';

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
