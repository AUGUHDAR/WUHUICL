<script setup lang="ts">
/** 启动形象：两套开屏动画、皮肤头像、眼睛选区和关键帧的统一入口。 */
import { computed, onMounted, reactive, ref, watch, onUnmounted } from 'vue';
import SelectMenu from './SelectMenu.vue';
import UiGlyph from './UiGlyph.vue';
import GazeAnimationEditor from './GazeAnimationEditor.vue';
import { store, toast } from '../store';
import { updateSettings } from '../settingsUpdates';
import { errText, getFaceKey, getSkinAvatar, resetFaceImage, saveFaceImage } from '../api';
import { managedImageUrl } from '../managedAssets';
import { renderSkinHead } from '../skin-render';
import { skinRevision } from '../skinRevision';
import { normalizeGazeSettings, type GazeSettings, type SplashAnimationMode } from '@shared/gaze';
import defaultFace from '../assets/splash-face.png';

type Slot = 'splash' | 'logo';
type FaceSource = 'default' | 'account' | 'custom';
const slots: { key: Slot; title: string; desc: string }[] = [
    { key: 'splash', title: '开屏头像', desc: '启动页与眼神编辑使用的头像；更改后下次启动生效' },
    { key: 'logo', title: '左上角图标', desc: '侧边栏顶部的应用头像；点击仍可打开互动彩蛋' }
];
const sourceOf = (slot: Slot): FaceSource =>
    store.settings?.[slot === 'splash' ? 'splashFaceSource' : 'logoFaceSource'] ?? 'default';
const pathOf = (slot: Slot): string =>
    store.settings?.[slot === 'splash' ? 'splashFacePath' : 'logoFacePath'] ?? '';
const busy: Record<Slot, boolean> = reactive({ splash: false, logo: false });
const loading: Record<Slot, boolean> = reactive({ splash: false, logo: false });
const error: Record<Slot, string> = reactive({ splash: '', logo: '' });
const preview: Record<Slot, string> = reactive({ splash: '', logo: '' });
const generation: Record<Slot, number> = { splash: 0, logo: 0 };
const isAndroid = window.kamucl.platform === 'android';
const animation = computed(() => store.settings?.splashAnimation ?? 'tiles');
/**
 * 眼神归位是一条连贯动画（中央张望 → 缩小到左上角），
 * 所以开屏头像与左上角图标必然是同一个形象，只给一份设置。
 * 像素碎块动画与界面图标无关，仍保留两份独立设置。
 */
const linkedFace = computed(() => animation.value === 'gaze');
const visibleSlots = computed(() =>
    linkedFace.value ? slots.filter((s) => s.key === 'splash') : slots
);
const sourceOptions = computed(() => [
    { value: 'default', label: '默认形象' },
    {
        value: 'account', label: '当前账号皮肤',
        description: store.selectedAccount ? '跟随当前登录账号的皮肤' : '请先在账号页登录',
        disabled: !store.selectedAccount
    },
    { value: 'custom', label: '导入皮肤…', description: '支持 64×64 / 64×32 PNG' }
]);
const animationOptions = [
    { value: 'tiles', label: '像素碎块', description: '原有全屏碎块拼合动画' },
    { value: 'gaze', label: '眼神归位', description: '左右张望后缩小到左上角', disabled: isAndroid, disabledReason: '移动端使用单窗口，没有独立开屏页' }
];

