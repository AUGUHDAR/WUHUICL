<script setup lang="ts">
import {
    ChevronLeftIcon,
    ChevronRightIcon,
    SpinnerIcon,
    WorldIcon,
} from '../../../lab/icons'
import {
    Avatar,
    defineMessages,
    injectNotificationManager,
    NewModal,
    useRelativeTime,
    useVIntl,
    tooltip as vTooltip,
} from '../../../lab/ui';
import '../../../lab/ui/ui.css';
import '../../../lab/ui/tw.css';
import { ref } from 'vue'

import InstanceIcon from '../../../lab/ui/InstanceIcon.vue'
import { get_full_path, list, type GameInstance } from '../../../lab/instance'
import {
    get_instance_worlds,
    isSingleplayerWorld,
    type SingleplayerWorld,
    sortWorlds,
} from '../../../lab/instance'
import { readSeedMapLevelDat } from '../../../lab/seed-map'

export type SeedMapWorldImport = {
    seed: string
    version?: string
    instance: GameInstance
    world: SingleplayerWorld
}

const emit = defineEmits<{
    import: [selection: SeedMapWorldImport]
}>()

const { handleError } = injectNotificationManager()
const { formatMessage } = useVIntl()
const formatRelativeTime = useRelativeTime()

const modal = ref()
const instances = ref<GameInstance[]>([])
const worlds = ref<SingleplayerWorld[]>([])
const selectedInstance = ref<GameInstance | null>(null)
const loading = ref(false)
const importingWorldPath = ref<string | null>(null)

const messages = defineMessages({
    title: {
        id: 'app.lab.seed-map.import-world.title',
        defaultMessage: '从实例世界载入种子',
    },
    chooseInstance: {
        id: 'app.lab.seed-map.import-world.choose-instance',
        defaultMessage: '选择包含该世界的实例',
    },
    chooseWorld: {
        id: 'app.lab.seed-map.import-world.choose-world',
        defaultMessage: '选择一个单人世界',
    },
    back: { id: 'app.lab.seed-map.import-world.back', defaultMessage: '返回实例列表' },
    noInstances: {
        id: 'app.lab.seed-map.import-world.no-instances',
        defaultMessage: '未找到实例，请先安装一个实例。',
    },
    noWorlds: {
        id: 'app.lab.seed-map.import-world.no-worlds',
        defaultMessage: '该实例还没有单人世界。',
    },
    lastPlayed: {
        id: 'app.lab.seed-map.import-world.last-played',
        defaultMessage: '{ago}游玩过',
    },
    neverPlayed: {
        id: 'app.lab.seed-map.import-world.never-played',
        defaultMessage: '尚未游玩',
    },
})

async function show() {
    selectedInstance.value = null
    worlds.value = []
    modal.value?.show()
    loading.value = true
    try {
        const loaded = await list()
        loaded.sort((a, b) => {
            if (!a.last_played) return 1
            if (!b.last_played) return -1
            return Number(new Date(b.last_played ?? 0)) - Number(new Date(a.last_played ?? 0))
        })
        instances.value = loaded
    } catch (error) {
        handleError(error)
        instances.value = []
    } finally {
        loading.value = false
    }
}

async function openInstance(instance: GameInstance) {
    selectedInstance.value = instance
    worlds.value = []
    loading.value = true
    try {
        // 注意：这里必须传整个 GameInstance（带 folder），不能传 instance.id 字符串：
        // 之前传字符串导致 shim 里 instance.id 为 undefined，后端按空实例 id 查目录，永远读不到存档。
        const instanceWorlds = await get_instance_worlds(instance)
        sortWorlds(instanceWorlds)
        worlds.value = instanceWorlds.filter(isSingleplayerWorld)
    } catch (error) {
        handleError(error)
        worlds.value = []
    } finally {
        loading.value = false
    }
}

function backToInstances() {
    selectedInstance.value = null
    worlds.value = []
}

async function importWorld(world: SingleplayerWorld) {
    const instance = selectedInstance.value
    if (!instance || importingWorldPath.value) return
    importingWorldPath.value = world.path
    try {
        const instancePath = await get_full_path(instance)
        const sep = instancePath.includes('\\') ? '\\' : '/'
        const base = instancePath.replace(/[\\/]+$/, '')
        const levelDat = await readSeedMapLevelDat(`${base}${sep}saves${sep}${world.path}${sep}level.dat`)
        emit('import', {
            seed: levelDat.seed,
            version: levelDat.version,
            instance,
            world,
        })
        modal.value?.hide()
    } catch (error) {
        handleError(error)
    } finally {
        importingWorldPath.value = null
    }
}

