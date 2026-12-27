/**
 * 启动阶段的皮肤/披风档案共享缓存：
 * 启动骨架里的 3D 皮肤动画与下方首页的 3D 预览共用同一次 skin:profile 请求，
 * 避免两边各自拉取、一边已经显示真实皮肤而另一边还是史蒂夫再二次加载。
 */
import { ref } from 'vue';
import { getSkinProfile } from './api';
import { skinRevision } from './skinRevision';
import { store } from './store';
import type { ProfileSkins } from '@shared/types';

/** 最近一次共享拉取得到的档案（响应式，晚到的结果也能同步给两边） */
export const sharedSkinProfile = ref<ProfileSkins | null>(null);

let generation = 0;
let activeKey = '';
let activeValue: ProfileSkins | null = null;
let activePromise: Promise<ProfileSkins | null> | null = null;
let cachedRevision = -1;

function syncRevision() {
    if (cachedRevision === skinRevision.value) return;
    cachedRevision = skinRevision.value;
    generation++;
    activeKey = '';
    activeValue = null;
    activePromise = null;
    sharedSkinProfile.value = null;
}

/** 同一账号在皮肤版本未变时复用同一个请求/结果；换号或换肤后才重新拉取。 */
export function loadSharedSkinProfile(accountId?: string): Promise<ProfileSkins | null> {
    syncRevision();
    const key = accountId ?? '';
    if (!key) return Promise.resolve(null);
    if (activeKey === key) return activePromise ?? Promise.resolve(activeValue);

    generation++;
    const gen = generation;
    activeKey = key;
    activeValue = null;
    activePromise = null;
    sharedSkinProfile.value = null;
    const request = getSkinProfile(false)
        .then((profile) => {
            if (gen === generation) {
                activeValue = profile;
                sharedSkinProfile.value = profile;
            }
            return profile;
        })
        .catch(() => null)
        .finally(() => {
            if (activePromise === request) activePromise = null;
        });
    activePromise = request;
    return request;
}

/**
 * 启动阶段专用：等当前选中账号出现后再发共享请求；最多等待 timeoutMs，
 * 超时先让调用方用默认皮肤继续，晚到的结果仍会写回 sharedSkinProfile。
 */
export async function loadBootSkinProfile(
    timeoutMs = 2200
): Promise<ProfileSkins | null> {
    const started = performance.now();
    let id = store.selectedAccount?.id;
    while (!id && performance.now() - started < timeoutMs) {
        await new Promise<void>((resolve) => window.setTimeout(resolve, 20));
        id = store.selectedAccount?.id;
    }
    if (!id) return null;
    const remaining = Math.max(0, timeoutMs - (performance.now() - started));
    const request = loadSharedSkinProfile(id);
    let timer = 0;
    return Promise.race([
        request,
        new Promise<ProfileSkins | null>((resolve) => {
            timer = window.setTimeout(() => resolve(sharedSkinProfile.value), remaining);
        })
    ]).finally(() => window.clearTimeout(timer));
}