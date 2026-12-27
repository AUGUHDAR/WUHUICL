/**
 * 轻量前端网络缓存（PCL 式“先秒开、后台再刷新”）：
 * - 内存 Map + localStorage 双层，按 key 存时间戳；重启启动器也能直接读到上次结果
 * - 支持 TTL“新鲜期”；过期后仍可取出旧值先展示（stale-while-revalidate），再静默请求新数据
 * - 同一 key 的并发请求自动去重
 * - localStorage 写入失败（配额满）静默降级为仅内存缓存
 */
interface CacheEntry<T> {
    value: T;
    at: number;
}

const PREFIX = 'wuhuicl.cache.v1:';
const MAX_PERSISTED = 60;
const memory = new Map<string, CacheEntry<unknown>>();
const inflight = new Map<string, Promise<unknown>>();

export interface CacheHit<T> {
    value: T;
    /** 是否仍在新鲜期内（true=不用发请求，false=可先展示再后台刷新） */
    fresh: boolean;
    age: number;
}

function isEnvelope(value: unknown): value is CacheEntry<unknown> {
    return (
        !!value &&
        typeof value === 'object' &&
        'value' in value &&
        'at' in value &&
        typeof (value as CacheEntry<unknown>).at === 'number'
    );
}

export function cacheGet<T>(key: string, maxAgeMs: number): CacheHit<T> | null {
    let entry = memory.get(key) as CacheEntry<T> | undefined;
    if (!entry) {
        try {
            const raw = localStorage.getItem(PREFIX + key);
            if (raw) {
                const parsed: unknown = JSON.parse(raw);
                if (isEnvelope(parsed)) {
                    entry = parsed as CacheEntry<T>;
                    memory.set(key, entry);
                }
            }
        } catch {
            /* 损坏/不可读的缓存当作未命中 */
        }
    }
    if (!entry) return null;
    const age = Date.now() - entry.at;
    return { value: entry.value, fresh: age <= maxAgeMs, age };
}

function prunePersisted() {
    try {
        const keys: Array<{ key: string; at: number }> = [];
        for (let i = 0; i < localStorage.length; i += 1) {
            const full = localStorage.key(i);
            if (!full?.startsWith(PREFIX)) continue;
            let at = 0;
            try {
                const parsed: unknown = JSON.parse(localStorage.getItem(full) || 'null');
                if (isEnvelope(parsed)) at = parsed.at;
            } catch {
                /* ignore */
            }
            keys.push({ key: full, at });
        }
        if (keys.length <= MAX_PERSISTED) return;
        keys.sort((a, b) => a.at - b.at);
        for (const item of keys.slice(0, keys.length - MAX_PERSISTED)) {
            localStorage.removeItem(item.key);
        }
    } catch {
        /* ignore */
    }
}

export function cacheSet<T>(key: string, value: T, persist = true): void {
    const entry: CacheEntry<T> = { value, at: Date.now() };
    memory.set(key, entry);
    if (!persist) return;
    try {
        const raw = JSON.stringify(entry);
        if (raw.length > 300_000) return;
        localStorage.setItem(PREFIX + key, raw);
        prunePersisted();
    } catch {
        /* 配额满或不可用时只留内存缓存 */
    }
}

export function cacheDelete(key: string): void {
    memory.delete(key);
    try {
        localStorage.removeItem(PREFIX + key);
    } catch {
        /* ignore */
    }
}

export async function cachedFetch<T>(
    key: string,
    maxAgeMs: number,
    fetcher: () => Promise<T>,
    opts: { persist?: boolean; force?: boolean; staleFallback?: boolean } = {}
): Promise<{ value: T; fromCache: boolean; stale: boolean }> {
    if (!opts.force) {
        const hit = cacheGet<T>(key, maxAgeMs);
        if (hit?.fresh) return { value: hit.value, fromCache: true, stale: false };
    }
    const existing = inflight.get(key) as Promise<T> | undefined;
    if (existing) {
        const value = await existing;
        return { value, fromCache: true, stale: false };
    }
    const anyHit = cacheGet<T>(key, Number.POSITIVE_INFINITY);
    let request!: Promise<T>;
    request = fetcher()
        .then((value) => {
            cacheSet(key, value, opts.persist !== false);
            return value;
        })
        .catch((error) => {
            if (anyHit && opts.staleFallback !== false) return anyHit.value;
            throw error;
        })
        .finally(() => {
            if (inflight.get(key) === request) inflight.delete(key);
        });
    inflight.set(key, request);
    const value = await request;
    return { value, fromCache: false, stale: !!anyHit };
}