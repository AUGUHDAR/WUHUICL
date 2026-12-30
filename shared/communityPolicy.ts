import type { CommunityFile, CommunityKind, LoaderName } from './types';
import { compareVersions, normalizeLoader } from './modCompatibility';

function mcVersionFamily(version: string): number[] {
    const v = String(version ?? '').trim();
    const snap = /^(\d{2})w(\d{1,2})[a-e]?$/i.exec(v);
    if (snap) {
        const [yy, ww] = [Number(snap[1]), Number(snap[2])];
        if (yy >= 26) return [26, 0];
        if (yy === 25) return ww >= 41 ? [1, 21, 11] : [1, 21, 10];
        if (yy === 24) return [1, 21, 4];
        if (yy === 23) return [1, 20, 4];
        if (yy === 22) return [1, 19, 3];
        if (yy === 21) return [1, 18, 2];
        if (yy === 20) return ww >= 6 ? [1, 16, 5] : [1, 15, 2];
        if (yy === 19) return ww >= 41 ? [1, 15, 2] : [1, 14, 4];
        if (yy === 18) return [1, 14, 4];
        if (yy === 17) return ww >= 43 ? [1, 13] : [1, 12, 2];
        if (yy === 16) return ww >= 20 ? [1, 10, 2] : [1, 9, 4];
        if (yy === 15) return [1, 9];
        return [1, 8];
    }
    const base = v.split(/[\s-]/)[0];
    const parts = base.split('.').map((p) => (/^\d+$/.test(p) ? Number(p) : NaN));
    if (!parts.length || parts.some((p) => !Number.isFinite(p))) return [999];
    return parts;
}

function compareMcVersions(a: string, b: string): number {
    const fa = mcVersionFamily(a),
        fb = mcVersionFamily(b);
    for (let i = 0; i < Math.max(fa.length, fb.length); i++) {
        const d = (fa[i] ?? 0) - (fb[i] ?? 0);
        if (d) return Math.sign(d);
    }
    return 0;
}

export interface CommunityFileFilter {
    mcVersion?: string;
    loader?: LoaderName | '';
    kind?: CommunityKind;
}

/** Modrinth 用 loaders 同时标记模组加载器与资源文件类型。 */
export const MODRINTH_RESOURCE_LOADERS: Partial<Record<CommunityKind, string[]>> = {
    resourcepack: ['minecraft'],
    shader: ['iris', 'optifine', 'canvas', 'vanilla'],
    datapack: ['datapack']
};

export function usesCommunityLoader(kind?: CommunityKind): boolean {
    return !kind || kind === 'mod' || kind === 'modpack';
}

export function effectiveCommunityFilter(filter: CommunityFileFilter): CommunityFileFilter {
    return {
        ...filter,
        mcVersion: filter.mcVersion?.trim() || undefined,
        loader: usesCommunityLoader(filter.kind) ? filter.loader || undefined : undefined
    };
}

/**
 * 资源文件（资源包/光影包）的版本兼容：文件支持的版本列表里有 v 满足
 * v ≤ 实例版本 且同一 minor 线（1.21.x 任一 ≤ 1.21.4 即视为可用）。
 * 严格相等会把 Modrinth 的区间标记法（只标 1.21）误判为不支持。
 */
function resourceVersionCompatible(fileVersions: string[], instanceVersion: string): boolean {
    return fileVersions.some((v) => {
        const cmp = compareMcVersions(v, instanceVersion);
        if (cmp === 0) return true;
        if (cmp > 0) return false;
        // v < instance：同 minor 线（前面数字段完全一致，只多一个 patch）才兼容
        const a = v.split('.'),
            b = instanceVersion.split('.');
        return (
            a.length >= 2 &&
            b.length >= 2 &&
            a.slice(0, Math.max(1, a.length - 1)).join('.') ===
                b.slice(0, Math.max(1, a.length - 1)).join('.') &&
            a.length >= b.length
        );
    });
}

export function matchesCommunityFilter(file: CommunityFile, filter: CommunityFileFilter): boolean {
    filter = effectiveCommunityFilter(filter);
    const resourceLoaders = filter.kind && MODRINTH_RESOURCE_LOADERS[filter.kind];
    if (
        file.source === 'modrinth' &&
        resourceLoaders &&
        !file.loaders.some((l) => resourceLoaders.includes(l))
    )
        return false;
    const versionOk = !filter.mcVersion
        ? true
        : usesCommunityLoader(filter.kind)
          ? file.gameVersions.some((v) => compareVersions(v, filter.mcVersion!) === 0)
          : resourceVersionCompatible(file.gameVersions, filter.mcVersion);
    return (
        versionOk &&
        (!filter.loader ||
            file.loaders.some((l) => normalizeLoader(l) === normalizeLoader(filter.loader)))
    );
}

