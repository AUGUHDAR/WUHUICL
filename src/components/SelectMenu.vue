<script setup lang="ts">
/**
 * 通用自定义下拉：替代原生 <select>（原生展开列表是 Windows 外观，与主题不符）。
 * 浮层 Teleport 到 body 避免卡片 overflow 裁切；点击外部 / Esc 关闭。
 */
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue';

defineOptions({ inheritAttrs: false });

const props = defineProps<{
    modelValue: string;
    options: Array<{
        value: string;
        label: string;
        description?: string;
        /** 选项级禁用：置灰 + title 说明原因（UX「联动禁用要显式」） */
        disabled?: boolean;
        disabledReason?: string;
    }>;
    disabled?: boolean;
    placeholder?: string;
    /** 浮层最大高度（超出滚动） */
    maxHeight?: number;
}>();
const emit = defineEmits<{
    (e: 'update:modelValue', value: string): void;
    (e: 'change', value: string): void;
}>();

const open = ref(false);
let openedAt = 0;
const menuEl = ref<HTMLElement>(),
    active = ref(0);
const buttonEl = ref<HTMLElement | null>(null);
const menuStyle = ref<Record<string, string>>({});
const menuId = useId();

const currentOption = computed(() => props.options.find((o) => o.value === props.modelValue));
const currentLabel = computed(
    () =>
        props.options.find((o) => o.value === props.modelValue)?.label ??
        props.placeholder ??
        '请选择'
);
const enabledOptionIndexes = computed(() =>
    props.options.reduce<number[]>((indexes, option, index) => {
        if (!option.disabled) indexes.push(index);
        return indexes;
    }, [])
);

