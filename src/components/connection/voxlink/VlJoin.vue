<script setup lang="ts">
/** 加入房间：房号、密码、必装模组门控。大厅点加入的密码房会带码直达这里。 */
import { onMounted, ref } from 'vue';
import { call, join, pendingJoinCode, pendingJoinError, refresh, section, vl, waitSessionReady } from './useVoxlink';
import './voxlink.css';

const code = ref('');
const password = ref('');
const passwordInput = ref<HTMLInputElement | null>(null);
const skipGate = ref(false);
const busy = ref(false);
const error = ref('');
const preview = ref<Record<string, unknown> | null>(null);

onMounted(() => {
    if (pendingJoinError.value) {
        error.value = pendingJoinError.value;
        pendingJoinError.value = '';
    }
    if (pendingJoinCode.value) {
        code.value = pendingJoinCode.value;
        pendingJoinCode.value = '';
        void lookup();
        // 从大厅带码过来通常只差密码，光标直接落在密码框
        passwordInput.value?.focus();
    }
});

const CODE_RE = /^[A-HJ-NP-Z2-9]{6}$/;

function normalize(raw: string): string {
    return raw.toUpperCase().replace(/[^A-HJ-NP-Z2-9]/g, '').slice(0, 6);
}

async function lookup() {
    error.value = '';
    preview.value = null;
    const c = normalize(code.value);
    if (!CODE_RE.test(c)) return;
    const r = await call<Record<string, unknown>>('vlcli:roomInfo', { code: c });
    if (!r.ok) {
        error.value = r.message || '没找到这个房间';
        return;
    }
    preview.value = (r.data || {}) as Record<string, unknown>;
}

async function submit() {
    const c = normalize(code.value);
    if (!CODE_RE.test(c)) {
        error.value = 'VoxLink 房间码为 6 位字符（不含 I、L、O、0、1）';
        return;
    }
    code.value = c;
    busy.value = true;
    error.value = '';
    vl.lastError = '';
    const r = await join(c, password.value, skipGate.value ? 'skip' : 'gate');
    if (!r.ok) {
        busy.value = false;
        error.value = r.message || '加入失败';
        if (r.data) preview.value = r.data as Record<string, unknown>;
        return;
    }
    // 门控拦下时 join 只回「joined:false」，会话没进房：等真实结局再决定跳不跳房页
    const joinedOk = await waitSessionReady();
    busy.value = false;
    if (!joinedOk) {
        error.value = vl.lastError || '加入没有完成';
        return;
    }
    section.value = 'room';
    await refresh();
}
</script>

<template>
    <div class="vl-card" data-ui="voxlink:join">
        <div class="vl-card-head">
            <div>
                <h2>加入房间</h2>
                <p>输入朋友发给你的 6 位房号。房主开了密码就一起填上；没密码的房间在大厅点「加入」就能直接进。</p>
            </div>
        </div>

        <label class="vl-field">
            <span>房号</span>
            <input
                v-model="code"
                class="input"
                maxlength="6"
                placeholder="6 位房号"
                :disabled="busy"
                @input="code = normalize(code)"
                @blur="lookup"
            />
        </label>

        <label class="vl-field">
            <span>房间密码（没有就留空）</span>
            <input ref="passwordInput" v-model="password" class="input" type="password" :disabled="busy" />
        </label>

        <label class="vl-row" style="margin-bottom: 12px">
            <input id="vl-skip-gate" v-model="skipGate" type="checkbox" :disabled="busy" />
            <span class="vl-hint">跳过必装模组检查，直接进房（模组不齐可能进不去游戏）</span>
        </label>

        <div v-if="preview" class="vl-notice">
            <strong>{{ preview.name || '未命名房间' }}</strong>
            · {{ preview.gameVersion || '版本未知' }}
            <template v-if="preview.loader"> · {{ preview.loader }}</template>
            · {{ preview.currentPlayers ?? '?' }}/{{ preview.maxPlayers ?? '?' }} 人
        </div>

        <div v-if="error" class="vl-error">{{ error }}</div>

        <div class="vl-actions">
            <button class="btn btn-gold" :disabled="busy" @click="submit">
                {{ busy ? '正在加入…' : '加入房间' }}
            </button>
            <button class="btn btn-ghost" :disabled="busy" @click="section = 'lobby'">去大厅看看</button>
        </div>

        <p v-if="vl.lastError" class="vl-error">{{ vl.lastError }}</p>
    </div>
</template>
