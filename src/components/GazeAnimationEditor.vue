<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';
import UiGlyph from './UiGlyph.vue';
import {
    defaultGazeSettings,
    gazeDuration,
    gazeFrameAt,
    gazeFrameStart,
    gazeFlightPose,
    type GazeFrame,
    type GazeRect,
    type GazeSettings
} from '@shared/gaze';
import { drawGazeFace } from '../gazePaint';

const props = defineProps<{
    open: boolean;
    face: string;
    faceKey: string;
    settings?: GazeSettings;
    onSave: (settings: GazeSettings) => Promise<boolean>;
}>();
const emit = defineEmits<{ (e: 'close'): void }>();

const canvasEl = ref<HTMLCanvasElement>();
let canvasResizeObserver: ResizeObserver | undefined;
const draft = ref<GazeSettings>(defaultGazeSettings(props.faceKey));
const savedSnapshot = ref('');
const selectedId = ref('');
const playing = ref(false);
const previewFlight = ref(true);
const previewMs = ref(0);
const cropping = ref(false);
const saving = ref(false);
const error = ref('');
const hint = ref('');
const tool = ref<'region' | 'frame'>('region');
const askClose = ref(false);
const faceImage = ref<HTMLImageElement>();
let loadGeneration = 0;
let raf = 0;
let playStart = 0;
let playFrom = 0;
let pointerAction: 'select' | null = null;
let pointerStart = { x: 0, y: 0 };
let nextFrameId = 1;

const dirty = computed(() => savedSnapshot.value !== JSON.stringify(draft.value));
const selectedIndex = computed(() =>
    Math.max(0, draft.value.frames.findIndex((frame) => frame.id === selectedId.value))
);
const currentFrame = computed(() => draft.value.frames[selectedIndex.value] ?? draft.value.frames[0]);
const duration = computed(() => gazeDuration(draft.value));
const previewDuration = computed(() => duration.value + (previewFlight.value ? 700 : 0));
const previewSeconds = computed(() => (previewMs.value / 1000).toFixed(2));
const canPreview = computed(() => !!faceImage.value && draft.value.frames.length > 0);

function directionOf(frame: GazeFrame | undefined): 'left' | 'center' | 'right' {
    if (!frame) return 'center';
    if (frame.left && frame.right) return 'right';
    if (frame.left) return 'left';
    if (frame.right) return 'right';
    return 'center';
}
const currentDirection = computed(() => directionOf(currentFrame.value));

function clone<T>(value: T): T {
    return JSON.parse(JSON.stringify(value)) as T;
}
function stopPlayback() {
    playing.value = false;
    cancelAnimationFrame(raf);
    raf = 0;
}
function resetDraft() {
    stopPlayback();
    const source = props.settings?.faceKey === props.faceKey
        ? props.settings
        : defaultGazeSettings(props.faceKey);
    draft.value = clone(source);
    draft.value.faceKey = props.faceKey;
    savedSnapshot.value = JSON.stringify(draft.value);
    selectedId.value = draft.value.frames[0]?.id ?? '';
    previewMs.value = 0;
    tool.value = 'region';
    askClose.value = false;
    error.value = '';
    hint.value = '先在头像上框出两只眼睛，再用「看左 / 回正 / 看右」编排每一帧。';
    for (const frame of draft.value.frames) {
        const id = Number(frame.id.match(/^frame-(\d+)$/)?.[1] ?? 0);
        nextFrameId = Math.max(nextFrameId, id + 1);
    }
}
function loadFace() {
    const request = ++loadGeneration;
    faceImage.value = undefined;
    const image = new Image();
    image.onload = () => {
        if (request !== loadGeneration) return;
        faceImage.value = image;
        draw();
    };
    image.onerror = () => {
        if (request === loadGeneration) error.value = '头像加载失败，请重新导入皮肤。';
    };
    image.src = props.face;
}
watch(
    () => props.open,
    async (open) => {
        canvasResizeObserver?.disconnect();
        canvasResizeObserver = undefined;
        if (!open) {
            stopPlayback();
            return;
        }
        resetDraft();
        loadFace();
        await nextTick(draw);
        if (canvasEl.value) {
            canvasResizeObserver = new ResizeObserver(() => draw());
            canvasResizeObserver.observe(canvasEl.value);
        }
    },
    { immediate: true }
);

