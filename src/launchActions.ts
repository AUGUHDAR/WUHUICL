import { launchGame } from './api';
import { launchWithMinecraft2ShellCheck } from './minecraft2ShellLaunch';
import { applyLaunchState, selectInstance, store } from './store';

export interface LaunchInstanceOptions {
    id: string;
    folder?: string;
    serverAddress?: string;
    createCommandWorld?: boolean;
    /** 从列表直接启动时同步选中该实例；Dock 已经选中可传 false 避免重复切换。 */
    switchSelection?: boolean;
}

/**
 * 统一启动入口：多开互不阻塞，状态按实例写入 store.launchStates。
 * 返回 true 表示后端已接受启动（真正结果由 launchState 事件推进）。
 */
export async function launchInstance(options: LaunchInstanceOptions): Promise<boolean> {
    const folder =
        options.folder ?? store.settings?.activeFolder ?? store.settings?.gameDir ?? '';
    const versionId = options.id;
    return launchWithMinecraft2ShellCheck(
        {
            id: versionId,
            folder,
            serverAddress: options.serverAddress,
            createCommandWorld: options.createCommandWorld === true
        },
        async () => {
            if (options.switchSelection !== false) await selectInstance(versionId, folder);
            applyLaunchState({
                status: 'launching',
                text: '正在准备启动…',
                versionId,
                folder
            });
            try {
                await launchGame(
                    versionId,
                    options.serverAddress,
                    folder,
                    options.createCommandWorld === true
                );
            } catch (error) {
                const text = error instanceof Error ? error.message : String(error);
                applyLaunchState({ status: 'error', text, versionId, folder });
                throw error;
            }
        }
    );
}