<script setup lang="ts">
import { computed } from 'vue';
import { memoryBarStats, ramMaxValue, ramMBToValue, ramValueToGB, ramValueToMB } from '../memorySlider';

const props = defineProps<{
    /** 当前分配内存（MB） */
    modelValue: number;
    /** 物理内存总量（MB） */
    totalMb: number;
    /** 当前可用物理内存（MB） */
    freeMb: number;
    disabled?: boolean;
}>();
const emit = defineEmits<{ (e: 'update:modelValue', value: number): void }>();

const totalGB = computed(() => Math.max(0.5, props.totalMb / 1024));
const maxValue = computed(() => ramMaxValue(totalGB.value));
const sliderValue = computed(() => ramMBToValue(props.modelValue, totalGB.value));
const maxMB = computed(() => ramValueToMB(maxValue.value));
const maxGB = computed(() => ramValueToGB(maxValue.value));
const memoryGB = computed(() => props.modelValue / 1024);
const fillPct = computed(() => (maxValue.value > 0 ? (sliderValue.value / maxValue.value) * 100 : 0));
const percentOfTotal = computed(() => Math.round((props.modelValue / Math.max(1, props.totalMb)) * 100));
const stats = computed(() => memoryBarStats(props.totalMb, props.freeMb, props.modelValue));

const quickGB = [2, 4, 6, 8, 10, 12, 16, 24, 32];
const quickItems = computed(() =>
    quickGB
        .filter((g) => g <= maxGB.value + 0.01)
        .map((g) => {
            const mb = ramValueToMB(ramMBToValue(g * 1024, totalGB.value));
            return { gb: g, mb, label: `${g} GB`, active: Math.abs(props.modelValue - mb) <= 64 };
        })
);

function emitMB(mb: number, snap = true) {
    const value = snap ? ramValueToMB(ramMBToValue(mb, totalGB.value)) : Math.round(mb);
    emit('update:modelValue', value);
}
function onSlide(value: number) {
    emit('update:modelValue', ramValueToMB(Math.max(0, Math.min(maxValue.value, value))));
}
function step(delta: number) {
    const next = Math.max(0, Math.min(maxValue.value, sliderValue.value + delta));
    emit('update:modelValue', ramValueToMB(next));
}
function onNumber(raw: string) {
    const mb = Number(raw);
    if (!Number.isFinite(mb) || mb <= 0) {
        emit('update:modelValue', ramValueToMB(sliderValue.value));
        return;
    }
    emitMB(mb);
}
</script>

