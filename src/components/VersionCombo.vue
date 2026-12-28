<script setup lang="ts">
/**
 * 可输入 + 下拉的复合版本选择器（PCL 式）：
 * - 聚焦/点击展开，输入文字即时过滤版本（支持任意版本号直接回车确认）
 * - 上下方向键在匹配项间移动，Enter 选用；Esc 取消；右侧 × 清空回「全部版本」
 * - 浮层 Teleport 到 body，主题与 SelectMenu 一致（--m-* 变量）
 */
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';

export type VersionChoice = {
    value: string;
    label: string;
    /** 类型角标：当前实例 / 已安装 / 正式版 / 快照 / 旧版本 */
    badge?: string;
    tone?: 'current' | 'installed' | 'release' | 'snapshot' | 'old';
};

const props = withDefaults(defineProps<{
    modelValue: string;
    options: VersionChoice[];
    placeholder?: string;
    disabled?: boolean;
    ariaLabel?: string;
    small?: boolean;
}>(), { placeholder: '全部版本', disabled: false, ariaLabel: '选择版本', small: false });

const emit = defineEmits<{
    'update:modelValue': [value: string];
    change: [value: string];
}>();

const inputEl = ref<HTMLInputElement | null>(null);
const menuEl = ref<HTMLElement | null>(null);
const query = ref(props.modelValue);
const open = ref(false);
const typing = ref(false);
const active = ref(0);
const keyboardMoved = ref(false);
const menuStyle = ref<Record<string, string>>({});
const menuId = `version-combo-${Math.random().toString(36).slice(2, 9)}`;

const filtered = computed(() => {
    // 刚展开时（还没输入）必须展示完整清单；只有真正键入文字才过滤，
    // 否则当前值 "1.21.4" 会把下拉过滤得只剩它自己。
    if (!typing.value) return props.options;
    const q = query.value.trim().toLowerCase();
    if (!q) return props.options;
    return props.options.filter((o) =>
        `${o.value} ${o.label} ${o.badge || ''}`.toLowerCase().includes(q)
    );
});

function positionMenu() {
    const rect = inputEl.value?.getBoundingClientRect();
    if (!rect) return;
    const below = window.innerHeight - rect.bottom - 12;
    const above = rect.top - 12;
    const up = below < 200 && above > below;
    const width = Math.max(rect.width, 220);
    menuStyle.value = {
        left: `${Math.max(8, Math.min(rect.left, window.innerWidth - width - 8))}px`,
        width: `${Math.min(width, window.innerWidth - 16)}px`,
        maxHeight: `${Math.min(340, Math.max(120, up ? above : below))}px`,
        ...(up
            ? { bottom: `${window.innerHeight - rect.top + 4}px` }
            : { top: `${rect.bottom + 4}px` })
    };
}