defineExpose({ show })
</script>

<template>
    <NewModal ref="modal" :header="formatMessage(messages.title)">
        <div class="seed-import-body">
            <div v-if="!selectedInstance" class="seed-import-step">
                <p class="seed-import-hint">{{ formatMessage(messages.chooseInstance) }}</p>
                <div v-if="loading" class="seed-import-status">
                    <SpinnerIcon class="animate-spin" />
                </div>
                <p v-else-if="instances.length === 0" class="seed-import-status">
                    {{ formatMessage(messages.noInstances) }}
                </p>
                <div v-else class="seed-import-list">
                    <button
                        v-for="instance in instances"
                        :key="instance.id"
                        class="seed-import-row flex items-center gap-[0.65rem] border border-surface-5 rounded-[var(--radius-md)] bg-surface-2 px-[0.65rem] py-2 text-[var(--color-text-primary)] cursor-pointer text-left enabled:hover:bg-surface-4 disabled:cursor-default disabled:opacity-70"
                        @click="openInstance(instance)"
                    >
                        <InstanceIcon
                            class="seed-import-avatar"
                            :icon-path="instance.icon_path"
                            :icon-url="instance.icon_url"
                            :instance-id="instance.id"
                            :loader="instance.loader"
                        />
                        <span class="seed-import-row-text">
                            <span class="seed-import-row-title">{{ instance.name }}</span>
                            <span class="seed-import-row-subtitle">
                                {{
                                    [instance.game_version, instance.loader]
                                        .filter(Boolean)
                                        .join(' · ') || instance.folder || ''
                                }}
                            </span>
                        </span>
                        <ChevronRightIcon class="seed-import-row-chevron" />
                    </button>
                </div>
            </div>

            <div v-else class="seed-import-step">
                <div class="seed-import-world-heading">
                    <button type="button" class="seed-import-back" @click="backToInstances">
                        <ChevronLeftIcon /> 实例列表
                    </button>
                    <span class="seed-import-current">
                        <InstanceIcon
                            class="seed-import-avatar"
                            :icon-path="selectedInstance.icon_path"
                            :icon-url="selectedInstance.icon_url"
                            :instance-id="selectedInstance.id"
                            :loader="selectedInstance.loader"
                        />
                        <span class="seed-import-row-text">
                            <strong class="seed-import-row-title">{{ selectedInstance.name }}</strong>
                            <small class="seed-import-row-subtitle">
                                {{
                                    [selectedInstance.game_version, selectedInstance.loader]
                                        .filter(Boolean)
                                        .join(' · ') || selectedInstance.folder || ''
                                }}
                            </small>
                        </span>
                    </span>
                </div>
                <p class="seed-import-hint">{{ formatMessage(messages.chooseWorld) }}</p>
                <div v-if="loading" class="seed-import-status">
                    <SpinnerIcon class="animate-spin" />
                </div>
                <p v-else-if="worlds.length === 0" class="seed-import-status">
                    {{ formatMessage(messages.noWorlds) }}
                </p>
                <div v-else class="seed-import-list">
                    <button
                        v-for="world in worlds"
                        :key="world.path"
                        class="seed-import-row flex items-center gap-[0.65rem] border border-surface-5 rounded-[var(--radius-md)] bg-surface-2 px-[0.65rem] py-2 text-[var(--color-text-primary)] cursor-pointer text-left enabled:hover:bg-surface-4 disabled:cursor-default disabled:opacity-70"
                        :disabled="importingWorldPath !== null"
                        @click="importWorld(world)"
                    >
                        <Avatar v-if="world.icon" class="seed-import-avatar" :src="world.icon" />
                        <span v-else class="seed-import-avatar seed-import-avatar-fallback">
                            <WorldIcon />
                        </span>
                        <span class="seed-import-row-text">
                            <span class="seed-import-row-title">{{ world.name }}</span>
                            <span class="seed-import-row-subtitle">
                                {{
                                    world.last_played
                                        ? formatMessage(messages.lastPlayed, {
                                              ago: formatRelativeTime(
                                                  new Date(world.last_played ?? Date.now()).toISOString(),
                                              ),
                                          })
                                        : formatMessage(messages.neverPlayed)
                                }}
                            </span>
                        </span>
                        <SpinnerIcon
                            v-if="importingWorldPath === world.path"
                            class="seed-import-row-chevron animate-spin"
                        />
                        <ChevronRightIcon v-else class="seed-import-row-chevron" />
                    </button>
                </div>
            </div>
        </div>
    </NewModal>
