/**
 * PCL 式内存滑块映射（照抄 PCL PageInstanceSetup.xaml.vb / PageSetupLaunch.xaml.vb）：
 * - 滑块的 MaxValue 由物理内存总量决定，拉到头也不可能分配超过物理内存；
 * - 滑块不是线性 GB：低内存段 0.1 GB 一档，之后 0.5 / 1 / 2 GB 一档，
 *   低配能精调、高配拖动不跳。
 * - 内存条把「系统已用 / 游戏分配（不超过当前可用物理内存） / 剩余空闲」分三段显示，
 *   分配超过当前可用时按可用值截断并提示。
 */
export function ramMaxValue(totalGB: number): number {
    if (totalGB <= 1.5) return Math.max(Math.floor((totalGB - 0.3) / 0.1), 1);
    if (totalGB <= 8) return Math.floor((totalGB - 1.5) / 0.5) + 12;
    if (totalGB <= 16) return Math.floor((totalGB - 8) / 1) + 25;
    return Math.floor((totalGB - 16) / 2) + 33;
}

export function ramValueToGB(value: number): number {
    if (value <= 12) return value * 0.1 + 0.3;
    if (value <= 25) return (value - 12) * 0.5 + 1.5;
    if (value <= 33) return (value - 25) * 1 + 8;
    return (value - 33) * 2 + 16;
}

export function ramGBToValue(gb: number): number {
    if (gb <= 1.5) return Math.round((gb - 0.3) / 0.1);
    if (gb <= 8) return Math.round((gb - 1.5) / 0.5) + 12;
    if (gb <= 16) return Math.round((gb - 8) / 1) + 25;
    return Math.round((gb - 16) / 2) + 33;
}

export function ramValueToMB(value: number): number {
    return Math.round(ramValueToGB(value) * 1024);
}

export function ramMBToValue(mb: number, totalGB: number): number {
    const max = ramMaxValue(totalGB);
    return Math.max(0, Math.min(max, ramGBToValue(mb / 1024)));
}

/** 把任意 MB 吸附到 PCL 滑块的有效档位（低于 0.3 GB / 高于物理内存都会夹回） */
export function snapRamMB(mb: number, totalGB: number): number {
    return ramValueToMB(ramMBToValue(mb, totalGB));
}

export interface MemoryBarStats {
    total: number;
    avail: number;
    used: number;
    game: number;
    actual: number;
    empty: number;
    exceed: boolean;
}

export function memoryBarStats(totalMemMB: number, freeMemMB: number, allocMB: number): MemoryBarStats {
    const total = Math.max(1, totalMemMB) / 1024;
    const avail = Math.max(0, Math.min(total, (freeMemMB > 0 ? freeMemMB : totalMemMB / 2) / 1024));
    const used = Math.max(0, total - avail);
    const game = Math.max(0, allocMB) / 1024;
    const actual = Math.max(0, Math.min(game, avail));
    const empty = Math.max(0, Math.min(1000, total - used - actual));
    return { total, avail, used, game, actual, empty, exceed: game > avail + 0.05 };
}