function outside(event: PointerEvent) {
    const target = event.target as Node;
    if (!inputEl.value?.closest('.version-combo')?.contains(target) && !menuEl.value?.contains(target)) {
        close();
    }
}
function onWindowScroll(event: Event) {
    if (!menuEl.value?.contains(event.target as Node)) close();
}
function addListeners() {
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('scroll', onWindowScroll, true);
    window.addEventListener('resize', positionMenu);
}
function removeListeners() {
    window.removeEventListener('pointerdown', outside, true);
    window.removeEventListener('scroll', onWindowScroll, true);
    window.removeEventListener('resize', positionMenu);
}
function openMenu() {
    if (props.disabled || open.value) return;
    query.value = props.modelValue;
    typing.value = false;
    keyboardMoved.value = false;
    active.value = Math.max(0, filtered.value.findIndex((o) => o.value === props.modelValue));
    positionMenu();
    open.value = true;
    addListeners();
    void nextTick(scrollActive);
}
function close() {
    if (!open.value) return;
    open.value = false;
    removeListeners();
    typing.value = false;
    query.value = props.modelValue;
}
function scrollActive() {
    menuEl.value
        ?.querySelector<HTMLElement>('[data-focused="true"]')
        ?.scrollIntoView({ block: 'nearest' });
}
function commit(value: string) {
    const next = value.trim();
    emit('update:modelValue', next);
    emit('change', next);
    query.value = next;
    close();
}
function choose(option: VersionChoice) {
    commit(option.value);
    inputEl.value?.focus({ preventScroll: true });
}
function clearValue() {
    if (props.disabled) return;
    commit('');
    inputEl.value?.focus({ preventScroll: true });
}
function onFocus() {
    openMenu();
}
function onInput() {
    typing.value = true;
    keyboardMoved.value = false;
    active.value = 0;
    if (!open.value) {
        positionMenu();
        open.value = true;
        addListeners();
    }
    void nextTick(scrollActive);
}
function onBlur() {
    // 点击浮层用 pointerdown.prevent，不会先触发 blur；这里只处理真正离开
    window.setTimeout(() => {
        if (!open.value) return;
        const focused = document.activeElement;
        if (focused && menuEl.value?.contains(focused)) return;
        close();
    }, 0);
}
function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
        if (open.value) {
            event.preventDefault();
            event.stopPropagation();
            close();
        }
        return;
    }
    const list = filtered.value;
    if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) {
        event.preventDefault();
        if (!open.value) openMenu();
        keyboardMoved.value = true;
        if (!list.length) return;
        if (event.key === 'Home') active.value = 0;
        else if (event.key === 'End') active.value = list.length - 1;
        else {
            const delta = event.key === 'ArrowDown' ? 1 : -1;
            active.value = Math.max(0, Math.min(list.length - 1, active.value + delta));
        }
        void nextTick(scrollActive);
        return;
    }
    if (event.key === 'Enter') {
        event.preventDefault();
        if (open.value && keyboardMoved.value && list.length) {
            choose(list[Math.max(0, Math.min(list.length - 1, active.value))]);
        } else {
            commit(query.value);
            inputEl.value?.focus({ preventScroll: true });
        }
        return;
    }
    if (event.key === 'Tab') {
        if (query.value.trim() !== props.modelValue) commit(query.value);
        else close();
    }
}

watch(
    () => props.modelValue,
    (value) => {
        if (!open.value) query.value = value;
    }
);
watch(() => props.disabled, (value) => { if (value) close(); });
watch(filtered, (list) => {
    if (active.value >= list.length) active.value = Math.max(0, list.length - 1);
});
onBeforeUnmount(() => removeListeners());
</script>

<template>
    <div class="version-combo" :class="{ open, disabled: props.disabled, sm: props.small }">
        <input
            ref="inputEl"
            v-model="query"
            type="text"
            class="vc-input"
            role="combobox"
            aria-autocomplete="list"
            :aria-label="props.ariaLabel"
            :aria-expanded="open"
            :aria-controls="open ? menuId : undefined"
            :aria-activedescendant="open && keyboardMoved ? `${menuId}-opt-${active}` : undefined"
            :placeholder="props.placeholder"
            :disabled="props.disabled"
            autocomplete="off"
            spellcheck="false"
            @focus="onFocus"
            @click="onFocus"
            @input="onInput"
            @keydown="onKeydown"
            @blur="onBlur"
        />
        <button
            v-if="props.modelValue && !props.disabled"
            type="button"
            class="vc-clear"
            title="清空版本筛选（全部版本）"
            aria-label="清空版本筛选"
            @mousedown.prevent
            @click="clearValue"
        >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"><path d="M7 7l10 10M17 7 7 17" /></svg>
        </button>
        <svg class="vc-chevron" :class="{ flip: open }" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" @mousedown.prevent="inputEl?.focus()"><path d="m6 9 6 6 6-6" /></svg>
    </div>
    <Teleport to="body">
        <Transition name="vc-pop">
            <div
                v-if="open"
                :id="menuId"
                ref="menuEl"
                class="version-combo-float"
                :style="menuStyle"
                role="listbox"
                @wheel.stop
            >
                <button
                    v-for="(o, i) in filtered"
                    :id="`${menuId}-opt-${i}`"
                    :key="o.value || '__all__'"
                    type="button"
                    class="vc-option"
                    :class="{ active: o.value === props.modelValue, focused: keyboardMoved && i === active }"
                    role="option"
                    :aria-selected="o.value === props.modelValue"
                    :data-focused="keyboardMoved && i === active"
                    @pointerdown.prevent
                    @mouseenter="keyboardMoved = true; active = i"
                    @click="choose(o)"
                >
                    <span class="vc-opt-label">{{ o.label }}</span>
                    <span v-if="o.badge" class="vc-badge" :class="`tone-${o.tone || 'old'}`">{{ o.badge }}</span>
                    <svg v-if="o.value === props.modelValue" class="vc-check" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5" /></svg>
                </button>
                <p v-if="!filtered.length" class="vc-empty">
                    没有匹配的版本；按 <b>Enter</b> 直接使用「{{ query.trim() }}」
                </p>
            </div>
        </Transition>
    </Teleport>