</template>

<style scoped>
.seed-import-body {
    display: flex;
    width: min(28rem, calc(100vw - 3rem));
    min-height: 16rem;
    flex-direction: column;
}

.seed-import-step {
    display: flex;
    min-height: 0;
    flex: 1;
    flex-direction: column;
    gap: 0.5rem;
}

.seed-import-hint {
    margin: 0;
    color: var(--color-text-tertiary);
    font-size: 0.8rem;
}

.seed-import-status {
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: center;
    margin: 0;
    padding: 2rem 0;
    color: var(--color-text-tertiary);
    font-size: 0.85rem;
}

.seed-import-list {
    display: flex;
    max-height: min(22rem, 55vh);
    flex-direction: column;
    gap: 0.25rem;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding-right: 0.2rem;
}

.seed-import-avatar {
    width: 2.5rem !important;
    height: 2.5rem !important;
    flex: 0 0 auto;
}

.seed-import-avatar-fallback {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--surface-5);
    border-radius: var(--radius-md);
    background: var(--surface-4);
    color: var(--color-text-tertiary);
}

.seed-import-avatar-fallback svg {
    width: 1.25rem;
    height: 1.25rem;
}

.seed-import-row-text {
    display: flex;
    min-width: 0;
    flex: 1;
    flex-direction: column;
    gap: 0.1rem;
}

.seed-import-row-title {
    overflow: hidden;
    font-size: 0.85rem;
    font-weight: 700;
    text-overflow: ellipsis;
    white-space: nowrap;
}

.seed-import-row-subtitle {
    overflow: hidden;
    color: var(--color-text-tertiary);
    font-size: 0.72rem;
    text-overflow: ellipsis;
    white-space: nowrap;
}

.seed-import-row-chevron {
    width: 1rem;
    height: 1rem;
    flex: 0 0 auto;
    color: var(--color-text-tertiary);
}

.seed-import-world-heading {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-bottom: 4px;
}

.seed-import-world-heading strong {
    overflow: hidden;
    font-size: 0.85rem;
    text-overflow: ellipsis;
    white-space: nowrap;
}

/* 现代弹窗样式：返回键做成无边框文字按钮，实例徽章显示真实图标 */
.seed-import-list .seed-import-row {
    border: 1px solid rgba(23, 27, 25, 0.08) !important;
    border-radius: 12px !important;
    background: #fff !important;
    padding: 9px 12px !important;
    gap: 10px !important;
    transition: background 0.16s ease, border-color 0.16s ease, transform 0.16s cubic-bezier(0.34, 1.35, 0.64, 1);
}
.seed-import-list .seed-import-row:hover {
    background: rgba(var(--m-accent-rgb, 45, 106, 79), 0.06) !important;
    border-color: rgba(var(--m-accent-rgb, 45, 106, 79), 0.28) !important;
}
.seed-import-list .seed-import-row:active {
    transform: scale(0.985);
}
.seed-import-list .seed-import-avatar {
    width: 36px !important;
    height: 36px !important;
    border-radius: 9px !important;
    object-fit: cover;
    background: rgba(23, 27, 25, 0.05);
}
.seed-import-list .seed-import-row-title {
    font-size: 13.5px;
    font-weight: 650;
    color: var(--m-text, #1c2420);
}
.seed-import-list .seed-import-row-subtitle {
    font-size: 12px;
    color: var(--m-text-dim, #6b766f);
}
.seed-import-back {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    flex: 0 0 auto;
    padding: 5px 9px 5px 5px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--m-text-dim, #6b766f);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
}
.seed-import-back:hover {
    background: rgba(23, 27, 25, 0.06);
    color: var(--m-text, #1c2420);
}
.seed-import-back:focus-visible {
    outline: 2px solid var(--m-accent, #2d6a4f);
    outline-offset: 1px;
}
.seed-import-back svg {
    width: 15px;
    height: 15px;
}
.seed-import-current {
    display: flex;
    flex: 1;
    min-width: 0;
    align-items: center;
    gap: 9px;
    padding-left: 10px;
    border-left: 1px solid rgba(23, 27, 25, 0.08);
}
.seed-import-current .seed-import-avatar {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    flex: 0 0 auto;
    object-fit: cover;
}
.seed-import-current .seed-import-row-text {
    display: flex;
    min-width: 0;
    flex-direction: column;
    gap: 1px;
}
.seed-import-current .seed-import-row-subtitle {
    font-size: 11.5px;
    color: var(--m-text-dim, #6b766f);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
}
</style>
