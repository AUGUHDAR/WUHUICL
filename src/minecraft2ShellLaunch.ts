import { ref } from 'vue';
import {
    acknowledgeMinecraft2Shell,
    checkMinecraft2Shell,
    confirmMinecraft2Shell,
    errText,
    launchGame
} from './api';
import { toast } from './store';
import type { Minecraft2ShellStatus } from '@shared/types';

export type LaunchRequest = {
    id: string;
    folder?: string;
    serverAddress?: string;
    createCommandWorld?: boolean;
    minecraft2shellToken?: string;
};

type PendingConfirmation = LaunchRequest & {
    status: Minecraft2ShellStatus;
    remember: boolean;
    busy: boolean;
    error: string;
    sequence: number;
    run: () => Promise<void>;
};

let sequence = 0;
let checking = false;
let minecraft2ShellDisposed = false;
const pending = ref<PendingConfirmation | null>(null);
/** Shared UI state; only this gate may settle or replace the current request. */
export const minecraft2ShellPrompt = ref<{
    status: Minecraft2ShellStatus;
    remember: boolean;
    busy: boolean;
    error: string;
} | null>(null);

async function execute(request: LaunchRequest): Promise<void> {
    await launchGame(
        request.id,
        request.serverAddress,
        request.folder,
        request.createCommandWorld,
        request.minecraft2shellToken
    );
}

/**
 * All renderer launch entries call this gate. The backend remains the authority
 * for launch-time validation; the frontend additionally obtains explicit consent.
 * Resolves true only after game:launch succeeds; cancellation/failure resolves false.
 */
export async function launchWithMinecraft2ShellCheck(
    request: LaunchRequest,
    run: () => Promise<void> = async () => {
        await execute(request);
    }
): Promise<boolean> {
    if (checking || pending.value || minecraft2ShellPrompt.value) {
        toast('正在检查启动安全状态，请稍候', 'info');
        return false;
    }
    checking = true;
    const attemptSequence = ++sequence;
    let disposed = false;
    let status: Minecraft2ShellStatus;
    try {
        status = await checkMinecraft2Shell(request.id, request.folder);
        disposed = minecraft2ShellDisposed;
    } catch (error) {
        const message = errText(error);
        toast('Minecraft2Shell 启动前检查失败，未启动游戏：' + message, 'error');
        return false;
    } finally {
        checking = false;
    }
    if (disposed || pending.value || minecraft2ShellPrompt.value) return false;
    if (status.requiresConfirmation && !status.acknowledged && status.state === 'at-risk') {
        pending.value = {
            ...request,
            status,
            remember: false,
            busy: false,
            error: '',
            sequence: attemptSequence,
            run
        };
        minecraft2ShellPrompt.value = {
            status,
            remember: false,
            busy: false,
            error: ''
        };
        return false;
    }
    // Protected, unknown, or already acknowledged states need no frontend prompt;
    // game:launch still performs the backend's authoritative pre-launch validation.
    checking = true;
    try {
        await run();
        return true;
    } catch (error) {
        toast('启动失败：' + errText(error), 'error');
        return false;
    } finally {
        checking = false;
    }
}

export function setMinecraft2ShellRemember(remember: boolean): void {
    const current = pending.value;
    if (!current || current.busy) return;
    current.remember = remember;
    if (minecraft2ShellPrompt.value) minecraft2ShellPrompt.value.remember = remember;
}

export function cancelMinecraft2ShellPrompt(): void {
    const current = pending.value;
    if (!current || current.busy) return;
    pending.value = null;
    minecraft2ShellPrompt.value = null;
}

export async function confirmMinecraft2ShellPrompt(): Promise<boolean> {
    const current = pending.value;
    if (!current || current.busy) return false;
    current.busy = true;
    current.error = '';
    minecraft2ShellPrompt.value = {
        status: current.status,
        remember: current.remember,
        busy: true,
        error: ''
    };
    try {
        // A per-version acknowledgement must persist before this attempt launches.
        // Otherwise issue a one-time, short-lived token without changing the reminder setting.
        // If either fails, keep the prompt available for retry and never call game:launch.
        if (current.remember) {
            await acknowledgeMinecraft2Shell(current.id, current.folder);
        } else {
            current.minecraft2shellToken = await confirmMinecraft2Shell(
                current.id,
                current.folder
            );
        }
        await current.run();
        if (pending.value?.sequence === current.sequence) pending.value = null;
        minecraft2ShellPrompt.value = null;
        return true;
    } catch (error) {
        const message = errText(error);
        // Modal close/unmount invalidates the attempt as well as a newer request.
        if (pending.value?.sequence !== current.sequence) return false;
        current.busy = false;
        current.error = message;
        minecraft2ShellPrompt.value = {
            status: current.status,
            remember: current.remember,
            busy: false,
            error: message
        };
        toast(
            current.remember
                ? '保存此版本的提醒设置失败，未启动游戏：' + message
                : '获取本次启动确认失败，未启动游戏：' + message,
            'error'
        );
        return false;
    }
}

/** Called when the global prompt component unmounts (including route/app teardown). */
export function dismissMinecraft2ShellPrompt(): void {
    checking = false;
    minecraft2ShellDisposed = true;
    pending.value = null;
    minecraft2ShellPrompt.value = null;
}

export const minecraft2ShellPromptOpen = () => minecraft2ShellPrompt.value !== null;
