<script setup lang="ts">
import { nextTick, ref, watch } from 'vue';
import { settleUiDialog, uiDialog } from '../uiDialog';

const inputEl = ref<HTMLInputElement | null>(null);
const okEl = ref<HTMLButtonElement | null>(null);
const cancelEl = ref<HTMLButtonElement | null>(null);
let openedAt = 0;

watch(
    () => uiDialog.kind,
    async (kind) => {
        if (!kind) return;
        openedAt = performance.now();
        await nextTick();
        if (kind === 'prompt') {
            inputEl.value?.focus();
            inputEl.value?.select();
        } else if (uiDialog.danger) {
            // 危险操作（重置全部设置、退出登录等）默认聚焦「取消」，避免连按回车误确认
            cancelEl.value?.focus();
        } else {
            okEl.value?.focus();
        }
    }
);

function onOkClick() {
    // 刚打开的前 300ms 内忽略确认点击，防止触发弹窗的那次按键/点击穿透成误确认
    if (uiDialog.danger && performance.now() - openedAt < 300) return;
    settleUiDialog(true);
}

function onCardKeydown(event: KeyboardEvent) {
    if (event.key !== 'Tab') return;
    const card = event.currentTarget as HTMLElement | null;
    if (!card) return;
    const focusables = Array.from(
        card.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), [tabindex]:not([tabindex="-1"])')
    ).filter((el) => el.offsetParent !== null);
    if (!focusables.length) return;
    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    const active = document.activeElement as HTMLElement | null;
    if (event.shiftKey && (active === first || !card.contains(active))) {
        event.preventDefault();
        last.focus();
    } else if (!event.shiftKey && (active === last || !card.contains(active))) {
        event.preventDefault();
        first.focus();
    }
}
</script>

<template>
    <Teleport to="body">
        <Transition name="mp-fade">
            <div v-if="uiDialog.kind" class="ud-mask" @mousedown.self="settleUiDialog(false)">
                <div
                    class="ud-card"
                    role="dialog"
                    aria-modal="true"
                    :aria-label="uiDialog.title"
                    @keydown.esc.stop.prevent="settleUiDialog(false)"
                    @keydown="onCardKeydown"
                >
                    <h3 class="ud-title">{{ uiDialog.title }}</h3>
                    <p v-if="uiDialog.message" class="ud-message">{{ uiDialog.message }}</p>
                    <label v-if="uiDialog.kind === 'prompt'" class="ud-field">
                        <span v-if="uiDialog.label">{{ uiDialog.label }}</span>
                        <input
                            ref="inputEl"
                            v-model="uiDialog.value"
                            class="pg-input ud-input"
                            :placeholder="uiDialog.placeholder"
                            @keydown.enter.prevent="settleUiDialog(true)"
                        />
                    </label>
                    <div class="ud-actions">
                        <button ref="cancelEl" type="button" class="pg-btn" @click="settleUiDialog(false)">
                            {{ uiDialog.cancelText }}
                        </button>
                        <button
                            ref="okEl"
                            type="button"
                            class="pg-btn"
                            :class="uiDialog.danger ? 'danger' : 'primary'"
                            @click="onOkClick"
                        >
                            {{ uiDialog.confirmText }}
                        </button>
                    </div>
                </div>
            </div>
        </Transition>
    </Teleport>
</template>

<style scoped>
.ud-mask {
    position: fixed;
    inset: 0;
    z-index: 1500;
    display: grid;
    place-items: center;
    padding: 20px;
    background: rgba(15, 20, 17, .28);
    backdrop-filter: blur(5px);
}
.ud-card {
    width: min(400px, calc(100vw - 40px));
    padding: 20px;
    border-radius: 18px;
    border: 1px solid var(--m-border, rgba(23, 27, 25, .09));
    background: #fbfcfa;
    box-shadow: 0 24px 70px rgba(23, 27, 25, .22);
    color: var(--m-text, var(--m-text));
    display: flex;
    flex-direction: column;
    gap: 12px;
}
.ud-title { margin: 0; font-size: 16px; font-weight: 720; line-height: 1.4; }
.ud-message { margin: 0; font-size: 13px; line-height: 1.65; color: var(--m-text-dim, var(--m-text-dim)); white-space: pre-line; }
.ud-field { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; font-weight: 600; color: var(--m-text-dim, var(--m-text-dim)); }
.ud-input { width: 100%; }
.ud-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
</style>