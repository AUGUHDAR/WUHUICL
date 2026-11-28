<script setup lang="ts">
import AppModal from './AppModal.vue';
import UiGlyph from './UiGlyph.vue';
import {
    cancelMinecraft2ShellPrompt,
    confirmMinecraft2ShellPrompt,
    minecraft2ShellPrompt,
    setMinecraft2ShellRemember
} from '../minecraft2ShellLaunch';
import type { Minecraft2ShellStatus } from '@shared/types';

const reminder = (status: Minecraft2ShellStatus) =>
    status.state === 'unknown'
        ? '当前版本状态未知，请谨慎使用第三方资源包。'
        : 'Minecraft2Shell 是恶意资源包字体可能导致的本机代码执行风险。';
</script>

<template>
    <AppModal
        :open="!!minecraft2ShellPrompt"
        :title="minecraft2ShellPrompt?.status.title || '启动前安全提醒'"
        size="lg"
        :dismissable="false"
        @close="cancelMinecraft2ShellPrompt"
    >
        <div v-if="minecraft2ShellPrompt" class="minecraft2shell-warning">
            <p class="minecraft2shell-risk">
                <UiGlyph name="warning" :size="20" aria-hidden="true" />
                <span>{{ reminder(minecraft2ShellPrompt.status) }}</span>
            </p>
            <p>{{ minecraft2ShellPrompt.status.message }}</p>
            <p class="minecraft2shell-advice">
                不要下载来路不明的资源包，不要接受不可信服务器推送的资源包。
            </p>
            <p class="minecraft2shell-disclaimer">
                此警告不是安全鉴定，未发现已知恶意特征也不代表资源包或服务器安全。
            </p>
            <p v-if="minecraft2ShellPrompt.error" class="error" role="alert">
                {{ minecraft2ShellPrompt.error }}
            </p>
            <label class="check-option minecraft2shell-remember">
                <input
                    type="checkbox"
                    :checked="minecraft2ShellPrompt.remember"
                    :disabled="minecraft2ShellPrompt.busy"
                    @change="
                        setMinecraft2ShellRemember(($event.target as HTMLInputElement).checked)
                    "
                />
                <span>
                    <strong>此版本今后不再提醒</strong>
                    <small>仅对当前版本生效，不影响其他版本或全局安全设置。</small>
                </span>
            </label>
        </div>
        <template #actions>
            <button
                class="btn btn-ghost"
                data-modal-dismiss
                :disabled="minecraft2ShellPrompt?.busy"
                @click="cancelMinecraft2ShellPrompt"
            >
                取消
            </button>
            <button
                class="btn btn-danger"
                :disabled="minecraft2ShellPrompt?.busy"
                @click="confirmMinecraft2ShellPrompt"
            >
                {{ minecraft2ShellPrompt?.busy ? '正在处理…' : '仍要启动' }}
            </button>
        </template>
    </AppModal>
</template>

<style scoped>
.minecraft2shell-warning {
    display: grid;
    gap: var(--space-4);
    line-height: 1.65;
    overflow-wrap: anywhere;
}
.minecraft2shell-warning p {
    margin: 0;
}
.minecraft2shell-risk {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    color: var(--danger);
    font-weight: 700;
}
.minecraft2shell-risk svg {
    flex: none;
    margin-top: 3px;
}
.minecraft2shell-advice {
    font-weight: 700;
}
.minecraft2shell-disclaimer {
    color: var(--text-secondary);
    font-size: var(--text-sm);
}
.minecraft2shell-remember {
    margin-top: var(--space-2);
}
</style>