</template>

<style scoped>
.version-combo {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
    height: 36px;
    border: 1px solid rgba(23, 27, 25, .1);
    border-radius: var(--m-radius-ctl, 10px);
    background: rgba(255, 255, 255, .8);
    color: var(--m-text, #1c2420);
    transition: border-color 160ms ease, box-shadow 180ms ease, background 160ms ease;
}
.version-combo.sm { height: 32px; }
.version-combo:hover:not(.disabled) { background: #fff; border-color: rgba(23, 27, 25, .18); }
.version-combo.open,
.version-combo:focus-within { border-color: rgba(var(--m-accent-rgb, 45, 106, 79), .5); box-shadow: 0 0 0 3px rgba(var(--m-accent-rgb, 45, 106, 79), .1); background: #fff; }
.version-combo.disabled { opacity: .55; pointer-events: none; }
.vc-input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0 8px 0 10px;
    border: 0;
    outline: none;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 13px;
}
.version-combo.sm .vc-input { font-size: 12.5px; padding-left: 9px; }
.vc-input::placeholder { color: var(--m-text-dim, #7a847e); opacity: 1; }
.vc-clear,
.vc-chevron {
    flex: none;
    display: grid;
    place-items: center;
    color: var(--m-text-dim, #6b766f);
}
.vc-clear {
    width: 22px;
    height: 22px;
    margin-right: 2px;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: transparent;
    cursor: pointer;
}
.vc-clear:hover { background: rgba(23, 27, 25, .07); color: var(--m-text, #1c2420); }
.vc-clear svg { width: 12px; height: 12px; }
.vc-chevron { width: 14px; height: 14px; margin-right: 9px; cursor: pointer; transition: transform 180ms cubic-bezier(.2, .8, .2, 1); }
.vc-chevron.flip { transform: rotate(180deg); }
.version-combo-float {
    position: fixed;
    z-index: var(--z-select, 1400);
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 5px;
    border: 1px solid var(--m-border-strong, rgba(23, 27, 25, .14));
    border-radius: 12px;
    background: var(--m-surface, #fbfcfa);
    box-shadow: 0 16px 40px rgba(15, 22, 18, .16), 0 2px 6px rgba(15, 22, 18, .06);
    transform-origin: top center;
}
.vc-option {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 32px;
    padding: 5px 8px 5px 10px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--m-text, #1c2420);
    font: inherit;
    font-size: 13px;
    text-align: left;
    cursor: pointer;
}
.vc-option:hover,
.vc-option.focused { background: rgba(23, 27, 25, .055); }
.vc-option.active { background: rgba(var(--m-accent-rgb, 45, 106, 79), .1); font-weight: 650; }
.vc-opt-label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-variant-numeric: tabular-nums; }
.vc-badge {
    flex: none;
    padding: 1px 7px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    line-height: 1.55;
    white-space: nowrap;
}
.vc-badge.tone-current { color: var(--m-accent-press, #1f5540); background: rgba(var(--m-accent-rgb, 45, 106, 79), .13); }
.vc-badge.tone-installed { color: #5b6660; background: rgba(23, 27, 25, .065); }
.vc-badge.tone-release { color: #2e6b3d; background: rgba(66, 150, 88, .14); }
.vc-badge.tone-snapshot { color: #a16207; background: rgba(217, 138, 24, .14); }
.vc-badge.tone-old { color: #6b766f; background: rgba(23, 27, 25, .06); }
.vc-check { flex: none; width: 15px; height: 15px; color: var(--m-accent-press, #1f5540); }
.vc-empty { margin: 0; padding: 10px 10px; font-size: 12.5px; line-height: 1.55; color: var(--m-text-dim, #6b766f); }
.vc-empty b { font-weight: 700; }
.vc-pop-enter-active, .vc-pop-leave-active { transition: opacity 120ms ease, transform 140ms cubic-bezier(.2, .8, .2, 1); }
.vc-pop-enter-from, .vc-pop-leave-to { opacity: 0; transform: translateY(-4px) scale(.985); }
@media (prefers-reduced-motion: reduce) {
    .version-combo, .vc-chevron, .vc-pop-enter-active, .vc-pop-leave-active { transition: none; }
}
</style>