function draw() {
    const canvas = canvasEl.value;
    const image = faceImage.value;
    if (!canvas || !image || !props.open) return;
    const dpr = Math.min(devicePixelRatio || 1, 2);
    const width = canvas.clientWidth;
    const height = canvas.clientHeight;
    if (!width || !height) return;
    if (canvas.width !== Math.round(width * dpr) || canvas.height !== Math.round(height * dpr)) {
        canvas.width = Math.round(width * dpr);
        canvas.height = Math.round(height * dpr);
    }
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    const board = Math.min(width - 32, height - 32, 352);
    const flightMs = previewFlight.value ? Math.max(0, previewMs.value - duration.value) : 0;
    // 预览用小尺寸示意归位方向；真实启动的落点由主进程在 reveal 时实测。
    const target = previewFlight.value
        ? { x: width * 0.08, y: height * 0.1, width: 42, height: 42 }
        : null;
    const pose = gazeFlightPose(width, height, board, target, flightMs);
    drawGazeFace(ctx, {
        face: image,
        settings: draft.value,
        ...pose,
        elapsedMs: Math.min(previewMs.value, duration.value)
    });
    const region = draft.value.region;
    const rx = pose.x + region.x * pose.size;
    const ry = pose.y + region.y * pose.size;
    const rw = region.width * pose.size;
    const rh = region.height * pose.size;
    if (!playing.value && tool.value === 'region') {
        ctx.save();
        ctx.fillStyle = 'rgba(7, 10, 18, 0.45)';
        ctx.beginPath();
        ctx.rect(pose.x, pose.y, pose.size, pose.size);
        ctx.rect(rx, ry, rw, rh);
        ctx.clip('evenodd');
        ctx.fillRect(pose.x, pose.y, pose.size, pose.size);
        ctx.restore();
        ctx.save();
        ctx.strokeStyle = getComputedStyle(canvas).getPropertyValue('--accent').trim() || '#80bfff';
        ctx.lineWidth = 1.5;
        ctx.setLineDash([5, 4]);
        ctx.strokeRect(rx + 0.75, ry + 0.75, Math.max(0, rw - 1.5), Math.max(0, rh - 1.5));
        ctx.restore();
    }
}