function fieldNames(slot: Slot) {
    return slot === 'splash'
        ? { source: 'splashFaceSource', path: 'splashFacePath' } as const
        : { source: 'logoFaceSource', path: 'logoFacePath' } as const;
}
async function patchSource(slot: Slot, source: FaceSource, path?: string) {
    busy[slot] = true;
    error[slot] = '';
    try {
        const names = fieldNames(slot);
        const nextPath = path ?? (source === 'default' ? '' : pathOf(slot));
        const patch: Record<string, unknown> = {
            [names.source]: source,
            [names.path]: nextPath
        };
        // 眼神归位下只给一份设置：把它同时写到左上角图标，
        // 保证动画归位后界面里就是同一个头像，不会跳变。
        if (slot === 'splash' && linkedFace.value) {
            patch.logoFaceSource = source;
            patch.logoFacePath = nextPath;
        }
        await updateSettings(patch as Parameters<typeof updateSettings>[0]);
        return true;
    } catch (e) {
        error[slot] = errText(e);
        return false;
    } finally {
        busy[slot] = false;
    }
}
async function onSourceChange(slot: Slot, next: FaceSource) {
    if (next === 'custom' && !pathOf(slot)) {
        pickUpload(slot);
        return;
    }
    if (next === 'default' && pathOf(slot)) void resetFaceImage(slot);
    if (await patchSource(slot, next)) {
        await renderPreview(slot);
        if (slot === 'splash' && animation.value === 'gaze') await openEditor();
    }
}
async function onReset(slot: Slot) {
    if (slot === 'splash') {
        await resetFaceImage('account');
        await updateSettings({ splashGaze: undefined });
    }
    void resetFaceImage(slot);
    await patchSource(slot, 'default');
}
function changeAnimation(value: SplashAnimationMode) {
    void updateSettings({ splashAnimation: value }).catch((e) => { error.splash = errText(e); });
}

const fileInput = ref<HTMLInputElement>();
let uploadSlot: Slot = 'splash';
function pickUpload(slot: Slot) {
    uploadSlot = slot;
    fileInput.value?.click();
}
function loadImage(src: string): Promise<HTMLImageElement> {
    return new Promise((resolve, reject) => {
        const img = new Image();
        img.onload = () => resolve(img);
        img.onerror = () => reject(new Error('皮肤图片无法加载'));
        img.src = src;
    });
}
async function onFile(e: Event) {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    const slot = uploadSlot;
    busy[slot] = true;
    error[slot] = '';
    try {
        const dataUrl = await new Promise<string>((resolve, reject) => {
            const reader = new FileReader();
            reader.onload = () => resolve(String(reader.result));
            reader.onerror = () => reject(new Error('皮肤文件读取失败'));
            reader.readAsDataURL(file);
        });
        const img = await loadImage(dataUrl);
        if (img.width !== 64 || (img.height !== 64 && img.height !== 32))
            throw new Error('皮肤必须是 64×64（或旧版 64×32）的 PNG 图片');
        const head = await renderSkinHead(img, 256);
        if (!head) throw new Error('头像生成失败，请检查皮肤 PNG');
        const path = await saveFaceImage(head, slot);
        const names = fieldNames(slot);
        await updateSettings({ [names.source]: 'custom', [names.path]: path });
        preview[slot] = head;
        if (slot === 'splash' && animation.value === 'gaze') await openEditor(head);
    } catch (e) {
        error[slot] = errText(e);
    } finally {
        busy[slot] = false;
    }
}

async function renderPreview(slot: Slot) {
    const request = ++generation[slot];
    const source = sourceOf(slot);
    loading[slot] = true;
    error[slot] = '';
    try {
        if (slot === 'splash' && animation.value === 'gaze') {
            await renderPreview('logo');
            if (request !== generation[slot]) return;
        }
        if (source === 'custom') {
            preview[slot] = pathOf(slot) ? managedImageUrl(pathOf(slot)) : defaultFace;
            return;
        }
        if (source === 'account') {
            const account = store.selectedAccount;
            if (!account) {
                preview[slot] = defaultFace;
                return;
            }
            const data = await getSkinAvatar(account.id);
            if (request !== generation[slot]) return;
            const head = data ? await renderSkinHead(data, 256) : '';
            if (!head) {
                throw new Error('账号头像读取失败，请重试或切换头像来源');
            }
            preview[slot] = head;
            // 缓存启动页需要的本地头像，启动时不做皮肤站请求。
            const path = await saveFaceImage(head, 'account').catch(() => '');
            if (request === generation[slot] && path && sourceOf('splash') === 'account' && pathOf('splash') !== path) {
                await updateSettings({ splashFacePath: path }).catch((e) => { error.splash = errText(e); });
            }
            return;
        }
        preview[slot] = defaultFace;
    } catch (e) {
        if (request === generation[slot]) {
            preview[slot] = defaultFace;
            error[slot] = errText(e);
        }
    } finally {
        if (request === generation[slot]) loading[slot] = false;
    }
}
watch(
    [
        () => sourceOf('splash'), () => sourceOf('logo'),
        () => store.selectedAccount?.id, skinRevision
    ],
    () => {
        void renderPreview('splash');
        void renderPreview('logo');
    },
    { immediate: true }
);

