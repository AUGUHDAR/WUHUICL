<script setup lang="ts">
import { defineAsyncComponent } from 'vue';
const SeedMapWorkspace = defineAsyncComponent(() => import('../features/SeedMapWorkspace.vue'));
</script>

<template>
  <section class="pg pg--canvas lab-page">
    <header class="pg-head">
      <div><h1 class="pg-title">种子地图</h1><p class="pg-sub">按种子推演生物群系、结构与矿物分布</p></div>
    </header>
    <div class="lab-embed"><SeedMapWorkspace /></div>
  </section>
</template>