function tick(now: number) {
    if (!playing.value) return;
    previewMs.value = Math.min(previewDuration.value, playFrom + now - playStart);
    draw();
    if (previewMs.value >= previewDuration.value) {
        stopPlayback();
        selectedId.value = gazeFrameAt(draft.value, previewMs.value).frame.id;
        return;
    }
    raf = requestAnimationFrame(tick);
}
function togglePlayback() {
    if (playing.value) {
        stopPlayback();
        return;
    }
    if (previewMs.value >= previewDuration.value) previewMs.value = 0;
    playing.value = true;
    playFrom = previewMs.value;
    playStart = performance.now();
    raf = requestAnimationFrame(tick);
}
function setPreviewMs(value: number) {
    stopPlayback();
    previewMs.value = Math.max(0, Math.min(previewDuration.value, value));
    selectedId.value = gazeFrameAt(draft.value, previewMs.value).frame.id;
    draw();
}
function selectFrame(id: string) {
    stopPlayback();
    selectedId.value = id;
    const index = draft.value.frames.findIndex((f) => f.id === id);
    const frame = draft.value.frames[index];
    // 停在"该帧已经看过去"的时刻：帧起点时眼睛还在缓动起始位置，
    // 直接取起点会看到上一帧的样子，容易误以为没动。
    const settled = Math.min(frame?.holdMs ?? 0, 520);
    previewMs.value = gazeFrameStart(draft.value, index) + Math.round(settled * 0.55);
    draw();
}
function markEdited() {
    stopPlayback();
    error.value = '';
    hint.value = '';
}
function setDirection(direction: 'left' | 'center' | 'right') {
    const index = selectedIndex.value;
    if (!draft.value.frames[index]) return;
    draft.value.frames[index] = {
        ...draft.value.frames[index],
        left: direction === 'left',
        right: direction === 'right'
    };
    markEdited();
    draw();
}
function updateHold(event: Event) {
    const index = selectedIndex.value;
    if (!draft.value.frames[index]) return;
    const value = Math.max(60, Math.min(3000, Number((event.target as HTMLInputElement).value)));
    draft.value.frames[index] = { ...draft.value.frames[index], holdMs: value };
    markEdited();
    selectFrame(selectedId.value);
}
function addFrame() {
    if (draft.value.frames.length >= 64) {
        error.value = '最多支持 64 个关键帧。';
        return;
    }
    const base = currentFrame.value;
    if (!base) return;
    markEdited();
    const frame: GazeFrame = { ...base, id: `frame-${nextFrameId++}`, holdMs: 260 };
    draft.value.frames.splice(selectedIndex.value + 1, 0, frame);
    selectFrame(frame.id);
}
function deleteFrame() {
    if (draft.value.frames.length <= 1) {
        error.value = '至少保留一个关键帧。';
        return;
    }
    markEdited();
    draft.value.frames.splice(selectedIndex.value, 1);
    const next = draft.value.frames[Math.min(selectedIndex.value, draft.value.frames.length - 1)];
    selectFrame(next.id);
}
function moveFrame(direction: number) {
    const index = selectedIndex.value;
    const target = index + direction;
    if (target < 0 || target >= draft.value.frames.length) return;
    markEdited();
    const [frame] = draft.value.frames.splice(index, 1);
    draft.value.frames.splice(target, 0, frame);
    selectFrame(frame.id);
}
function resetAnimation() {
    // 恢复默认 = 回到"每次启动随机看一边"，所以不带 custom 标记。
    draft.value = defaultGazeSettings(props.faceKey);
    draft.value.custom = false;
    draft.value.region =
        props.settings?.faceKey === props.faceKey
            ? props.settings?.region ?? draft.value.region
            : draft.value.region;
    selectedId.value = draft.value.frames[0].id;
    markEdited();
    hint.value = '已恢复默认（每次启动随机看一边），保存后生效。';
    selectFrame(selectedId.value);
}
function eventPoint(event: PointerEvent) {
    const rect = canvasEl.value!.getBoundingClientRect();
    const board = Math.min(rect.width - 32, rect.height - 32, 352);
    return {
        x: Math.max(0, Math.min(1, (event.clientX - rect.left - (rect.width - board) / 2) / board)),
        y: Math.max(0, Math.min(1, (event.clientY - rect.top - (rect.height - board) / 2) / board))
    };
}
function onPointerDown(event: PointerEvent) {
    if (!faceImage.value || playing.value || event.button !== 0 || tool.value !== 'region') return;
    canvasEl.value?.setPointerCapture(event.pointerId);
    pointerStart = eventPoint(event);
    pointerAction = 'select';
    cropping.value = true;
}
function onPointerMove(event: PointerEvent) {
    if (pointerAction !== 'select') return;
    const point = eventPoint(event);
    const x = Math.min(pointerStart.x, point.x);
    const y = Math.min(pointerStart.y, point.y);
    const region: GazeRect = {
        x,
        y,
        width: Math.max(1 / 64, Math.min(1 - x, Math.abs(point.x - pointerStart.x))),
        height: Math.max(1 / 64, Math.min(1 - y, Math.abs(point.y - pointerStart.y)))
    };
    draft.value.region = region;
    markEdited();
    draw();
}
function onPointerUp() {
    if (pointerAction === 'select') {
        pointerAction = null;
        cropping.value = false;
        tool.value = 'frame';
        hint.value = '选区已设置。用「看左 / 回正 / 看右」给每一帧定方向。';
    }
    draw();
}
function onGlobalKey(event: KeyboardEvent) {
    if (!props.open || event.isComposing || event.defaultPrevented) return;
    if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== 's') return;
    event.preventDefault();
    event.stopPropagation();
    void save();
}
async function save() {
    if (saving.value || !canPreview.value) return;
    stopPlayback();
    saving.value = true;
    error.value = '';
    try {
        const value = clone(draft.value);
        const ok = await props.onSave(value);
        if (!ok) throw new Error('设置保存失败，请重试。');
        savedSnapshot.value = JSON.stringify(value);
        hint.value = '已保存，下次启动时使用这套眼神动画。';
        askClose.value = false;
    } catch (e) {
        error.value = e instanceof Error ? e.message : String(e);
    } finally {
        saving.value = false;
    }
}
function closeRequest() {
    if (dirty.value) {
        stopPlayback();
        askClose.value = true;
    } else {
        emit('close');
    }
}
async function saveClose() {
    await save();
    if (!dirty.value) emit('close');
}
watch([draft, playing, tool], draw, { deep: true });
onBeforeUnmount(() => {
    stopPlayback();
    canvasResizeObserver?.disconnect();
    loadGeneration++;
});
</script>

