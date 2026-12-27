import { reactive } from 'vue';

type DialogKind = '' | 'confirm' | 'prompt';

export interface UiConfirmOptions {
    title: string;
    message?: string;
    confirmText?: string;
    cancelText?: string;
    danger?: boolean;
}

export interface UiPromptOptions {
    title: string;
    message?: string;
    label?: string;
    value?: string;
    placeholder?: string;
    confirmText?: string;
    cancelText?: string;
}

export const uiDialog = reactive({
    kind: '' as DialogKind,
    title: '',
    message: '',
    label: '',
    value: '',
    placeholder: '',
    confirmText: '确定',
    cancelText: '取消',
    danger: false,
    resolve: null as ((value: unknown) => void) | null
});

export function uiConfirm(options: UiConfirmOptions | string): Promise<boolean> {
    if (uiDialog.resolve) uiDialog.resolve(false);
    const opts: UiConfirmOptions = typeof options === 'string' ? { title: options } : options;
    uiDialog.kind = 'confirm';
    uiDialog.title = opts.title;
    uiDialog.message = opts.message || '';
    uiDialog.label = '';
    uiDialog.value = '';
    uiDialog.placeholder = '';
    uiDialog.confirmText = opts.confirmText || '确定';
    uiDialog.cancelText = opts.cancelText || '取消';
    uiDialog.danger = opts.danger === true;
    return new Promise<boolean>((resolve) => {
        uiDialog.resolve = (v) => resolve(v === true);
    });
}

export function uiPrompt(options: UiPromptOptions | string): Promise<string | null> {
    if (uiDialog.resolve) uiDialog.resolve(null);
    const opts: UiPromptOptions = typeof options === 'string' ? { title: options } : options;
    uiDialog.kind = 'prompt';
    uiDialog.title = opts.title;
    uiDialog.message = opts.message || '';
    uiDialog.label = opts.label || '';
    uiDialog.value = opts.value || '';
    uiDialog.placeholder = opts.placeholder || '';
    uiDialog.confirmText = opts.confirmText || '保存';
    uiDialog.cancelText = opts.cancelText || '取消';
    uiDialog.danger = false;
    return new Promise<string | null>((resolve) => {
        uiDialog.resolve = (v) => resolve(typeof v === 'string' ? v : null);
    });
}

export function settleUiDialog(accept: boolean) {
    const resolve = uiDialog.resolve;
    const kind = uiDialog.kind;
    const value = uiDialog.value;
    uiDialog.kind = '';
    uiDialog.resolve = null;
    if (!resolve) return;
    if (kind === 'prompt') resolve(accept ? value : null);
    else resolve(accept);
}