<script setup lang="ts">
import { defineAsyncComponent } from 'vue';
const SeedMapWorkspace = defineAsyncComponent(() => import('../features/SeedMapWorkspace.vue'));
</script>

<template>
  <section class="pg lab-page">
    <header class="pg-head">
      <div><h1 class="pg-title">种子地图</h1><p class="pg-sub">输入种子查看生物群系、结构与出生点</p></div>
    </header>
    <div class="lab-embed"><SeedMapWorkspace /></div>
  </section>
</template>