<template>
    <Teleport to="body">
        <div v-if="open" class="modal-mask gaze-editor-mask" @keydown="onGlobalKey">
            <section class="modal gaze-editor" role="dialog" aria-modal="true" aria-label="编辑眼神启动动画" :inert="askClose">
                <header class="gaze-editor-header">
                    <div>
                        <h2>编辑眼神动画</h2>
                        <p class="muted">{{ dirty ? '有未保存更改' : '已与保存的配置同步' }} · 下次启动生效</p>
                    </div>
                    <button class="icon-btn" aria-label="关闭动画编辑器" title="关闭" data-modal-dismiss @click="closeRequest"><UiGlyph name="close" /></button>
                </header>
                <div class="gaze-editor-body">
                    <div class="gaze-stage-column">
                        <div class="gaze-tools" role="group" aria-label="动画编辑工具">
                            <button class="btn btn-ghost" :class="{ selected: tool === 'region' }" :aria-pressed="tool === 'region'" :disabled="playing" @click="tool = 'region'"><UiGlyph name="expand" />框选眼睛</button>
                            <button class="btn btn-ghost" :class="{ selected: tool === 'frame' }" :aria-pressed="tool === 'frame'" :disabled="playing" @click="tool = 'frame'"><UiGlyph name="eye" />编排帧</button>
                        </div>
                        <canvas
                            ref="canvasEl"
                            class="gaze-canvas"
                            :class="`tool-${tool}`"
                            role="img"
                            aria-label="头像动画编辑画布。先框出两只眼睛，再编排每一帧看向哪边。"
                            tabindex="0"
                            @pointerdown="onPointerDown"
                            @pointermove="onPointerMove"
                            @pointerup="onPointerUp"
                            @pointercancel="onPointerUp"
                        ></canvas>
                        <p class="gaze-stage-hint muted">{{ tool === 'region' ? '拖动框住两只眼睛（黑白像素所在区域）。' : '眼睛只在原地对调黑白像素，不产生位移。' }}</p>
                    </div>
                    <aside class="gaze-properties">
                        <section>
                            <h3>当前关键帧</h3>
                            <p class="muted">第 {{ selectedIndex + 1 }} / {{ draft.frames.length }} 帧</p>
                            <div class="gaze-direction" role="group" aria-label="本帧视线方向">
                                <button class="btn btn-ghost btn-sm" :class="{ selected: currentDirection === 'left' }" :aria-pressed="currentDirection === 'left'" @click="setDirection('left')"><UiGlyph name="arrow-left" />看左</button>
                                <button class="btn btn-ghost btn-sm" :class="{ selected: currentDirection === 'center' }" :aria-pressed="currentDirection === 'center'" @click="setDirection('center')">回正</button>
                                <button class="btn btn-ghost btn-sm" :class="{ selected: currentDirection === 'right' }" :aria-pressed="currentDirection === 'right'" @click="setDirection('right')">看右<UiGlyph name="arrow-right" /></button>
                            </div>
                            <label class="gaze-field"><span>本帧停留 <small>{{ currentFrame?.holdMs ?? 0 }} ms</small></span><input type="range" min="60" max="2000" step="20" :value="currentFrame?.holdMs ?? 0" aria-label="本帧停留时间" @input="updateHold" /></label>
                        </section>
                        <section class="gaze-edit-actions">
                            <button class="btn btn-ghost" @click="addFrame"><UiGlyph name="plus" />添加下一帧</button>
                            <button class="btn btn-ghost" @click="resetAnimation"><UiGlyph name="refresh" />恢复默认</button>
                        </section>
                        <p class="muted gaze-save-hint">只保存眼睛选区与每帧方向，不会改写原始皮肤。</p>
                    </aside>
                </div>
                <div class="gaze-timeline-panel">
                    <div class="gaze-playback">
                        <button class="btn btn-ghost btn-sm" :disabled="!canPreview" :aria-label="playing ? '暂停预览' : '播放预览'" @click="togglePlayback"><UiGlyph :name="playing ? 'pause' : 'play'" />{{ playing ? '暂停' : '预览' }}</button>
                        <span class="muted">{{ previewSeconds }} / {{ (previewDuration / 1000).toFixed(2) }} s</span>
                        <input type="range" min="0" :max="previewDuration" step="1" :value="previewMs" aria-label="动画播放进度" @input="setPreviewMs(Number(($event.target as HTMLInputElement).value))" />
                        <button class="btn btn-ghost btn-sm" :class="{ 'preview-flight-on': previewFlight }" :aria-pressed="previewFlight" @click="previewFlight = !previewFlight; setPreviewMs(0)">{{ previewFlight ? '含归位' : '仅眼神' }}</button>
                    </div>
                    <div class="gaze-timeline" role="list" aria-label="关键帧时间轴">
                        <div v-for="(frame, index) in draft.frames" :key="frame.id" class="gaze-frame" :class="{ selected: selectedId === frame.id }" role="listitem">
                            <button class="gaze-frame-select" :aria-label="`选择第 ${index + 1} 帧`" :aria-pressed="selectedId === frame.id" @click="selectFrame(frame.id)"><UiGlyph :name="directionOf(frame) === 'left' ? 'arrow-left' : directionOf(frame) === 'right' ? 'arrow-right' : 'eye'" :size="16" /><strong>{{ index + 1 }}</strong><small>{{ frame.holdMs }} ms</small></button>
                            <div class="gaze-frame-actions">
                                <button class="icon-btn" title="前移" aria-label="前移当前帧" :disabled="index === 0 || playing" @click="moveFrame(-1)"><UiGlyph name="chevron-left" :size="13" /></button>
                                <button class="icon-btn" title="后移" aria-label="后移当前帧" :disabled="index === draft.frames.length - 1 || playing" @click="moveFrame(1)"><UiGlyph name="chevron-right" :size="13" /></button>
                                <button class="icon-btn" title="删除" aria-label="删除当前帧" :disabled="draft.frames.length <= 1 || playing" @click="deleteFrame"><UiGlyph name="trash" :size="13" /></button>
                            </div>
                        </div>
                    </div>
                </div>
                <footer class="gaze-editor-footer">
                    <p class="muted" role="status">{{ error || hint }}</p>
                    <button class="btn btn-ghost" @click="closeRequest">取消</button>
                    <button class="btn btn-gold" :disabled="!dirty || saving || !canPreview" @click="save"><UiGlyph name="check" />{{ saving ? '保存中…' : '保存动画' }}</button>
                </footer>
            </section>
            <div v-if="askClose" class="gaze-confirm-mask">
                <section class="modal gaze-confirm" role="alertdialog" aria-modal="true" aria-label="保存动画更改">
                    <h2>动画尚未保存</h2>
                    <p>保存这套眼睛选区和关键帧后退出，或放弃本次修改。</p>
                    <div class="modal-actions">
                        <button class="btn btn-gold" @click="saveClose">保存并退出</button>
                        <button class="btn" @click="emit('close')">放弃更改</button>
                        <button class="btn" data-modal-initial-focus data-modal-dismiss @click="askClose = false">继续编辑</button>
                    </div>
                </section>
            </div>
        </div>
    </Teleport>
