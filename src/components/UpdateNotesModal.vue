<script setup lang="ts">
import { computed, ref } from 'vue';
import { updateNotes } from '../../shared/updateNotes';

const emit = defineEmits<{ (e: 'close'): void }>();
const selectedVersion = ref(updateNotes[0]?.version || '');
const selectedNote = computed(() => updateNotes.find((n) => n.version === selectedVersion.value) || updateNotes[0]);
</script>

<template>
  <Teleport to="body">
    <div class="upd-modal-mask" @mousedown.self="emit('close')">
      <div class="upd-modal" role="dialog" aria-modal="true" aria-labelledby="upd-modal-title">
        <header class="upd-modal-head">
          <div>
            <h2 id="upd-modal-title">更新日志</h2>
            <p>{{ updateNotes.length }} 个版本 · 当前 {{ updateNotes[0]?.version }}</p>
          </div>
          <button type="button" class="upd-modal-close" aria-label="关闭更新日志" data-modal-dismiss @click="emit('close')">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18" /></svg>
          </button>
        </header>
        <div class="upd-modal-body">
          <nav class="upd-ver-list" aria-label="版本列表">
            <button
              v-for="note in updateNotes"
              :key="note.version"
              type="button"
              class="upd-ver-item"
              :class="{ on: selectedNote?.version === note.version }"
              :aria-current="selectedNote?.version === note.version ? 'true' : undefined"
              :data-modal-initial-focus="selectedNote?.version === note.version ? '' : undefined"
              @click="selectedVersion = note.version"
            >
              <b>v{{ note.version }}</b>
              <span>{{ note.date }}</span>
            </button>
          </nav>
          <section v-if="selectedNote" :key="selectedNote.version" class="upd-detail">
            <div class="upd-detail-head">
              <h3>v{{ selectedNote.version }}</h3>
              <span>{{ selectedNote.date }}</span>
            </div>
            <ul class="upd-changes">
              <li v-for="(c, i) in selectedNote.changes" :key="i">{{ c }}</li>
            </ul>
          </section>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.upd-modal-mask {
  position: fixed;
  inset: 0;
  z-index: var(--z-modal, 1300);
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(15, 20, 17, .34);
  backdrop-filter: blur(8px);
  animation: upd-mask-in .18s ease both;
}
.upd-modal {
  width: min(900px, calc(100vw - 48px));
  height: min(620px, calc(100vh - 80px));
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border-radius: 20px;
  border: 1px solid rgba(23, 27, 25, .1);
  background: #f7f9f6;
  color: var(--m-text);
  box-shadow: 0 32px 90px rgba(15, 20, 17, .28);
  animation: upd-modal-in .24s cubic-bezier(.22, 1, .36, 1) both;
}
.upd-modal-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 18px 22px;
  border-bottom: 1px solid rgba(23, 27, 25, .08);
  background: rgba(255, 255, 255, .72);
}
.upd-modal-head h2 { margin: 0; font-size: 19px; font-weight: 760; letter-spacing: -.01em; }
.upd-modal-head p { margin: 3px 0 0; font-size: 12.5px; color: var(--m-text-dim); font-variant-numeric: tabular-nums; }
.upd-modal-close {
  width: 34px; height: 34px; flex: none;
  display: grid; place-items: center;
  border: 0; border-radius: 10px;
  background: rgba(23, 27, 25, .055); color: var(--m-text-2); cursor: pointer;
  transition: background .14s ease, transform .16s cubic-bezier(.34, 1.4, .64, 1);
}
.upd-modal-close svg { width: 16px; height: 16px; }
.upd-modal-close:hover { background: rgba(23, 27, 25, .1); color: var(--m-text); }
.upd-modal-close:active { transform: scale(.92); }
.upd-modal-close:focus-visible { outline: 2px solid var(--m-accent); outline-offset: 2px; }
.upd-modal-body { flex: 1; min-height: 0; display: grid; grid-template-columns: 220px minmax(0, 1fr); }
.upd-ver-list {
  display: flex; flex-direction: column; gap: 4px;
  padding: 12px;
  overflow-y: auto;
  border-right: 1px solid rgba(23, 27, 25, .08);
  background: rgba(23, 27, 25, .025);
  scrollbar-width: none;
}
.upd-ver-list::-webkit-scrollbar { display: none; }
.upd-ver-item {
  display: flex; flex-direction: column; align-items: flex-start; gap: 2px;
  padding: 10px 12px;
  border: 0; border-radius: 11px;
  background: transparent; color: var(--m-text-2); text-align: left; cursor: pointer;
  transition: background .14s ease, color .14s ease;
}
.upd-ver-item b { font-size: 13.5px; font-weight: 720; font-variant-numeric: tabular-nums; }
.upd-ver-item span { font-size: 11.5px; color: #6a746e; font-variant-numeric: tabular-nums; }
.upd-ver-item:hover { background: rgba(23, 27, 25, .055); color: var(--m-text); }
.upd-ver-item.on { background: rgba(var(--m-accent-rgb), .13); color: var(--m-accent-ink); box-shadow: inset 3px 0 0 var(--m-accent); }
.upd-ver-item.on span { color: #3d7c5d; }
.upd-ver-item:focus-visible { outline: 2px solid var(--m-accent); outline-offset: -2px; }
.upd-detail { min-width: 0; overflow-y: auto; padding: 20px 24px 24px; animation: upd-detail-in .22s cubic-bezier(.22, 1, .36, 1) both; }
.upd-detail-head { display: flex; align-items: baseline; gap: 10px; margin-bottom: 12px; }
.upd-detail-head h3 { margin: 0; font-size: 18px; font-weight: 760; font-variant-numeric: tabular-nums; }
.upd-detail-head span { font-size: 12.5px; color: var(--m-text-dim); font-variant-numeric: tabular-nums; }
.upd-changes { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 9px; }
.upd-changes li {
  position: relative;
  padding: 9px 12px 9px 26px;
  border-radius: 11px;
  background: rgba(255, 255, 255, .72);
  border: 1px solid rgba(23, 27, 25, .065);
  font-size: 13px; line-height: 1.65; color: #2c3430;
}
.upd-changes li::before {
  content: ''; position: absolute; left: 12px; top: 17px;
  width: 5px; height: 5px; border-radius: 50%; background: var(--m-accent);
}
@keyframes upd-mask-in { from { opacity: 0; } }
@keyframes upd-modal-in { from { opacity: 0; transform: translateY(12px) scale(.975); } }
@keyframes upd-detail-in { from { opacity: 0; transform: translateY(6px); } }
@media (max-width: 720px) {
  .upd-modal-mask { padding: 12px; }
  .upd-modal { width: calc(100vw - 24px); height: calc(100vh - 32px); }
  .upd-modal-body { grid-template-columns: 1fr; grid-template-rows: auto minmax(0, 1fr); }
  .upd-ver-list { flex-direction: row; overflow-x: auto; border-right: 0; border-bottom: 1px solid rgba(23, 27, 25, .08); padding: 10px; }
  .upd-ver-item { flex: none; min-width: 108px; }
  .upd-ver-item.on { box-shadow: inset 0 -3px 0 var(--m-accent); }
  .upd-detail { padding: 16px 18px 20px; }
}
@media (prefers-reduced-motion: reduce) {
  .upd-modal-mask, .upd-modal, .upd-detail { animation: none; }
}
</style>