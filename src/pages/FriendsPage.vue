<script setup lang="ts">
import { computed, defineAsyncComponent, ref } from 'vue';
import '../components/connection/connection.css';

const FrpPanel = defineAsyncComponent(() => import('../components/connection/FrpPanel.vue'));
const VlConsole = defineAsyncComponent(() => import('../components/connection/voxlink/VlConsole.vue'));
const TerracottaPanel = defineAsyncComponent(() => import('../components/connection/TerracottaPanel.vue'));

type ConnectPage = 'choose' | 'voxlink' | 'terracotta' | 'frp';
const page = ref<ConnectPage>('choose');
const methods = [
  { key: 'voxlink', name: 'VoxLink 联机', tag: '房间码 · 免公网 IP', desc: '创建房间，把 6 位房间码发给好友。', icon: 'loaders/voxlink.png', accent: 'green' },
  { key: 'terracotta', name: '陶瓦联机', tag: '独立开源 · 开箱即用', desc: '用陶瓦开源工具创建或加入房间。', icon: 'loaders/terracotta.png', accent: 'rust' },
  { key: 'frp', name: '樱花穿透', tag: '公网隧道', desc: '用访问密钥把本地世界映射到公网。', icon: 'loaders/sakurafrp.png', accent: 'blue' }
] as const;
const current = computed(() => methods.find((m) => m.key === page.value));
</script>

<template>
  <section class="pg pg--content" :class="{ 'fr-page': page === 'choose' }">
    <header class="pg-head">
      <div>
        <h1 class="pg-title">{{ page === 'choose' ? '联机' : current?.name }}</h1>
      </div>
      <div v-if="page !== 'choose'" class="pg-actions">
        <button class="pg-btn" @click="page = 'choose'">更换方式</button>
      </div>
    </header>

    <div v-if="page === 'choose'" class="fr-list">
      <button v-for="m in methods" :key="m.key" type="button" class="pg-card fr-card" :class="m.accent" @click="page = m.key">
        <span class="fr-ico"><img :src="m.icon" alt="" /></span>
        <span class="fr-main">
          <span class="fr-title"><b>{{ m.name }}</b><em>{{ m.tag }}</em></span>
          <span class="fr-desc">{{ m.desc }}</span>
        </span>
        <span class="fr-arrow" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 6 6 6-6 6" /></svg>
        </span>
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
.fr-page { min-height: calc(100vh - 196px); }
.fr-list { display: flex; flex-direction: column; gap: 12px; width: min(760px, 100%); margin: auto; }
.fr-card { display: flex; flex-direction: row; align-items: center; gap: 16px; width: 100%; padding: 18px 20px; text-align: left; cursor: pointer; border: 1px solid var(--border); transition: transform .18s cubic-bezier(.22,1,.36,1), box-shadow .18s, border-color .18s, scale .38s cubic-bezier(.34,1.38,.64,1); min-height: 96px; }
.fr-card:hover { transform: translateY(-2px); border-color: rgba(23,27,25,.16); box-shadow: 0 12px 28px rgba(23,27,25,.08); }
.fr-card:active { transform: translateY(0) scale(.985); }
.fr-ico { flex: none; width: 52px; height: 52px; border-radius: 14px; display: grid; place-items: center; background: rgba(var(--m-accent-rgb), .1); }
.fr-ico img { width: 34px; height: 34px; object-fit: contain; }
.fr-card.rust .fr-ico { background: rgba(182,103,63,.12); }
.fr-card.blue .fr-ico { background: rgba(63,112,182,.12); }
.fr-card.rust .fr-title em { color: #8f4a26; background: rgba(182,103,63,.12); }
.fr-card.blue .fr-title em { color: #2f5a94; background: rgba(63,112,182,.12); }
.fr-main { display: flex; flex-direction: column; gap: 5px; flex: 1; min-width: 0; }
.fr-title { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.fr-title b { font-size: 16px; font-weight: 720; color: var(--m-text); transition: color .16s; }
.fr-card:hover .fr-title b { color: var(--m-accent-press); }
.fr-card.rust:hover .fr-title b { color: #8f4a26; }
.fr-card.blue:hover .fr-title b { color: #2f5a94; }
.fr-title em { font-style: normal; font-size: 12px; font-weight: 650; color: var(--m-accent-press); background: rgba(var(--m-accent-rgb), .1); padding: 2px 8px; border-radius: 999px; white-space: nowrap; }
.fr-desc { font-size: 13px; line-height: 1.6; color: var(--m-text-dim); }
.fr-arrow { flex: none; margin-left: auto; width: 30px; height: 30px; border-radius: 999px; display: grid; place-items: center; color: #77817b; background: rgba(23,27,25,.045); transition: transform .18s cubic-bezier(.22,1,.36,1), background .18s, color .18s; }
.fr-arrow svg { width: 15px; height: 15px; }
.fr-card:hover .fr-arrow { transform: translateX(2px); color: var(--m-accent-press); background: rgba(var(--m-accent-rgb), .12); }
.fr-card.rust:hover .fr-arrow { color: #8f4a26; background: rgba(182,103,63,.14); }
.fr-card.blue:hover .fr-arrow { color: #2f5a94; background: rgba(63,112,182,.14); }
.fr-panel-wrap { border-radius: 18px; overflow: hidden; }
@media (max-width: 900px) { .fr-list { width: 100%; } .fr-card { min-height: 0; padding: 14px 16px; gap: 12px; } .fr-ico { width: 44px; height: 44px; border-radius: 12px; } .fr-ico img { width: 28px; height: 28px; } }
@media (prefers-reduced-motion: reduce) { .fr-card, .fr-card:hover, .fr-card:active, .fr-arrow { transition: none; transform: none; } }
</style>