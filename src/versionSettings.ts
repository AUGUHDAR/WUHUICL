import { reactive } from 'vue';

/** 全局单实例的「版本设置」弹窗目标（版本页行内设置按钮 / 实例中心入口共用） */
export const versionSettings = reactive<{ target: { id: string; folder: string } | null }>({
    target: null
});

export function openVersionSettings(target: { id: string; folder?: string }) {
    versionSettings.target = { id: target.id, folder: target.folder || '' };
}

export function closeVersionSettings() {
    versionSettings.target = null;
}