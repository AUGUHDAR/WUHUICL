<script setup lang="ts">
import { computed, defineAsyncComponent, ref } from 'vue';
import '../components/connection/connection.css';

const FrpPanel = defineAsyncComponent(() => import('../components/connection/FrpPanel.vue'));
const VlConsole = defineAsyncComponent(() => import('../components/connection/voxlink/VlConsole.vue'));
const TerracottaPanel = defineAsyncComponent(() => import('../components/connection/TerracottaPanel.vue'));

type ConnectPage = 'choose' | 'voxlink' | 'terracotta' | 'frp';
const page = ref<ConnectPage>('choose');
const methods = [
  { key: 'voxlink', name: 'VoxLink 联机', tag: '房间码 · 免公网 IP', desc: '创建房间，把 6 位房间码发给好友。直连不通时可主动切 TURN 中继。', icon: 'loaders/voxlink.png', accent: 'green' },
  { key: 'terracotta', name: '陶瓦联机', tag: '独立开源 · 开箱即用', desc: '使用陶瓦开源工具创建或加入房间，按页面指引连接。', icon: 'loaders/terracotta.png', accent: 'rust' },
  { key: 'frp', name: '樱花穿透', tag: '公网隧道', desc: '填写访问密钥，选择或创建隧道，把本地世界映射到公网。', icon: 'loaders/sakurafrp.png', accent: 'blue' }
] as const;
const current = computed(() => methods.find((m) => m.key === page.value));
</script>

<template>
  <section class="pg">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">{{ page === 'choose' ? '联机' : current?.name }}</h1>
        <p class="pg-sub">{{ page === 'choose' ? '和好友一起玩，选一种适合你们网络的方式' : current?.desc }}</p>
      </div>
      <div v-if="page !== 'choose'" class="pg-actions">
        <button class="pg-btn" @click="page = 'choose'">更换方式</button>
      </div>
    </header>

    <div v-if="page === 'choose'" class="fr-grid">
      <button v-for="m in methods" :key="m.key" type="button" class="pg-card fr-card" :class="m.accent" @click="page = m.key">
        <span class="fr-ico"><img :src="m.icon" alt="" /></span>
        <span class="fr-main">
          <span class="fr-title"><b>{{ m.name }}</b><em>{{ m.tag }}</em></span>
          <span class="fr-desc">{{ m.desc }}</span>
        </span>
        <svg class="fr-arrow" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6"/></svg>
      </button>
    </div>

    <div v-else class="fr-panel-wrap">
      <FrpPanel v-if="page === 'frp'" />
      <VlConsole v-else-if="page === 'voxlink'" />
      <TerracottaPanel v-else-if="page === 'terracotta'" />
    </div>
  </section>
</template>

<style scoped>
.fr-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 14px; }
.fr-card { display: flex; flex-direction: column; align-items: flex-start; gap: 14px; padding: 20px; text-align: left; cursor: pointer; border: 1px solid var(--border); transition: transform .18s cubic-bezier(.22,1,.36,1), box-shadow .18s, border-color .18s; min-height: 214px; }
.fr-card:hover { transform: translateY(-3px); border-color: rgba(23,27,25,.16); box-shadow: 0 14px 34px rgba(23,27,25,.09); }
.fr-ico { width: 52px; height: 52px; border-radius: 15px; display: grid; place-items: center; background: rgba(43,138,87,.1); }
.fr-ico img { width: 36px; height: 36px; object-fit: contain; }
.fr-card.rust .fr-ico { background: rgba(182,103,63,.12); }
.fr-card.blue .fr-ico { background: rgba(63,112,182,.12); }
.fr-main { display: flex; flex-direction: column; gap: 6px; flex: 1; }
.fr-title { display: flex; align-items: center; gap: 7px; flex-wrap: wrap; }
.fr-title b { font-size: 16px; font-weight: 720; color: #171b19; }
.fr-title em { font-style: normal; font-size: 10.5px; font-weight: 650; color: #246b4b; background: rgba(43,138,87,.1); padding: 2px 7px; border-radius: 999px; }
.fr-desc { font-size: 12.5px; line-height: 1.65; color: #5c6660; }
.fr-arrow { width: 18px; height: 18px; color: #88918b; transition: transform .16s, color .16s; }
.fr-card:hover .fr-arrow { color: #246b4b; transform: translateX(3px); }
.fr-panel-wrap { border-radius: 18px; overflow: hidden; }
@media (max-width: 900px) { .fr-grid { grid-template-columns: 1fr; } .fr-card { min-height: 0; } }
</style>