/**
 * Stable keys keep image selection and timing independent of bundled asset hashes.
 *
 * 注意：key 是用户设置里持久化的标识，换图时**不要改 key**，否则老用户的
 * 顺序(order)/禁用(disabled)记录会全部落空、轮播退回默认。这里只换 title 与 file。
 */
export const BUILTIN_LAUNCH_IMAGES = [
    { key: 'builtin:piston', title: '下界炸床现场', file: 'bed.webp' },
    { key: 'builtin:brewer', title: '一头扎进岩浆', file: 'lava.webp' },
    { key: 'builtin:cannon', title: '被村民团团围住', file: 'villagers.webp' },
    { key: 'builtin:cactus', title: '苦力怕悄悄尾随', file: 'creeper.webp' },
    { key: 'builtin:farmer', title: '钻石矿洞探宝', file: 'diamond.webp' },
    { key: 'builtin:camp', title: '骑猪狂奔', file: 'pig.webp' }
] as const;

export function isBuiltinLaunchImage(key: string): boolean {
    return BUILTIN_LAUNCH_IMAGES.some((image) => image.key === key);
}
