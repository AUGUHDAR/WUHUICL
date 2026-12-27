<script setup lang="ts">
import { defineAsyncComponent } from 'vue';
const WorldMapWorkspace = defineAsyncComponent(() => import('../features/WorldMapWorkspace.vue'));
</script>

<template>
  <section class="pg lab-page">
    <header class="pg-head">
      <div><h1 class="pg-title">世界地图</h1><p class="pg-sub">选择存档渲染地表、下界与末地</p></div>
    </header>
    <div class="lab-embed"><WorldMapWorkspace /></div>
  </section>
</template>