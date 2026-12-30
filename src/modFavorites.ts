import { ref } from 'vue';
import type { ModFavorite } from '@shared/modFavorites';
import { errText } from './api';
import { toast } from './store';
export const favorites = ref<ModFavorite[]>([]);
export const favoriteBusy = ref(new Set<string>());
/** Keep exact rejection text beside the affected controls, including inside dialogs. */
export const favoriteErrors = ref(new Map<string, string>());
export function clearFavoriteErrors(keys: string[]): void {
    const next = new Map(favoriteErrors.value);
    for (const key of keys) next.delete(key);
    favoriteErrors.value = next;
}
let writeQueue: Promise<unknown> = Promise.resolve();
let readGeneration = 0;
let writeGeneration = 0;
let activeRead: Promise<{ list: ModFavorite[]; writes: number }> | undefined;

/** A delayed list response cannot replace a newer favorite mutation. */
/** Every page writes through one queue; different projects cannot overwrite each other's snapshots. */
async function mutateFavorite(
    key: string | string[],
    request: () => Promise<ModFavorite[]>
): Promise<boolean> {
    const keys = [...new Set(Array.isArray(key) ? key : [key])];
    if (!keys.length || keys.some((value) => favoriteBusy.value.has(value))) return false;
    clearFavoriteErrors(keys);
    favoriteBusy.value = new Set([...favoriteBusy.value, ...keys]);
    const initialRead = activeRead;
    const job = writeQueue.then(async () => {
        const loaded = await initialRead?.catch(() => undefined);
        if (loaded && loaded.writes === writeGeneration) favorites.value = loaded.list;
        writeGeneration++;
        readGeneration++;
        favorites.value = await request();
        return true;
    });
    writeQueue = job.catch(() => {});
    try {
        return await job;
    } catch (e) {
        const message = errText(e),
            errors = new Map(favoriteErrors.value);
        for (const key of keys) errors.set(key, message);
        favoriteErrors.value = errors;
        toast(message, 'error');
        return false;
    } finally {
        const next = new Set(favoriteBusy.value);
        for (const value of keys) next.delete(value);
        favoriteBusy.value = next;
    }
}

export function toggleProject(
    source: string,
    projectId: string,
    name: string,
    iconUrl?: string
): Promise<boolean> {
    const key = source + ':' + projectId;
    return mutateFavorite(
        key,
        () =>
            window.kamucl.invoke(
                'mods:favorite',
                { source, projectId, name, iconUrl },
                !favorites.value.some((f) => f.key === key)
            ) as Promise<ModFavorite[]>
    );
}

