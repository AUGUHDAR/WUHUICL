import faceUrl from './assets/splash-face.png';
import { invoke } from '@tauri-apps/api/core';
import type { BootState, BootPoint } from '@shared/startup';
import { type SplashReveal, type SplashBootConfig } from '@shared/gaze';
import { createTileSplash } from './splashTiles';
import { createGazeSplash } from './splashGaze';
import type { SplashController } from './splashController';
import './splash.css';

const bridge = window.kamuclSplash;
const canvas = document.querySelector<HTMLCanvasElement>('#glass')!;
const ctx = canvas.getContext('2d', { alpha: true })!;
const stage = document.querySelector<HTMLSpanElement>('#stage')!;
/** 整张加载卡（含背景与两行文字）。掉落必须作用在它身上，不能只作用在 #stage 那行字上。 */
const caption = document.querySelector<HTMLElement>('#caption')!;
const config: SplashBootConfig | undefined = window.__KAMUCL_SPLASH_CONFIG__;
const reduced = config?.reducedMotion === true || matchMedia('(prefers-reduced-motion: reduce)').matches;
const face = new Image();
const labels = ['读取配置', '加载账户', '扫描游戏实例', '加载首页图片、Java 与皮肤', '准备首帧'];
let controller: SplashController | null = null;
let pendingState: BootState = { completed: [], ready: false };
let pendingPointer: BootPoint | null = null;
let pendingReveal: SplashReveal | null = null;

const offState = bridge.onState((state) => {
    pendingState = state;
    controller?.setState(state);
    stage.textContent = state.ready ? '准备就绪' : `${labels[Math.min(4, state.completed.length)]}…`;
});
const offPointer = bridge.onPointer((point) => {
    pendingPointer = point;
    controller?.setPointer(point);
});
const offReveal = bridge.onReveal((reveal) => {
    pendingReveal = reveal;
    controller?.reveal(reveal);
});

face.onload = () => {
    document.body.dataset.motion = reduced ? 'system-reduced' : 'full';
    const shared = {
        canvas, ctx, face, caption, reduced,
        assembled: () => bridge.assembled(),
        finished: () => bridge.finished(),
        // 归位飞行：让主进程把闪屏窗口收缩到头像矩形，露出下面的主界面。
        shrink: (rect: { x: number; y: number; width: number; height: number }) => {
            void invoke('ipc_send', { channel: 'boot:splash-shrink', args: [rect] }).catch(() => undefined);
        },
        // 头像落到左上角的那一刻通知主界面显形，不等卡片掉完。
        landed: () => {
            void invoke('ipc_send', { channel: 'boot:landed', args: [] }).catch(() => undefined);
        }
    };
    controller = config?.mode === 'gaze'
        ? createGazeSplash({ ...shared, config })
        : createTileSplash(shared);
    controller.setState(pendingState);
    if (pendingPointer) controller.setPointer(pendingPointer);
    if (pendingReveal) controller.reveal(pendingReveal);
    bridge.ready();
};
let usingCustomFace = !!window.__KAMUCL_SPLASH_FACE__;
face.onerror = () => {
    // 自定义头像加载失败回退内置图；内置图也失败才报启动失败。
    if (usingCustomFace) {
        usingCustomFace = false;
        face.src = faceUrl;
        return;
    }
    bridge.failed('启动头像资源无法加载');
};
face.src = usingCustomFace ? window.__KAMUCL_SPLASH_FACE__! : faceUrl;
window.addEventListener('error', () => bridge.failed('启动动画渲染失败'));
window.addEventListener('unload', () => {
    controller?.dispose();
    offPointer();
    offState();
    offReveal();
});
