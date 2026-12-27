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

export interface VersionRow {
    id: string;
    mcVersion: string;
    loader?: 'forge' | 'fabric' | 'quilt' | 'neoforge';
    loaderVersion?: string;
    modpackName?: string;
    modpackVersion?: string;
    folder?: string;
    [key: string]: unknown;
}

const normFolder = (value?: string) => (value || '').replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase();

/** 版本列表搜索：名称、ID、MC 版本、加载器与整合包名均匹配 */
export function matchesVersionQuery(v: VersionRow, query: string): boolean {
    const q = query.trim().toLowerCase();
    if (!q) return true;
    const hay = [v.id, v.mcVersion, v.loader, loaderLabelOf(v.loader), v.modpackName, v.modpackVersion]
        .filter(Boolean)
        .join(' ')
        .toLowerCase();
    return hay.includes(q);
}

/** 按文件夹分组：当前活动文件夹排最前，其余保持首次出现顺序 */
export function groupVersionsByFolder<T extends VersionRow>(
    items: T[],
    activeFolder?: string
): Array<{ folder: string; items: T[]; active: boolean }> {
    const activeKey = normFolder(activeFolder);
    const map = new Map<string, T[]>();
    for (const item of items) {
        const key = normFolder(item.folder);
        if (!map.has(key)) map.set(key, []);
        map.get(key)!.push(item);
    }
    const groups = [...map.entries()].map(([key, list]) => {
        const folder = list[0]?.folder || '';
        return { folder, items: list, active: !!activeKey && key === activeKey };
    });
    return groups.sort((a, b) => Number(b.active) - Number(a.active));
}
