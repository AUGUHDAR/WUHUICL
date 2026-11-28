/** Accessibility for legacy and shared dialogs, including nested teleported dialogs. */
export function installModalFocus() {
    const openers = new Map<HTMLElement, HTMLElement | null>();
    const selector =
        '.modal-mask .modal, [role="dialog"][aria-modal="true"], [role="alertdialog"][aria-modal="true"]';
    const visible = (el: HTMLElement) => !!el.getClientRects().length && !el.closest('[inert]');
    const controls = (el: HTMLElement) =>
        [
            ...el.querySelectorAll<HTMLElement>(
                'button:not(:disabled),input:not(:disabled),select:not(:disabled),textarea:not(:disabled),a[href],[tabindex="0"],summary'
            )
        ].filter(visible);
    const stackingZIndex = (dialog: HTMLElement) => {
        // Legacy modals put z-index on their mask; role-based dialogs may set it directly.
        const layer = dialog.closest<HTMLElement>('.modal-mask') ?? dialog;
        const zIndex = Number.parseFloat(getComputedStyle(layer).zIndex);
        return Number.isFinite(zIndex) ? zIndex : 0;
    };
    const topDialog = () =>
        [...document.querySelectorAll<HTMLElement>(selector)]
            .filter(visible)
            .sort((a, b) => {
                const byZIndex = stackingZIndex(a) - stackingZIndex(b);
                if (byZIndex) return byZIndex;
                return a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1;
            })
            .at(-1) ?? null;
    const sync = () => {
        // Inert parent dialogs retain their opener while a nested confirmation is active.
        for (const [dialog, opener] of openers)
            if (!dialog.isConnected || !dialog.getClientRects().length) {
                openers.delete(dialog);
                const target =
                    opener && !visible(opener)
                        ? opener.closest('details')?.querySelector<HTMLElement>('summary')
                        : opener;
                if (target?.isConnected && visible(target)) target.focus({ preventScroll: true });
            }
        for (const dialog of document.querySelectorAll<HTMLElement>(selector)) {
            if (openers.has(dialog) || !visible(dialog)) continue;
            openers.set(
                dialog,
                document.activeElement instanceof HTMLElement ? document.activeElement : null
            );
            if (dialog.getAttribute('role') !== 'alertdialog')
                dialog.setAttribute('role', 'dialog');
            dialog.setAttribute('aria-modal', 'true');
            dialog.tabIndex = -1;
            if (!dialog.hasAttribute('aria-label') && !dialog.hasAttribute('aria-labelledby'))
                dialog.setAttribute(
                    'aria-label',
                    dialog.querySelector('h2,h3,.modal-title')?.textContent?.trim() || '对话框'
                );
            if (!dialog.contains(document.activeElement))
                (
                    controls(dialog).find((el) => el.hasAttribute('data-modal-initial-focus')) ??
                    controls(dialog).find((el) => /取消|关闭/.test(el.textContent || '')) ??
                    controls(dialog)[0] ??
                    dialog
                ).focus({ preventScroll: true });
        }
        const top = topDialog(),
            active = document.activeElement as HTMLElement | null;
        if (
            top &&
            (!active ||
                !top.contains(active) ||
                active.closest('[inert]') ||
                active.matches(':disabled'))
        ) {
            const items = controls(top);
            (
                items.find((el) => el.hasAttribute('data-modal-initial-focus')) ??
                items.find((el) => el.hasAttribute('data-modal-dismiss')) ??
                items[0] ??
                top
            ).focus({ preventScroll: true });
        }
    };
    const observer = new MutationObserver(sync);
    observer.observe(document.body, {
        childList: true,
        subtree: true,
        attributes: true,
        attributeFilter: ['inert', 'hidden', 'disabled']
    });
    window.addEventListener('keydown', (event) => {
        if (event.defaultPrevented) return;
        if (event.key === 'Escape' && (event.isComposing || event.keyCode === 229)) return;
        const dialog = topDialog();
        if (!dialog) return;
        const items = controls(dialog);
        if (event.key === 'Tab') {
            const index = items.indexOf(document.activeElement as HTMLElement);
            if (!items.length) {
                event.preventDefault();
                dialog.focus();
                return;
            }
            if (event.shiftKey ? index <= 0 : index < 0 || index === items.length - 1) {
                event.preventDefault();
                (event.shiftKey ? items[items.length - 1] : items[0]).focus();
            }
        } else if (event.key === 'Escape') {
            const cancel =
                items.find((el) => el.hasAttribute('data-modal-dismiss')) ??
                items.find(
                    (el) =>
                        el.tagName === 'BUTTON' &&
                        (/^(取消|关闭|返回)$/.test(el.textContent?.trim() || '') ||
                            /关闭/.test(el.getAttribute('aria-label') || el.title))
                );
            if (cancel) {
                event.preventDefault();
                cancel.click();
            } else {
                // 兜底：动作区是自定义按钮组、没有「取消/关闭」类按钮的弹窗
                // （UX「回车与 ESC 最好有响应」——AppModal 监听此事件关闭）
                event.preventDefault();
                dialog.dispatchEvent(new CustomEvent('app:modal-esc'));
            }
        }
    });
}
