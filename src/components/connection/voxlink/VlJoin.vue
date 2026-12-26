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

/** VoxLink 自家房号：6 位，不含 I、O、0、1 */
const CODE_RE = /^[A-HJ-NP-Z2-9]{6}$/;
/** HappyLink 互通房号：HL 开头 + 5 位 A-Z0-9，共 7 位（大厅 source=happylink 的房间） */
const FED_CODE_RE = /^HL[A-Z0-9]{5}$/;

function validCode(c: string): boolean {
    return CODE_RE.test(c) || FED_CODE_RE.test(c);
}

function normalize(raw: string): string {
    // 互通房号里可以出现 I/O/0/1，这里只留字母数字、大写、最多 7 位；合法性交给 validCode
    return raw.toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 7);
}

async function lookup() {
    error.value = '';
    preview.value = null;
    const c = normalize(code.value);
    if (!validCode(c)) return;
    const r = await call<Record<string, unknown>>('vlcli:roomInfo', { code: c });
    if (!r.ok) {
        error.value = r.message || '没找到这个房间';
        return;
    }
    preview.value = (r.data || {}) as Record<string, unknown>;
}

async function submit() {
    const c = normalize(code.value);
    if (!validCode(c)) {
        error.value = '房号应为 6 位 VoxLink 房号，或 HL 开头的 7 位 HappyLink 互通房号';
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
                <p>输入朋友发给你的房号：VoxLink 是 6 位，大厅里 HappyLink 互通房是 HL 开头的 7 位。房主开了密码就一起填上；没密码的房间在大厅点「加入」就能直接进。</p>
            </div>
        </div>

        <label class="vl-field">
            <span>房号</span>
            <input
                v-model="code"
                class="input"
                maxlength="7"
                placeholder="6 位 VoxLink 房号 / 7 位 HappyLink 房号"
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
