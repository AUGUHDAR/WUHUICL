export const LOADER_LABELS: Record<string, string> = {
    forge: 'Forge',
    fabric: 'Fabric',
    quilt: 'Quilt',
    neoforge: 'NeoForge'
};

/** 玩家向加载器名称；未知或缺失一律按原版显示 */
export function loaderLabelOf(loader?: string | null): string {
    if (!loader) return '原版';
    return LOADER_LABELS[loader] || loader;
}

/** 按最近启动时间倒序；没有记录的排在后面并保持原顺序，不修改输入 */
export function sortVersionsByRecent<T extends { id: string }>(
    versions: T[],
    lastPlayed: Record<string, number | string | undefined>
): T[] {
    return versions
        .map((v, i) => ({ v, i }))
        .sort((a, b) => {
            const ta = Number(lastPlayed[a.v.id]) || 0;
            const tb = Number(lastPlayed[b.v.id]) || 0;
            if (ta !== tb) return tb - ta;
            return a.i - b.i;
        })
        .map((x) => x.v);
}
