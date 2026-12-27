import type { LaunchState } from './types';
import { instanceKey } from './modCompatibility.ts';

export interface LaunchTracking {
    launchState: LaunchState | null;
    launchStates: Record<string, LaunchState>;
    launchingVersionId: string;
    launchingFolder: string;
}
/** 已退出/出错的启动记录保留上限（整次会话累计启动不再无限增长） */
const EXITED_LAUNCH_STATES_LIMIT = 32;

export function isLaunchActive(state: LaunchState | null | undefined): boolean {
    return state?.status === 'launching' || state?.status === 'waiting-window' || state?.status === 'running';
}

function normalizeFolder(folder: string | undefined): string {
    return (folder || '').replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase();
}

/** 取某个实例最新的一条启动状态；有活跃记录时优先返回活跃记录，用于多开时各自显示按钮文字。 */
export function launchStateForInstance(
    states: Record<string, LaunchState>,
    id: string,
    folder?: string
): LaunchState | null {
    const list = Object.values(states).filter(
        (s) => s.versionId === id && normalizeFolder(s.folder) === normalizeFolder(folder)
    );
    if (!list.length) return null;
    const active = list.filter(isLaunchActive);
    return active.at(-1) ?? list.at(-1) ?? null;
}

/** 当前所有仍占用进程/正在启动的实例，用于 Dock 的强制终止按钮。 */
export function activeGameLaunchStates(states: Record<string, LaunchState>): LaunchState[] {
    return Object.values(states).filter((s) => s.status === 'running' || s.status === 'waiting-window');
}

/** 启动按钮文字：补全 / 补全中 / 启动中 / 等待窗口出现 / 运行中 / 启动。 */
export function launchButtonLabel(
    state: LaunchState | null | undefined,
    incomplete: boolean,
    repairStage = false
): string {
    switch (state?.status) {
        case 'waiting-window':
            return '等待窗口出现';
        case 'launching':
            return repairStage ? '补全中' : '启动中';
        case 'running':
            return '运行中';
        default:
            return incomplete ? '补全' : '启动';
    }
}
function pruneExitedLaunchStates(states: Record<string, LaunchState>): void {
    const exited = Object.keys(states).filter(
        (k) => states[k].status === 'exited' || states[k].status === 'error'
    );
    for (const k of exited.slice(0, Math.max(0, exited.length - EXITED_LAUNCH_STATES_LIMIT))) {
        delete states[k];
    }
}

export function trackLaunchState(state: LaunchTracking, incoming: LaunchState): boolean {
    const focused =
        !incoming.versionId ||
        (incoming.versionId === state.launchingVersionId &&
            normalizeFolder(incoming.folder) === normalizeFolder(state.launchingFolder) &&
            (!incoming.launchId ||
                !state.launchState?.launchId ||
                incoming.launchId === state.launchState.launchId));
    if (incoming.versionId) {
        const key = instanceKey({ id: incoming.versionId, folder: incoming.folder ?? '' });
        if (incoming.launchId) {
            // 清掉同一实例的乐观准备态（文件夹分隔符/大小写可能和事件回传不同）
            for (const k of Object.keys(state.launchStates)) {
                const prev = state.launchStates[k];
                if (
                    !prev.launchId &&
                    prev.versionId === incoming.versionId &&
                    normalizeFolder(prev.folder) === normalizeFolder(incoming.folder)
                ) {
                    delete state.launchStates[k];
                }
            }
        }
        state.launchStates[incoming.launchId ? `${key}#${incoming.launchId}` : key] = incoming;
        pruneExitedLaunchStates(state.launchStates);
    }
    if (incoming.status === 'launching' || focused || !state.launchState) {
        let next = incoming;
        if (incoming.status === 'exited' || incoming.status === 'error') {
            const active = Object.values(state.launchStates).filter(isLaunchActive);
            next =
                [...active].reverse().find((s) => s.status === 'launching') ??
                active.at(-1) ??
                incoming;
        }
        state.launchState = next;
        if (next.versionId) {
            state.launchingVersionId = next.versionId;
            state.launchingFolder = next.folder ?? '';
        }
    }
    return focused;
}
export function instanceLaunchBusy(
    states: Record<string, LaunchState>,
    id: string,
    folder?: string
): boolean {
    return Object.values(states).some(
        (s) =>
            s.versionId === id &&
            (s.folder ?? '') === (folder ?? '') &&
            (s.status === 'launching' || s.status === 'waiting-window')
    );
}