const editorOpen = ref(false);
const editorFace = ref(defaultFace);
const editorKey = ref('');
let defaultKey = '';
onMounted(async () => {
    try {
        const response = await fetch(defaultFace);
        const bytes = await response.arrayBuffer();
        const hash = await crypto.subtle.digest('SHA-256', bytes);
        defaultKey = [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, '0')).join('');
    } catch (e) {
        error.splash = '默认头像指纹读取失败：' + errText(e);
    }
});
async function openEditor(face?: string) {
    error.splash = '';
    try {
        if (sourceOf('splash') === 'default' && !defaultKey) {
            const response = await fetch(defaultFace);
            const hash = await crypto.subtle.digest('SHA-256', await response.arrayBuffer());
            defaultKey = [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, '0')).join('');
        }
        editorFace.value = face ?? preview.splash ?? defaultFace;
        editorKey.value = sourceOf('splash') === 'default'
            ? defaultKey || store.settings?.splashGaze?.faceKey || ''
            : await getFaceKey(pathOf('splash'));
        editorOpen.value = true;
    } catch (e) {
        error.splash = '无法读取头像，请重新导入：' + errText(e);
    }
}
async function saveGaze(settings: GazeSettings) {
    try {
        // 标记为自定义：之后每次启动都照用这套帧，不再随机选边。
        await updateSettings({
            splashGaze: { ...normalizeGazeSettings(settings, editorKey.value), custom: true }
        });
        toast('眼神动画已保存，下次启动生效', 'success');
        return true;
    } catch (e) {
        error.splash = errText(e);
        return false;
    }
}
onUnmounted(() => {
    generation.splash++;
    generation.logo++;
});
</script>