function place() {
    const rawRect = buttonEl.value?.getBoundingClientRect();
    const menu = menuEl.value;
    if (!rawRect || !menu) return;
    // 菜单至少与触发按钮同宽，并尽量按选项完整内容撑开（避免短按钮把选项截成「全…」）
    const natural = Math.max(menu.scrollWidth, menu.getBoundingClientRect().width, 120);
    const width = Math.min(Math.max(rawRect.width, natural), innerWidth - 24, 360);
    const left = Math.max(12, Math.min(rawRect.left, innerWidth - width - 12));
    const rect = rawRect;
    const desired = Math.min(props.maxHeight ?? 320, innerHeight - 24);
    const below = Math.max(0, innerHeight - rect.bottom - 18),
        above = Math.max(0, rect.top - 18);
    // 挂载后按完整内容高度判断翻转；maxHeight 只限制最终可用空间。
    const contentHeight = Math.min(menu.scrollHeight, desired);
    const up = below >= contentHeight ? false : above >= below;
    const maxH = Math.min(desired, up ? above : below);
    menuStyle.value = up
        ? {
              left: left + 'px',
              bottom: innerHeight - rect.top + 6 + 'px',
              width: width + 'px',
              maxHeight: maxH + 'px'
          }
        : {
              left: left + 'px',
              top: rect.bottom + 6 + 'px',
              width: width + 'px',
              maxHeight: maxH + 'px'
          };
}
function initialActiveIndex() {
    const selected = props.options.findIndex((o) => o.value === props.modelValue);
    if (selected >= 0 && !props.options[selected]?.disabled) return selected;
    return enabledOptionIndexes.value[0] ?? -1;
}
function toggle() {
    if (props.disabled) return;
    if (open.value) {
        close();
        return;
    }
    active.value = initialActiveIndex();
    open.value = true;
    openedAt = performance.now();
    void nextTick(() => {
        if (!open.value) return;
        place();
    });
    focusActive();
    addEventListener('pointerdown', onPointerDown, true);
    addEventListener('keydown', onKeydown, true);
    addEventListener('resize', onResize);
    addEventListener('scroll', onScroll, true);
}
function close(restoreFocus = true) {
    const wasOpen = open.value;
    open.value = false;
    removeEventListener('pointerdown', onPointerDown, true);
    removeEventListener('keydown', onKeydown, true);
    removeEventListener('resize', onResize);
    removeEventListener('scroll', onScroll, true);
    if (wasOpen && restoreFocus) buttonEl.value?.focus({ preventScroll: true });
}
function onResize() {
    close();
}
function onScroll(event: Event) {
    // 打开瞬间忽略滚动容器残余的滚动事件（点击前自动滚动到按钮会延迟派发），避免刚展开就收起
    if (performance.now() - openedAt < 180) return;
    if (!menuEl.value?.contains(event.target as Node)) close();
}
function onPointerDown(e: PointerEvent) {
    if (!menuEl.value?.contains(e.target as Node) && !buttonEl.value?.contains(e.target as Node))
        close();
}
function focusActive() {
    void nextTick(() => {
        if (!open.value) return;
        const item = menuEl.value?.querySelector<HTMLElement>('[data-focused=true]');
        const target = item ?? menuEl.value;
        target?.focus({ preventScroll: true });
        // 只滚动浮层自身：在可滚动的弹窗里 scrollIntoView 会连带滚动祖先，
        // 触发全局 scroll 关闭监听，导致下拉刚打开就立刻收起/点不到。
        if (item && menuEl.value) {
            const menu = menuEl.value;
            const itemRect = item.getBoundingClientRect();
            const menuRect = menu.getBoundingClientRect();
            if (itemRect.top < menuRect.top) menu.scrollTop -= menuRect.top - itemRect.top;
            else if (itemRect.bottom > menuRect.bottom) menu.scrollTop += itemRect.bottom - menuRect.bottom;
        }
    });
}
function moveActive(delta: number) {
    const enabled = enabledOptionIndexes.value;
    if (!enabled.length) {
        active.value = -1;
        return;
    }
    if (active.value < 0) {
        active.value = delta > 0 ? enabled[0] : enabled[enabled.length - 1];
        return;
    }
    const candidates = delta > 0 ? enabled : [...enabled].reverse();
    const next = candidates.find((index) =>
        delta > 0 ? index > active.value : index < active.value
    );
    if (next !== undefined) active.value = next;
}
function onKeydown(e: KeyboardEvent) {
    if (e.key === 'Tab') {
        close();
        return;
    }
    if (e.key === 'Escape') {
        e.preventDefault();
        e.stopImmediatePropagation();
        close();
        return;
    }
    if (['ArrowUp', 'ArrowDown', 'Home', 'End'].includes(e.key)) {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (e.key === 'Home') active.value = enabledOptionIndexes.value[0] ?? -1;
        else if (e.key === 'End')
            active.value = enabledOptionIndexes.value[enabledOptionIndexes.value.length - 1] ?? -1;
        else moveActive(e.key === 'ArrowDown' ? 1 : -1);
        focusActive();
        return;
    }
    const option = props.options[active.value];
    if (e.key === 'Enter' && option && !option.disabled) {
        e.preventDefault();
        e.stopImmediatePropagation();
        choose(option.value);
    }
}
function choose(value: string) {
    const opt = props.options.find((o) => o.value === value);
    if (opt?.disabled) return;
    emit('update:modelValue', value);
    emit('change', value);
    close();
}
watch(
    () => props.disabled,
    (value) => {
        if (value) close();
    }
);
onBeforeUnmount(() => close(false));
</script>

