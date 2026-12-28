<script setup lang="ts">
import { defineAsyncComponent } from 'vue';
const WorldMapWorkspace = defineAsyncComponent(() => import('../features/WorldMapWorkspace.vue'));
</script>

<template>
  <section class="pg pg--canvas lab-page">
    <header class="pg-head">
      <div><h1 class="pg-title">世界地图</h1><p class="pg-sub">读取实例存档，查看实际生成过的地形</p></div>
    </header>
    <div class="lab-embed"><WorldMapWorkspace /></div>
  </section>
</template>