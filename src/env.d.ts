/// <reference types="vite/client" />

/** 构建时注入的启动器版本号（来自 package.json） */
declare const __APP_VERSION__: string;

declare module '*.vue' {
    import type { DefineComponent } from 'vue';
    const component: DefineComponent<object, object, unknown>;
    export default component;
}

/** preload 暴露给渲染进程的桥接 API */
interface KamuclBridge {
    invoke: (channel: string, ...args: unknown[]) => Promise<unknown>;
    on: (channel: string, cb: (...args: unknown[]) => void) => () => void;
    send: (channel: string, ...args: unknown[]) => void;
    getFilePath: (file: File) => string;
    platform: string;
}

interface BootSkeletonConfig {
    reducedMotion?: boolean;
    /** 底部 Dock 的页面顺序（与设置里的 ui.dock 一致）；缺省走默认五项。 */
    dock?: unknown;
}

interface Window {
    kamucl: KamuclBridge;
    /** 主进程注入的启动骨架配置（减少动态效果 / Dock 顺序）。 */
    __KAMUCL_BOOT_CONFIG__?: BootSkeletonConfig;
}
