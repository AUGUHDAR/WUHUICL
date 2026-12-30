import type { CommunitySource } from './types';
export interface ModFavorite {
    key: string;
    name: string;
    iconUrl?: string;
    source?: CommunitySource;
    projectId?: string;
    sha1?: string;
    sha1s?: string[];
    added: number;
}
/** Remote artwork only: never load local files or credentials from a favorite. */
export function favoriteIconUrl(value: unknown): string | undefined {
    if (typeof value !== 'string' || value.length > 2048) return;
    try {
        const url = new URL(value);
        if (url.protocol === 'https:' && !url.username && !url.password) return url.href;
    } catch {}
}
export interface FavoriteSelection {
    source: CommunitySource;
    projectId: string;
    fileId: string;
}
export type FavoriteSkipReason =
    | 'incompatible'
    | 'unlinked'
    | 'unreliable'
    | 'query-error'
    | 'deselected'
    | 'base-only';
export interface FavoriteVersionResult {
    files: import('./types').CommunityFile[];
    status: 'available' | 'incompatible' | 'unreliable';
}
export interface FavoriteInstallSkip {
    key: string;
    name: string;
    reason: FavoriteSkipReason;
    message?: string;
}
export interface FavoriteInstallIntent {
    enabled: true;
    /** Snapshot the projects shown when this task was accepted; later favorite changes do not retarget it. */
    expected: Array<{ key: string; name: string }>;
    approvedSkips: FavoriteInstallSkip[];
    /** The user explicitly chose to continue without any favorite MODs. Other installation options remain independent. */
    baseOnly?: boolean;
}
export interface FavoriteInstallResult {
    requested: number;
    selected: number;
    installed: number;
    dependencies: number;
    skipped: FavoriteInstallSkip[];
    baseOnly: boolean;
    folder: string;
    instanceId: string;
    modsDirectory: string;
    verifiedFiles: Array<{
        fileName: string;
        sha1: string;
        source?: CommunitySource;
        projectId?: string;
    }>;
}

/** A checked feature must not silently become an empty request after a failed query. Legacy selections remain supported. */
export function favoriteKey(value: { source?: string; projectId?: string; sha1?: string }): string {
    if (
        (value.source === 'modrinth' || value.source === 'curseforge') &&
        /^[a-zA-Z0-9_-]{1,100}$/.test(value.projectId || '')
    )
        return `${value.source}:${value.projectId}`;
    if (/^[a-f0-9]{40}$/i.test(value.sha1 || '')) return `sha1:${value.sha1!.toLowerCase()}`;
    throw new Error('收藏缺少可信项目或文件标识');
}

export interface FavoriteFilter {
    keyword: string;
    source: 'all' | CommunitySource | 'unlinked';
    sort: 'newest' | 'oldest' | 'name';
}
/** Linking is a merge: older local records and every known file hash remain represented. */
