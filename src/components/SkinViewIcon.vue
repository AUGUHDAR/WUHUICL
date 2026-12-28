<script setup lang="ts">
/** 皮肤编辑器快捷视角图标：每个方向单独绘制人物/观察方向，不再复用同一个立方体图标 */
defineProps<{
    name: 'front' | 'back' | 'left' | 'right' | 'top' | 'bottom' | 'reset';
}>();
</script>

<template>
  <!-- 正面：脸 + 双肩，带眼睛与微笑 -->
  <svg
    v-if="name === 'front'" class="skin-view-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
  >
    <circle cx="12" cy="7" r="3.5" />
    <path d="M5.2 21v-2.7c0-3.3 2.7-6 6-6h1.6c3.3 0 6 2.7 6 6V21" />
    <circle cx="10.3" cy="6.8" r=".85" fill="currentColor" stroke="none" />
    <circle cx="13.7" cy="6.8" r=".85" fill="currentColor" stroke="none" />
    <path d="M10.7 9c.8.7 1.8.7 2.6 0" />
  </svg>

  <!-- 背面：后脑勺发流 + 衣服后背中缝 -->
  <svg
    v-else-if="name === 'back'" class="skin-view-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
  >
    <circle cx="12" cy="7" r="3.5" />
    <path d="M5.2 21v-2.7c0-3.3 2.7-6 6-6h1.6c3.3 0 6 2.7 6 6V21" />
    <path d="M8.7 5.3c1.8-1.2 4.8-1.2 6.6 0" />
    <path d="M10.2 7.3c.5-.5 1.1-.8 1.8-.8s1.3.3 1.8.8" />
    <path d="M12 12.1v8.9" />
  </svg>

  <!-- 左侧 / 右侧：侧脸轮廓（鼻尖朝向对应方向） -->
  <svg
    v-else-if="name === 'left' || name === 'right'" class="skin-view-icon" viewBox="0 0 24 24" fill="none"
    stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
  >
    <g :transform="name === 'left' ? 'translate(24 0) scale(-1 1)' : undefined">
      <path d="M11.4 4.3c-2.6 0-4.7 2-4.7 4.7 0 1.5.8 2.8 2 3.5v2.2" />
      <path d="M14.6 4.5c1.7.9 2.7 2.4 2.7 4.3 0 1.2-.5 2.3-1.4 3l1.9 1.2-2.1 1.1c-.2 1.2-1 2-2.3 2.2" />
      <path d="M5.6 21v-2.5c0-2.4 2-4.4 4.4-4.4h3.3c1.6 0 3 .8 3.8 2.1" />
      <circle cx="11.9" cy="8.1" r=".7" fill="currentColor" stroke="none" />
    </g>
  </svg>

  <!-- 俯视：从头顶向下看（向下箭头 + 头顶发旋 + 肩线） -->
  <svg
    v-else-if="name === 'top'" class="skin-view-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
  >
    <path d="M12 2.4v5m0 0L9 4.6M12 7.4l3-2.8" />
    <circle cx="12" cy="13.3" r="4" />
    <path d="M9.9 12.4c1.2-1.3 3-1.3 4.2 0" />
    <path d="M4.6 17.7c1.9 2.2 4.5 3.4 7.4 3.4s5.5-1.2 7.4-3.4" />
  </svg>

  <!-- 仰视：从下往上看（向上箭头 + 下巴轮廓 + 肩线） -->
  <svg
    v-else-if="name === 'bottom'" class="skin-view-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
  >
    <path d="M12 21.6v-5m0 0-3 2.8M12 16.6l3 2.8" />
    <path d="M4.6 6.3c1.9-2.2 4.5-3.4 7.4-3.4s5.5 1.2 7.4 3.4" />
    <circle cx="12" cy="10.7" r="4" />
    <path d="M9.9 11.9c1.4.9 2.8.9 4.2 0" />
  </svg>

  <!-- 恢复视角：环形回转箭头 + 人物缩回中心 -->
  <svg
    v-else class="skin-view-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"
  >
    <path d="M4.6 12a7.4 7.4 0 1 0 2.2-5.3" />
    <path d="M4.6 4.8v4.4h4.4" />
    <circle cx="12" cy="10" r="2.4" />
    <path d="M7.8 17.6c.9-1.6 2.4-2.5 4.2-2.5s3.3.9 4.2 2.5" />
  </svg>
</template>

<style scoped>
.skin-view-icon {
    width: 21px;
    height: 21px;
    display: block;
    flex: none;
}
</style>