<template>
    <button
        data-ui="SelectMenu:cad40d2db882"
        v-bind="$attrs"
        ref="buttonEl"
        type="button"
        class="select-menu-btn"
        :class="{ open, disabled: props.disabled }"
        :disabled="props.disabled"
        :aria-expanded="open"
        aria-haspopup="listbox"
        :aria-controls="open ? menuId : undefined"
        :title="[currentLabel, currentOption?.description].filter(Boolean).join('\n')"
        @click="toggle"
    >
        <span data-ui="SelectMenu:bbb0a3638540" class="select-menu-label"
            ><span>{{ currentLabel }}</span
            ><small v-if="currentOption?.description">{{ currentOption.description }}</small></span
        >
        <svg
            class="select-menu-chevron"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
        >
            <path d="m6 9 6 6 6-6" />
        </svg>
    </button>
    <Teleport to="body">
        <Transition name="popover">
            <div
                data-ui="SelectMenu:3ebdff14f591"
                v-if="open"
                :id="menuId"
                ref="menuEl"
                class="select-menu-float"
                @wheel.stop
                :style="menuStyle"
                role="listbox"
            >
                <button
                    data-ui="SelectMenu:439e3aacaaa9"
                    v-for="(o, i) in props.options"
                    :data-focused="active === i"
                    :key="o.value"
                    type="button"
                    class="select-menu-option"
                    :class="{ active: o.value === props.modelValue, disabled: o.disabled }"
                    role="option"
                    :aria-selected="o.value === props.modelValue"
                    :aria-disabled="o.disabled || undefined"
                    :title="
                        o.disabled
                            ? o.disabledReason || '此选项当前不可用'
                            : [o.label, o.description].filter(Boolean).join('\n')
                    "
                    @click="choose(o.value)"
                >
                    <span data-ui="SelectMenu:cd6bf191d88f" class="select-menu-option-label"
                        ><span>{{ o.label }}</span
                        ><small v-if="o.description">{{ o.description }}</small></span
                    >
                    <svg
                        v-if="o.value === props.modelValue"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.7"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                    >
                        <path d="M20 6 9 17l-5-5" />
                    </svg>
                </button>
                <div
                    data-ui="SelectMenu:1d0ad7174b00"
                    v-if="!props.options.length"
                    class="select-menu-empty"
                >
                    无可选项
                </div>
            </div>
        </Transition>
    </Teleport>
</template>

<style scoped>
.select-menu-btn {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    min-height: var(--ctl-h);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card-2);
    color: var(--text);
    font-size: var(--text-sm);
    font-family: inherit;
    cursor: pointer;
    transition:
        border-color 180ms ease,
        background 180ms ease,
        box-shadow 220ms ease;
}
.select-menu-btn:hover:not(.disabled) {
    border-color: var(--accent-deep, var(--accent));
}
.select-menu-btn.open {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
}
.select-menu-btn.disabled {
    opacity: 0.55;
    cursor: not-allowed;
}
.select-menu-label {
    flex: 1;
    min-width: 0;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.select-menu-chevron {
    width: 14px;
    height: 14px;
    flex-shrink: 0;
    color: var(--text-dim);
    transition: transform 0.18s ease;
}
.select-menu-btn.open .select-menu-chevron {
    transform: rotate(180deg);
}
.select-menu-float {
    -webkit-app-region: no-drag;
    position: fixed;
        z-index: var(--z-select);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--card-solid, var(--card)) 96%, transparent);
    -webkit-backdrop-filter: blur(16px) saturate(85%);
    backdrop-filter: blur(16px) saturate(85%);
    box-shadow: var(--shadow);
    overflow-y: auto;
    overscroll-behavior: contain;
}
.select-menu-option {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-shrink: 0;
    min-height: var(--row-h);
    padding: 4px 12px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--text-sm);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    transition: background 0.12s ease;
}
.select-menu-option svg {
    width: 14px;
    height: 14px;
    flex-shrink: 0;
    color: var(--accent);
}
.select-menu-option:hover,
.select-menu-option[data-focused='true'] {
    background: var(--hover);
}
.select-menu-option.active {
    background: var(--accent-soft);
    color: color-mix(in srgb, var(--text) 86%, var(--accent));
    font-weight: 600;
}
.select-menu-option.disabled {
    opacity: 0.45;
    cursor: not-allowed;
}
.select-menu-option.disabled:hover,
.select-menu-option.disabled[data-focused='true'] {
    background: transparent;
}
.select-menu-option-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.select-menu-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: var(--row-h);
    padding: var(--space-3);
    color: var(--text-dim);
    font-size: var(--text-xs);
    text-align: center;
}
@media (prefers-reduced-motion: reduce) {
    .select-menu-btn,
    .select-menu-chevron,
    .select-menu-option {
        transition: none;
    }
}
.select-menu-label,
.select-menu-option-label {
    display: grid;
    gap: 3px;
}
.select-menu-label > span,
.select-menu-option-label > span,
.select-menu-label small,
.select-menu-option-label small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
}
.select-menu-label small,
.select-menu-option-label small {
    font-size: 12px;
    color: var(--text-dim);
    font-weight: 400;
}
.select-menu-float {
    max-width: calc(100vw - 24px);
}
</style>
