<script setup lang="ts">
import { defineAsyncComponent } from 'vue';
const SeedMapWorkspace = defineAsyncComponent(() => import('../features/SeedMapWorkspace.vue'));
</script>

<template>
  <section class="pg pg--canvas lab-page">
    <header class="pg-head">
      <div><h1 class="pg-title">种子地图</h1></div>
    </header>
    <div class="lab-embed"><SeedMapWorkspace /></div>
  </section>
</template>