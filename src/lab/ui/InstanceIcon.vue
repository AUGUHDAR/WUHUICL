<script setup lang="ts">
/**
 * Axolotl components/ui/InstanceIcon.vue 的本地替身：优先显示实例真实图标
 * （加载器 logo / 内置 mob 头像 / 自定义图标，list() 已解析为 icon_url）；
 * 没有图标记录时用默认草方块兜底，不再把实例名首字母当头像。
 */
import { computed, ref } from 'vue';
import { instanceIconUrl } from '../instance';

const props = defineProps<{
    iconPath?: string;
    iconUrl?: string;
    instanceId?: string;
    loader?: string;
}>();

const failed = ref(false);
const resolved = computed(() => instanceIconUrl(props.iconPath, props.iconUrl));
const src = computed(() => (failed.value ? '/loaders/grass.png' : resolved.value || '/loaders/grass.png'));
</script>

<template>
    <img class="lab-avatar" :src="src" alt="" loading="lazy" @error="failed = true" />
</template>