</template>

<style scoped>
.gaze-editor-mask { z-index: var(--z-workbench); }
.gaze-editor {
    width: min(1100px, calc(100vw - 40px));
    height: min(840px, calc(100dvh - 40px));
    max-height: calc(100dvh - 40px);
    padding: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
}
.gaze-editor-header { display: flex; align-items: center; justify-content: space-between; gap: var(--space-4); padding: var(--space-5) var(--space-5) var(--space-3); }
.gaze-editor-header h2 { margin: 0 0 var(--space-1); font-size: var(--text-xl); }
.gaze-editor-header p { color: var(--text-dim); font-size: var(--text-xs); }
.gaze-editor-body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: var(--space-4); padding: 0 var(--space-5); }
.gaze-stage-column { min-height: 0; display: flex; flex-direction: column; }
.gaze-tools { display: flex; gap: var(--space-2); margin-bottom: var(--space-3); }
.gaze-tools .btn { display: flex; align-items: center; gap: var(--space-2); }
.gaze-tools .selected, .gaze-direction .selected { border-color: var(--accent); background: var(--accent-soft); color: var(--text); }
.gaze-canvas { flex: 1; width: 100%; min-height: 180px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--card-2); touch-action: none; outline-offset: -3px; }
.gaze-canvas.tool-region { cursor: crosshair; }
.gaze-stage-hint { margin-top: var(--space-2); text-align: center; font-size: var(--text-xs); line-height: 1.6; }
.gaze-properties { min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: var(--space-4); padding-right: var(--space-1); }
.gaze-properties section { border-bottom: 1px solid var(--border); padding-bottom: var(--space-3); }
.gaze-properties h3 { margin-bottom: var(--space-2); font-size: var(--text-md); }
.gaze-properties section > p { font-size: var(--text-xs); }
.gaze-direction { display: flex; gap: var(--space-2); margin: var(--space-3) 0; }
.gaze-direction .btn { flex: 1; display: flex; justify-content: center; align-items: center; gap: var(--space-1); padding-inline: 6px; }
.gaze-field { display: block; margin-top: var(--space-3); }
.gaze-field > span { display: flex; justify-content: space-between; gap: var(--space-2); font-size: var(--text-xs); }
.gaze-field small { color: var(--text-dim); }
.gaze-field input { width: 100%; margin-top: var(--space-2); accent-color: var(--accent); }
.gaze-edit-actions { display: grid; gap: var(--space-2); }
.gaze-edit-actions .btn { display: flex; align-items: center; gap: var(--space-2); }
.gaze-save-hint { line-height: 1.7; }
.gaze-timeline-panel { flex-shrink: 0; padding: var(--space-3) var(--space-5) 0; }
.gaze-playback { display: flex; align-items: center; gap: var(--space-3); }
.gaze-playback .btn { display: flex; align-items: center; gap: var(--space-1); min-width: 82px; justify-content: center; }
.gaze-playback > span { font-size: var(--text-xs); font-variant-numeric: tabular-nums; }
.gaze-playback > input { flex: 1; min-width: 40px; accent-color: var(--accent); }
.preview-flight-on { color: var(--accent); border-color: var(--accent); }
.gaze-timeline { display: flex; gap: var(--space-2); overflow-x: auto; padding: var(--space-3) 0 var(--space-2); }
.gaze-frame { flex: 0 0 96px; border: 1px solid var(--border); border-radius: var(--radius-md); background: var(--card-2); }
.gaze-frame.selected { border-color: var(--accent); background: var(--accent-soft); }
.gaze-frame-select { width: 100%; min-height: 56px; display: grid; grid-template-columns: 20px 1fr; align-items: center; gap: 0 var(--space-1); border: 0; background: transparent; color: var(--text); padding: var(--space-2); cursor: pointer; text-align: left; }
.gaze-frame-select strong { font-size: var(--text-md); }
.gaze-frame-select small { grid-column: 1 / -1; color: var(--text-dim); font-size: var(--text-xs); }
.gaze-frame-actions { display: flex; justify-content: center; border-top: 1px solid var(--border); }
.gaze-frame-actions .icon-btn { width: 30px; height: 28px; }
.gaze-editor-footer { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3) var(--space-5) var(--space-4); }
.gaze-editor-footer > p { flex: 1; color: var(--text-dim); font-size: var(--text-xs); }
.gaze-editor-footer .btn { display: flex; align-items: center; gap: var(--space-2); }
.gaze-confirm-mask {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: var(--mask);
    -webkit-backdrop-filter: blur(8px);
    backdrop-filter: blur(8px);
}
.gaze-confirm { z-index: var(--z-modal); width: min(420px, calc(100vw - 40px)); }
@media (max-width: 1080px) {
    .gaze-editor { width: calc(100vw - 28px); height: calc(100dvh - 28px); max-height: calc(100dvh - 28px); }
    .gaze-editor-body { grid-template-columns: minmax(0, 1fr) 236px; gap: var(--space-3); padding: 0 var(--space-4); }
    .gaze-editor-header, .gaze-timeline-panel, .gaze-editor-footer { padding-left: var(--space-4); padding-right: var(--space-4); }
    .gaze-playback { flex-wrap: wrap; gap: var(--space-2); }
    .gaze-playback > input { flex-basis: 100%; order: 2; }
}
@media (max-height: 700px) {
    .gaze-editor-header { padding-top: var(--space-3); padding-bottom: var(--space-2); }
    .gaze-canvas { min-height: 120px; }
    .gaze-frame-select { min-height: 44px; }
}
</style>
