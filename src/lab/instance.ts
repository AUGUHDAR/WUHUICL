/**
 * WUHUICL 实例/世界 shim：对应 Axolotl helpers/instance + helpers/worlds 里
 * 种子地图与投影工坊用到的子集。实例列表直接取 store.installed，并携带真实图标与所属文件夹；
 * 实例路径与世界列表走 schempreview:instancePath / schempreview:listWorlds 通道。
 */
import { getInstalled } from '../api';
import { managedImageUrl } from '../managedAssets';
import { displayVersionName, store, versionIconUrl } from '../store';

export type GameInstance = {
    id: string;
    name: string;
    /** wuhuicl 图标标记：'mob:<id>' | 'file:<文件名>'（空 = 默认图标） */
    icon_path?: string;
    /** 已解析的图标 URL（加载器 logo / 内置头像 / 受管自定义图标 / 默认草方块） */
    icon_url?: string;
    loader?: string;
    /** 实例真实 MC 版本（用于列表副标题，不拿加载器名冒充版本） */
    game_version?: string;
    /** 实例所属游戏文件夹；同名实例分属不同文件夹时用它精确定位 */
    folder?: string;
    last_played?: string;
    /** Axolotl 字段：选择器按此过滤 */
    install_stage?: string;
    path?: string;
};

export type SingleplayerWorld = {
    /** saves 下的目录名 */
    path: string;
    name: string;
    /** 存档 icon.png 的 data URL（后端内联，不再走 kamucl-asset 受管根） */
    icon?: string;
    last_played?: string;
};

type ServerWorld = SingleplayerWorld & { type: 'server' };
type LabWorld = SingleplayerWorld & { type: 'singleplayer' };

/** 解析 wuhuicl 图标标记为可显示 URL（优先用 list() 已解析的 icon_url） */
export function instanceIconUrl(iconPath?: string, iconUrl?: string): string {
    if (iconUrl) return iconUrl;
    if (!iconPath) return '';
    if (iconPath.startsWith('data:')) return iconPath;
    if (iconPath.startsWith('logo:')) return `loaders/${iconPath.slice(5)}.png`;
    if (iconPath.startsWith('mob:')) return `mobs/${iconPath.slice(4)}.png`;
    if (iconPath.startsWith('file:')) return managedImageUrl(iconPath.slice(5));
    return '';
}

export function worldIconUrl(iconPath?: string): string {
    if (!iconPath) return '';
    // 后端已把 saves/<world>/icon.png 编码成 data URL；旧绝对路径仍走受管协议兜底
    if (iconPath.startsWith('data:')) return iconPath;
    return managedImageUrl(iconPath);
}

export async function list(): Promise<GameInstance[]> {
    // store.installed 在游戏版本页首次访问前可能未加载；兜底直接拉一次
    if (!store.installed.length) {
        await refreshInstalled().catch(() => undefined);
    }
    return store.installed.map((version) => ({
        id: version.id,
        name: displayVersionName(version) || version.id,
        icon_path: version.icon,
        icon_url: versionIconUrl(version) || '/loaders/grass.png',
        loader: version.loader,
        game_version: version.mcVersion,
        folder: version.folder,
        install_stage: 'installed',
        path: version.gameDirectory
    }));
}

function instanceIdentity(instance: string | GameInstance): { id: string; folder?: string } {
    return typeof instance === 'string' ? { id: instance } : { id: instance.id, folder: instance.folder };
}

export async function get_full_path(instance: string | GameInstance): Promise<string> {
    const { id, folder } = instanceIdentity(instance);
    return window.kamucl.invoke('schempreview:instancePath', {
        instanceId: id,
        ...(folder ? { folder } : {})
    }) as Promise<string>;
}

export async function get_instance_worlds(
    instance: string | GameInstance
): Promise<Array<LabWorld | ServerWorld>> {
    const { id, folder } = instanceIdentity(instance);
    const worlds = await window.kamucl.invoke('schempreview:listWorlds', {
        instanceId: id,
        ...(folder ? { folder } : {})
    });
    if (!Array.isArray(worlds)) return [];
    return worlds.map((world: Record<string, unknown>) => ({
        type: 'singleplayer' as const,
        path: String(world.path ?? ''),
        name: String(world.name ?? world.path ?? ''),
        icon: worldIconUrl(world.icon as string | undefined),
        last_played: world.lastPlayed
            ? new Date(Number(world.lastPlayed)).toISOString()
            : undefined,
    }));
}

/** store.ts 的 refreshInstalled 未导出 loop 依赖，这里内联同等逻辑 */
async function refreshInstalled() {
    store.installed = await getInstalled();
}

export function isSingleplayerWorld(
    world: LabWorld | ServerWorld
): world is LabWorld {
    return world.type === 'singleplayer';
}

export function sortWorlds<T extends { last_played?: string }>(
    worlds: T[]
): T[] {
    return [...worlds].sort(
        (left, right) =>
            Number(new Date(right.last_played ?? 0)) -
            Number(new Date(left.last_played ?? 0))
    );
}