<template>
  <div class="st-mem mem-control" :class="{ disabled }">
    <div class="st-mem-top">
      <span class="st-mem-val">{{ memoryGB.toFixed(1) }} <small>GB</small></span>
      <button type="button" class="pg-btn sm" :disabled="disabled" @click="emitMB(ramValueToMB(ramMBToValue(Math.min(8, maxGB) * 1024, totalGB)))">
        推荐 {{ Math.min(8, maxGB).toFixed(0) }} GB
      </button>
    </div>

    <div class="mem-bar" role="img" :aria-label="`已使用 ${stats.used.toFixed(1)} GB，游戏分配 ${stats.game.toFixed(1)} GB，可用 ${stats.avail.toFixed(1)} GB，共 ${stats.total.toFixed(1)} GB`">
      <i class="mem-bar-used" :style="{ flexGrow: Math.max(stats.used, 0.0001) }"></i>
      <i class="mem-bar-game" :class="{ exceed: stats.exceed }" :style="{ flexGrow: Math.max(stats.actual, 0.0001) }"></i>
      <i class="mem-bar-empty" :style="{ flexGrow: Math.max(stats.empty, 0.0001) }"></i>
    </div>
    <div class="mem-bar-labels">
      <span class="mem-bar-used-label"><b>已使用</b>{{ stats.used.toFixed(1) }} / {{ stats.total.toFixed(1) }} GB</span>
      <span class="mem-bar-game-label" :class="{ warn: stats.exceed }">
        <b>游戏分配</b>{{ stats.game.toFixed(1) }} GB
        <template v-if="stats.exceed">（当前可用 {{ stats.avail.toFixed(1) }} GB）</template>
      </span>
    </div>

    <input
      class="st-mem-range"
      type="range"
      min="0"
      :max="maxValue"
      step="1"
      :value="sliderValue"
      :disabled="disabled"
      :style="{ '--fill': `${fillPct}%` }"
      aria-label="内存分配（滑块自动按物理内存分段）"
      @input="onSlide(Number(($event.target as HTMLInputElement).value))"
    />
    <div class="st-mem-scale">
      <span>0.3 GB</span>
      <span>占本机 {{ percentOfTotal }}% · 档位 {{ sliderValue }} / {{ maxValue }}</span>
      <span>{{ maxGB.toFixed(1) }} GB</span>
    </div>
    <div class="st-row st-wrap mem-step-row">
      <button type="button" class="pg-btn sm" :disabled="disabled || sliderValue <= 0" @click="step(-1)">− {{ sliderValue > 12 ? (sliderValue > 33 ? '2' : sliderValue > 25 ? '1' : '0.5') : '0.1' }} GB</button>
      <input
        class="pg-input sm st-mem-num"
        type="number"
        :min="307"
        :max="maxMB"
        step="10"
        :value="modelValue"
        :disabled="disabled"
        aria-label="该版本内存 MB"
        @change="onNumber(($event.target as HTMLInputElement).value)"
      /><span class="st-unit">MB</span>
      <button type="button" class="pg-btn sm" :disabled="disabled || sliderValue >= maxValue" @click="step(1)">+ {{ sliderValue >= 33 ? '2' : sliderValue >= 25 ? '1' : sliderValue >= 12 ? '0.5' : '0.1' }} GB</button>
    </div>
    <div class="st-mem-chips">
      <button
        v-for="m in quickItems"
        :key="m.gb"
        type="button"
        class="dl-chip"
        :class="{ on: m.active }"
        :disabled="disabled"
        @click="emit('update:modelValue', m.mb)"
      >{{ m.label }}</button>
    </div>
    <p class="st-hint mem-hint">
      滑块上限 {{ maxGB.toFixed(1) }} GB 跟随本机物理内存自动计算，不会分配超过物理内存；低内存段每档 0.1 GB，往上依次为 0.5 / 1 / 2 GB 一档。
    </p>
  </div>
</template>

<style scoped>
.mem-control { display: flex; flex-direction: column; gap: 10px; }
.mem-bar {
  display: flex;
  gap: 1px;
  width: 100%;
  height: 10px;
  margin-top: 6px;
  border-radius: 999px;
  overflow: hidden;
  background: rgba(var(--m-ink-rgb, 23, 27, 25), .08);
}
.mem-bar i {
  display: block;
  min-width: 2px;
  transition: flex-grow .55s var(--ease-out, cubic-bezier(.22, 1, .36, 1)), background-color .25s ease;
}
.mem-bar-used { background: linear-gradient(90deg, var(--m-accent-deep, #1f6b43), var(--m-accent, #2b8a57)); }
.mem-bar-game { background: rgba(var(--m-accent-rgb, 43, 138, 87), .42); }
.mem-bar-game.exceed { background: rgba(214, 146, 48, .62); }
.mem-bar-empty { background: rgba(var(--m-ink-rgb, 23, 27, 25), .09); }
.mem-bar-labels { display: flex; justify-content: space-between; align-items: baseline; gap: 12px; flex-wrap: wrap; font-size: 12px; color: var(--m-text-dim, #5c6660); font-variant-numeric: tabular-nums; }
.mem-bar-labels b { margin-right: 5px; font-weight: 650; color: var(--m-text-2, #424c46); }
.mem-bar-game-label.warn { color: #9c6417; }
.mem-bar-game-label.warn b { color: #9c6417; }
.mem-step-row { align-items: center; gap: 8px; }
.mem-hint { margin: 0; }
@media (prefers-reduced-motion: reduce) {
  .mem-bar i { transition: none; }
}
</style>