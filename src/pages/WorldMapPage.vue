<script setup lang="ts">
import { defineAsyncComponent } from 'vue';
const WorldMapWorkspace = defineAsyncComponent(() => import('../features/WorldMapWorkspace.vue'));
</script>

<template>
  <section class="pg pg--canvas lab-page">
    <header class="pg-head">
      <div><h1 class="pg-title">世界地图</h1></div>
    </header>
    <div class="lab-embed"><WorldMapWorkspace /></div>
  </section>
</template>