<template>
    <div class="brand-face-settings">
    <details data-ui="BrandFaceCard:root" class="card group collapse setting-target" data-section="brand-face">
        <summary data-ui="BrandFaceCard:head" class="collapse-head">
            <h3 data-ui="BrandFaceCard:title" class="group-title">启动形象</h3>
            <span data-ui="BrandFaceCard:arrow" class="collapse-arrow" aria-hidden="true"></span>
        </summary>
        <div data-ui="BrandFaceCard:body" class="collapse-body">
            <p class="muted group-hint">选择开屏方式，使用账号皮肤或导入自己的皮肤。所有更改在下次启动时生效。</p>
            <div class="animation-setting">
                <span class="animation-preview" :aria-busy="loading.splash">
                    <img v-if="preview.splash" class="animation-preview-img" :src="preview.splash" alt="开屏动画头像预览" />
                    <span v-else class="spin" aria-label="正在读取开屏头像"></span>
                </span>
                <div class="animation-main">
                    <strong>开屏动画</strong>
                    <small class="muted">{{ animation === 'gaze' ? '中央头像左右张望（像素换眼），随后缩小到左上角。' : '像素碎块散满屏幕，再飞回中央拼成头像。' }}</small>
                    <div class="animation-controls">
                        <SelectMenu :model-value="animation" :options="animationOptions" aria-label="开屏动画" @update:model-value="changeAnimation($event as SplashAnimationMode)" />
                        <button v-if="animation === 'gaze'" class="btn btn-ghost" :disabled="isAndroid" @click="openEditor()"><UiGlyph name="eye" />编辑眼睛与帧</button>
                    </div>
                </div>
            </div>
            <div v-for="s in visibleSlots" :key="s.key" class="face-row">
                <span class="face-preview" :aria-busy="loading[s.key]">
                    <img v-if="preview[s.key]" class="face-preview-img" :src="preview[s.key]" :alt="s.title + '预览'" />
                    <span v-else class="spin" :aria-label="'正在读取' + s.title"></span>
                </span>
                <div class="face-main">
                    <strong>{{ s.title }}</strong>
                    <small v-if="loading[s.key]" class="muted" role="status">正在读取头像…</small>
                    <small class="muted">{{ s.desc }}</small>
                    <div class="face-controls">
                        <SelectMenu class="face-source-select" :model-value="sourceOf(s.key)" :options="sourceOptions" :disabled="busy[s.key]" :aria-label="s.title + '来源'" @update:model-value="onSourceChange(s.key, $event as FaceSource)" />
                        <button v-if="sourceOf(s.key) === 'custom'" class="btn btn-ghost btn-sm" :disabled="busy[s.key]" @click="pickUpload(s.key)">重新导入</button>
                        <button v-if="sourceOf(s.key) !== 'default'" class="btn btn-ghost btn-sm" :disabled="busy[s.key]" @click="onReset(s.key)">恢复默认</button>
                    </div>
                    <small v-if="s.key === 'splash' && sourceOf('splash') === 'account'" class="muted face-note">预览时自动缓存皮肤，供下次开屏离线使用。</small>
                    <small v-if="s.key === 'splash' && linkedFace" class="muted face-note">开屏动画会缩小到这个头像的位置，界面左上角同时使用它。</small>
                    <small v-if="error[s.key]" class="face-error" role="alert">
                        {{ error[s.key] }}
                        <button class="btn btn-ghost btn-sm" @click="renderPreview(s.key)">重试</button>
                    </small>
                </div>
            </div>
            <input ref="fileInput" class="face-file-input" type="file" accept="image/png" @change="onFile" />
        </div>
    </details>
    <GazeAnimationEditor :open="editorOpen" :face="editorFace" :face-key="editorKey" :settings="store.settings?.splashGaze" :on-save="saveGaze" @close="editorOpen = false" />
    </div>
</template>

<style scoped>
.animation-setting { display: flex; gap: var(--space-4); padding: 0 0 var(--space-4); border-bottom: 1px solid var(--border); }
.animation-preview { width: 88px; height: 88px; flex-shrink: 0; display: grid; place-items: center; overflow: hidden; border: 1px solid var(--border); border-radius: var(--radius-md); background: var(--card-2); image-rendering: pixelated; }
.animation-preview-img { width: 100%; height: 100%; object-fit: contain; }
.animation-main { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-2); min-width: 0; }
.animation-main > small { font-size: var(--text-xs); line-height: 1.6; }
.animation-controls { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); }
.animation-controls > :first-child { width: 200px; }
.animation-controls .btn { display: flex; align-items: center; gap: var(--space-2); }
.sync-logo { display: flex; align-items: flex-start; gap: var(--space-2); cursor: pointer; font-size: var(--text-xs); line-height: 1.6; color: var(--text-dim); }
.face-row { display: flex; gap: var(--space-4); align-items: flex-start; padding: var(--space-3) 0; }
.face-row + .face-row { border-top: 1px solid var(--border); }
.face-preview { width: 64px; height: 64px; display: grid; place-items: center; overflow: hidden; border-radius: var(--radius-md); image-rendering: pixelated; flex-shrink: 0; background: var(--card-2); }
.face-preview-img { width: 100%; height: 100%; object-fit: contain; }
.face-main { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
.face-main strong { font-size: var(--text-md); }
.face-main small { font-size: var(--text-xs); line-height: 1.6; }
.face-controls { display: flex; gap: var(--space-2); align-items: center; flex-wrap: wrap; margin-top: var(--space-1); }
.face-controls .face-source-select { width: 200px; max-width: 100%; }
.face-note { margin-top: var(--space-1); }
.face-error { color: var(--danger); font-size: var(--text-xs); line-height: 1.6; }
.face-file-input { display: none; }
</style>
